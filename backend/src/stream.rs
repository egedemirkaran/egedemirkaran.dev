use std::{
    sync::{Arc, OnceLock},
    time::Duration,
};

use axum::extract::ws::{Message, WebSocket};
use tokio::{
    sync::{Mutex, watch},
    time::{Instant, interval_at, sleep_until, timeout},
};

use crate::spotify::{Playback, Spotify};

const IDLE_GRACE: Duration = Duration::from_secs(30 * 60);
const ACTIVE_POLL_INTERVAL: Duration = Duration::from_secs(3);
const HEARTBEAT: Duration = Duration::from_secs(25);
const SEND_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Default)]
struct Audience {
    connections: usize,
    idle_until: Option<Instant>,
    generation: u64,
}

struct Snapshot {
    generation: u64,
    playback: Playback,
    message: OnceLock<Message>,
}

impl Snapshot {
    fn message(&self) -> Message {
        self.message
            .get_or_init(|| playback_message(&self.playback))
            .clone()
    }
}

#[derive(Clone)]
pub struct PlaybackStream {
    audience: watch::Sender<Audience>,
    playback: watch::Receiver<Option<Arc<Snapshot>>>,
}

struct Connection(watch::Sender<Audience>);

impl Drop for Connection {
    fn drop(&mut self) {
        self.0.send_modify(|audience| {
            audience.connections -= 1;
            if audience.connections == 0 {
                audience.idle_until = Some(Instant::now() + IDLE_GRACE);
            }
        });
    }
}

impl PlaybackStream {
    pub fn start(spotify: Option<Arc<Mutex<Spotify>>>) -> Self {
        let (stream, audience, playback) = Self::channels();
        if let Some(spotify) = spotify {
            tokio::spawn(poll_when_needed(audience, playback, async move || {
                spotify.lock().await.poll().await
            }));
        }
        stream
    }

    fn channels() -> (
        Self,
        watch::Receiver<Audience>,
        watch::Sender<Option<Arc<Snapshot>>>,
    ) {
        let (audience, audience_rx) = watch::channel(Audience::default());
        let (playback_tx, playback) = watch::channel(None);
        (Self { audience, playback }, audience_rx, playback_tx)
    }

    fn connect(&self) -> (Connection, u64) {
        let mut generation = 0;
        self.audience.send_modify(|audience| {
            if audience.connections == 0
                && audience
                    .idle_until
                    .is_none_or(|deadline| Instant::now() >= deadline)
            {
                audience.generation += 1;
            }
            audience.connections += 1;
            audience.idle_until = None;
            generation = audience.generation;
        });
        (Connection(self.audience.clone()), generation)
    }

    pub async fn serve(self, mut socket: WebSocket) {
        let (_connection, generation) = self.connect();
        let mut playback = self.playback;
        let configured = playback.has_changed().is_ok();
        let mut heartbeat = interval_at(Instant::now() + HEARTBEAT, HEARTBEAT);
        let mut awaiting_pong = false;

        let mut last_sent = current_snapshot(&mut playback, generation);
        let initial = last_sent.as_ref().map_or_else(
            || {
                playback_message(if configured {
                    &Playback::Connecting
                } else {
                    &Playback::Error
                })
            },
            |snapshot| snapshot.message(),
        );
        if !send(&mut socket, initial).await {
            return;
        }

        loop {
            tokio::select! {
                changed = playback.changed(), if configured => {
                    if changed.is_err() { break; }
                    if let Some(snapshot) = current_snapshot(&mut playback, generation)
                        && last_sent.as_ref().is_none_or(|previous| {
                            snapshot.playback.needs_update_from(&previous.playback)
                        })
                    {
                        if !send(&mut socket, snapshot.message()).await { break; }
                        last_sent = Some(snapshot);
                    }
                }
                incoming = socket.recv() => match incoming {
                    Some(Ok(Message::Pong(payload))) if payload.as_ref() == b"spotify" => awaiting_pong = false,
                    Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
                    _ => {}
                },
                _ = heartbeat.tick() => {
                    if awaiting_pong || !send(&mut socket, Message::Ping(b"spotify".as_slice().into())).await {
                        break;
                    }
                    awaiting_pong = true;
                }
            }
        }
    }
}

fn current_snapshot(
    playback: &mut watch::Receiver<Option<Arc<Snapshot>>>,
    generation: u64,
) -> Option<Arc<Snapshot>> {
    playback
        .borrow_and_update()
        .as_ref()
        .filter(|snapshot| snapshot.generation == generation)
        .cloned()
}

fn playback_message(playback: &Playback) -> Message {
    Message::Text(
        serde_json::to_string(playback)
            .expect("playback is serializable")
            .into(),
    )
}

async fn send(socket: &mut WebSocket, message: Message) -> bool {
    matches!(
        timeout(SEND_TIMEOUT, socket.send(message)).await,
        Ok(Ok(()))
    )
}

async fn poll_when_needed(
    mut audience: watch::Receiver<Audience>,
    playback: watch::Sender<Option<Arc<Snapshot>>>,
    mut poll: impl AsyncFnMut() -> (Playback, Duration),
) {
    loop {
        let active = |audience: &Audience| {
            audience.connections > 0
                || audience
                    .idle_until
                    .is_some_and(|deadline| Instant::now() < deadline)
        };
        let generation = match audience.wait_for(active).await {
            Ok(active) => active.generation,
            Err(_) => return,
        };

        // Cancel an in-flight request at the idle deadline as well as any pending timer.
        let mut poll_audience = audience.clone();
        tokio::select! {
            biased;
            _ = inactivity(&mut audience, generation) => {}
            _ = async {
                loop {
                    let started_at = Instant::now();
                    let (result, delay) = poll().await;
                    let can_poll_faster = !matches!(result, Playback::Error);
                    let next_poll = Instant::now() + delay;
                    playback.send_replace(Some(Arc::new(Snapshot {
                        generation,
                        playback: result,
                        message: OnceLock::new(),
                    })));

                    loop {
                        let has_viewers = poll_audience.borrow_and_update().connections > 0;
                        let deadline = if has_viewers && can_poll_faster {
                            next_poll.min(started_at + ACTIVE_POLL_INTERVAL)
                        } else {
                            next_poll
                        };
                        tokio::select! {
                            _ = sleep_until(deadline) => break,
                            changed = poll_audience.changed() => if changed.is_err() { return; },
                        }
                    }
                }
            } => {}
        }
        playback.send_replace(None);
    }
}

async fn inactivity(audience: &mut watch::Receiver<Audience>, generation: u64) {
    loop {
        let current = *audience.borrow_and_update();
        if current.generation != generation {
            return;
        }

        if let Some(deadline) = current.idle_until {
            if deadline <= Instant::now() {
                return;
            }
            tokio::select! {
                changed = audience.changed() => if changed.is_err() { return; },
                _ = sleep_until(deadline) => {}
            }
        } else if audience.changed().await.is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        future::pending,
        sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        },
    };
    use tokio::{sync::Notify, task::yield_now, time::advance};

    #[tokio::test(start_paused = true)]
    async fn adjusts_polling_when_the_last_viewer_leaves_or_returns() {
        let (stream, audience, playback) = PlaybackStream::channels();
        let worker = tokio::spawn(poll_when_needed(audience, playback, async || {
            (Playback::Idle, Duration::from_secs(10))
        }));
        let mut snapshots = stream.playback.clone();

        let (viewer, _) = stream.connect();
        snapshots.changed().await.unwrap();
        let first_poll = Instant::now();
        snapshots.changed().await.unwrap();
        assert_eq!(first_poll.elapsed(), ACTIVE_POLL_INTERVAL);

        drop(viewer);
        let last_poll = Instant::now();
        snapshots.changed().await.unwrap();
        assert_eq!(last_poll.elapsed(), Duration::from_secs(10));

        let grace_poll = Instant::now();
        advance(Duration::from_secs(1)).await;
        let (_viewer, _) = stream.connect();
        snapshots.changed().await.unwrap();
        assert_eq!(grace_poll.elapsed(), ACTIVE_POLL_INTERVAL);
        worker.abort();
    }

    #[tokio::test(start_paused = true)]
    async fn shares_latest_snapshot_and_clears_it_thirty_minutes_after_last_disconnect() {
        let (stream, audience, playback) = PlaybackStream::channels();
        let worker = tokio::spawn(poll_when_needed(audience, playback, async || {
            (Playback::Idle, Duration::from_secs(10))
        }));
        let mut snapshots = stream.playback.clone();
        advance(IDLE_GRACE).await;
        assert!(snapshots.borrow().is_none());

        let (first, generation) = stream.connect();
        snapshots.changed().await.unwrap();
        let (second, same_generation) = stream.connect();
        assert_eq!(generation, same_generation);
        assert!(current_snapshot(&mut snapshots, generation).is_some());

        drop(first);
        advance(IDLE_GRACE).await;
        yield_now().await;
        assert!(snapshots.borrow().is_some());
        drop(second);

        advance(IDLE_GRACE - Duration::from_secs(1)).await;
        yield_now().await;
        let (returning, same_generation) = stream.connect();
        assert_eq!(generation, same_generation);
        assert!(current_snapshot(&mut snapshots, generation).is_some());
        drop(returning);

        advance(IDLE_GRACE).await;
        yield_now().await;
        assert!(snapshots.borrow().is_none());
        advance(IDLE_GRACE).await;
        assert!(snapshots.borrow().is_none());

        let (_next, next_generation) = stream.connect();
        assert_ne!(generation, next_generation);
        assert!(current_snapshot(&mut snapshots, next_generation).is_none());
        snapshots.changed().await.unwrap();
        assert!(current_snapshot(&mut snapshots, next_generation).is_some());
        worker.abort();
    }

    #[tokio::test(start_paused = true)]
    async fn cancels_an_in_flight_poll_when_grace_expires() {
        let (stream, audience, playback) = PlaybackStream::channels();
        let calls = AtomicUsize::new(0);
        let pending_poll = Arc::new(Notify::new());
        let poll_started = pending_poll.clone();
        let worker = tokio::spawn(poll_when_needed(audience, playback, async move || {
            let count = calls.fetch_add(1, Ordering::Relaxed);
            if count == 1 {
                poll_started.notify_one();
                pending::<()>().await;
            }
            (Playback::Idle, Duration::from_secs(10))
        }));
        let mut snapshots = stream.playback.clone();
        let (first, _) = stream.connect();
        snapshots.changed().await.unwrap();
        drop(first);
        let deadline = Instant::now() + IDLE_GRACE;
        pending_poll.notified().await;
        advance(deadline - Instant::now()).await;
        yield_now().await;
        assert!(snapshots.borrow_and_update().is_none());

        let (_next, generation) = stream.connect();
        snapshots.changed().await.unwrap();
        assert!(current_snapshot(&mut snapshots, generation).is_some());
        worker.abort();
    }
}
