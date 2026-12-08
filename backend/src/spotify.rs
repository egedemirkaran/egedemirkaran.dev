use reqwest::{Client, Response, StatusCode, header};
use serde::{Deserialize, Serialize};
use std::{
    env,
    time::{Duration, Instant},
};

use crate::health::ServiceStatus;

const POLL_INTERVAL: Duration = Duration::from_secs(10);
const HEALTH_TTL: Duration = Duration::from_secs(30);
const MIN_TRACK_END_DELAY: Duration = Duration::from_millis(250);
const PROGRESS_TOLERANCE_MS: u64 = 1_000;

fn track_poll_delay(duration_ms: u64, progress_ms: u64) -> Duration {
    // Spotify can briefly report the finished track while switching to the next one.
    Duration::from_millis(duration_ms.saturating_sub(progress_ms))
        .clamp(MIN_TRACK_END_DELAY, POLL_INTERVAL)
}

pub struct Spotify {
    http: Client,
    client_id: String,
    client_secret: String,
    state: Session,
    last_health: Option<(ServiceStatus, Instant)>,
}

struct Session {
    refresh_token: String,
    access_token: Option<(String, Instant)>,
    retry_at: Option<Instant>,
}

#[derive(Serialize)]
#[serde(tag = "status", rename_all = "lowercase")]
pub enum Playback {
    Connecting,
    Idle,
    Playing { song: Song },
    Error,
}

impl Playback {
    pub(crate) fn needs_update_from(&self, previous: &Self) -> bool {
        match (self, previous) {
            (Self::Playing { song }, Self::Playing { song: previous }) => {
                song.needs_update_from(previous)
            }
            (Self::Idle, Self::Idle)
            | (Self::Error, Self::Error)
            | (Self::Connecting, Self::Connecting) => false,
            _ => true,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Song {
    name: String,
    artists: Vec<String>,
    image_url: Option<String>,
    url: String,
    duration_ms: u64,
    progress_ms: u64,
    sampled_at: u64,
}

impl Song {
    fn needs_update_from(&self, previous: &Self) -> bool {
        if self.url != previous.url
            || self.name != previous.name
            || self.artists != previous.artists
            || self.image_url != previous.image_url
            || self.duration_ms != previous.duration_ms
        {
            return true;
        }

        let Some(elapsed) = self.sampled_at.checked_sub(previous.sampled_at) else {
            return true;
        };
        // Use the same timeline as the browser, with tolerance for sampling jitter.
        let expected_progress = previous
            .progress_ms
            .saturating_add(elapsed)
            .min(self.duration_ms);
        self.progress_ms.abs_diff(expected_progress) > PROGRESS_TOLERANCE_MS
    }
}

#[derive(Deserialize)]
struct Token {
    access_token: String,
    expires_in: u64,
    refresh_token: Option<String>,
}

#[derive(Deserialize)]
struct TokenError {
    error: String,
}

#[derive(Deserialize)]
struct CurrentTrack {
    is_playing: bool,
    currently_playing_type: String,
    progress_ms: Option<u64>,
    item: Option<serde_track::Track>,
}

mod serde_track {
    use serde::Deserialize;

    // Spotify can return a non-track item. Deserialize only actual tracks.
    #[derive(Deserialize)]
    #[serde(tag = "type", rename_all = "lowercase")]
    pub enum Track {
        Track {
            name: String,
            artists: Vec<Artist>,
            album: Album,
            external_urls: Links,
            duration_ms: u64,
        },
        #[serde(other)]
        Other,
    }

    #[derive(Deserialize)]
    pub struct Artist {
        pub name: String,
    }
    #[derive(Deserialize)]
    pub struct Album {
        pub images: Vec<Image>,
    }
    #[derive(Deserialize)]
    pub struct Image {
        pub url: String,
    }
    #[derive(Deserialize)]
    pub struct Links {
        pub spotify: Option<String>,
    }
}

#[derive(Debug)]
enum SpotifyError {
    Http(StatusCode),
    Request,
    RateLimited(Duration),
    RefreshTokenInvalid,
    InvalidCredentials,
}

impl From<reqwest::Error> for SpotifyError {
    fn from(error: reqwest::Error) -> Self {
        error.status().map_or(Self::Request, Self::Http)
    }
}

impl Spotify {
    pub fn from_env() -> Result<Option<Self>, reqwest::Error> {
        let [Some(client_id), Some(client_secret), Some(refresh_token)] = [
            "SPOTIFY_CLIENT_ID",
            "SPOTIFY_CLIENT_SECRET",
            "SPOTIFY_REFRESH_TOKEN",
        ]
        .map(|name| env::var(name).ok().filter(|value| !value.trim().is_empty())) else {
            return Ok(None);
        };

        Ok(Some(Self {
            http: Client::builder().timeout(Duration::from_secs(5)).build()?,
            client_id,
            client_secret,
            state: Session {
                refresh_token,
                access_token: None,
                retry_at: None,
            },
            last_health: None,
        }))
    }

    pub(crate) async fn health(&mut self) -> ServiceStatus {
        if let Some((status, checked_at)) = self.last_health
            && checked_at.elapsed() < HEALTH_TTL
        {
            return status;
        }

        self.poll().await;
        self.last_health.expect("poll records health").0
    }

    pub async fn poll(&mut self) -> (Playback, Duration) {
        if let Some(delay) = self
            .state
            .retry_at
            .and_then(|retry_at| retry_at.checked_duration_since(Instant::now()))
        {
            self.last_health = Some((ServiceStatus::RateLimited, Instant::now()));
            return (Playback::Error, delay);
        }

        let result = self.fetch_playback().await;
        let status = match &result {
            Ok(_) => ServiceStatus::Healthy,
            Err(SpotifyError::RateLimited(_)) => ServiceStatus::RateLimited,
            Err(SpotifyError::RefreshTokenInvalid) => ServiceStatus::RefreshTokenInvalid,
            Err(SpotifyError::InvalidCredentials)
            | Err(SpotifyError::Http(StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN)) => {
                ServiceStatus::InvalidCredentials
            }
            Err(_) => ServiceStatus::Unavailable,
        };
        self.last_health = Some((status, Instant::now()));

        match result {
            Ok(playback) => {
                let delay = match &playback {
                    Playback::Playing { song } if song.duration_ms > 0 => {
                        track_poll_delay(song.duration_ms, song.progress_ms)
                    }
                    _ => POLL_INTERVAL,
                };
                (playback, delay)
            }
            Err(SpotifyError::RateLimited(delay)) => {
                tracing::warn!(
                    retry_after_secs = delay.as_secs(),
                    "Spotify rate limited playback"
                );
                let delay = delay.max(POLL_INTERVAL);
                self.state.retry_at = Some(Instant::now() + delay);
                (Playback::Error, delay)
            }
            Err(error) => {
                match error {
                    SpotifyError::Http(http_status) => {
                        tracing::warn!(%http_status, ?status, "Spotify request failed");
                    }
                    _ => tracing::warn!(?status, "Spotify request failed"),
                }
                (Playback::Error, POLL_INTERVAL)
            }
        }
    }

    async fn fetch_playback(&mut self) -> Result<Playback, SpotifyError> {
        let response = self.request_playback().await?;
        let response = if response.status() == StatusCode::UNAUTHORIZED {
            self.state.access_token = None;
            self.request_playback().await?
        } else {
            response
        };

        if response.status() == StatusCode::NO_CONTENT {
            return Ok(Playback::Idle);
        }

        let current = checked(response)?.json::<CurrentTrack>().await?;
        if !current.is_playing || current.currently_playing_type != "track" {
            return Ok(Playback::Idle);
        }

        let Some(serde_track::Track::Track {
            name,
            artists,
            album,
            external_urls,
            duration_ms,
        }) = current.item
        else {
            return Ok(Playback::Idle);
        };
        let Some(url) = external_urls
            .spotify
            .filter(|url| url.starts_with("https://open.spotify.com/"))
        else {
            return Ok(Playback::Idle);
        };

        Ok(Playback::Playing {
            song: Song {
                name,
                artists: artists.into_iter().map(|artist| artist.name).collect(),
                image_url: album.images.into_iter().next().map(|image| image.url),
                url,
                duration_ms,
                progress_ms: current.progress_ms.unwrap_or(0).min(duration_ms),
                sampled_at: std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis() as u64,
            },
        })
    }

    async fn request_playback(&mut self) -> Result<Response, SpotifyError> {
        let state = &mut self.state;
        if state
            .access_token
            .as_ref()
            .is_none_or(|(_, expiry)| Instant::now() >= *expiry)
        {
            let response = self
                .http
                .post("https://accounts.spotify.com/api/token")
                .basic_auth(&self.client_id, Some(&self.client_secret))
                .form(&[
                    ("grant_type", "refresh_token"),
                    ("refresh_token", &state.refresh_token),
                ])
                .send()
                .await?;
            let token = refresh_response(response).await?;
            state.access_token = Some((
                token.access_token,
                Instant::now() + Duration::from_secs(token.expires_in.saturating_sub(30)),
            ));
            if let Some(refresh_token) = token.refresh_token {
                state.refresh_token = refresh_token;
            }
        }

        Ok(self
            .http
            .get("https://api.spotify.com/v1/me/player/currently-playing")
            .bearer_auth(&state.access_token.as_ref().expect("token was refreshed").0)
            .send()
            .await?)
    }
}

async fn refresh_response(response: Response) -> Result<Token, SpotifyError> {
    let status = response.status();
    if matches!(status, StatusCode::BAD_REQUEST | StatusCode::UNAUTHORIZED) {
        let oauth_error = response.json::<TokenError>().await.ok();
        return Err(
            match oauth_error.as_ref().map(|error| error.error.as_str()) {
                Some("invalid_grant") => SpotifyError::RefreshTokenInvalid,
                Some("invalid_client") => SpotifyError::InvalidCredentials,
                _ => SpotifyError::Http(status),
            },
        );
    }

    Ok(checked(response)?.json::<Token>().await?)
}

fn checked(response: Response) -> Result<Response, SpotifyError> {
    if response.status() == StatusCode::TOO_MANY_REQUESTS {
        let seconds = response
            .headers()
            .get(header::RETRY_AFTER)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse().ok())
            .unwrap_or(30);
        return Err(SpotifyError::RateLimited(Duration::from_secs(
            seconds.min(86_400),
        )));
    }
    Ok(response.error_for_status()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playing(track: &str, progress_ms: u64, sampled_at: u64) -> Playback {
        Playback::Playing {
            song: Song {
                name: track.into(),
                artists: vec!["Artist".into()],
                image_url: None,
                url: format!("https://open.spotify.com/track/{track}"),
                duration_ms: 180_000,
                progress_ms,
                sampled_at,
            },
        }
    }

    #[test]
    fn suppresses_regular_progress_and_detects_seeks_and_accumulated_drift() {
        let sent = playing("a", 30_000, 100_000);
        assert!(!playing("a", 33_140, 103_000).needs_update_from(&sent));
        assert!(!playing("a", 36_600, 106_000).needs_update_from(&sent));
        assert!(playing("a", 40_200, 109_000).needs_update_from(&sent));
        assert!(playing("a", 52_000, 103_000).needs_update_from(&sent));
        assert!(playing("a", 12_000, 103_000).needs_update_from(&sent));
    }

    #[test]
    fn sends_track_changes_repeat_and_playback_state_transitions() {
        let sent = playing("a", 178_000, 100_000);
        assert!(!playing("a", 180_000, 103_000).needs_update_from(&sent));
        assert!(playing("a", 1_000, 103_000).needs_update_from(&sent));
        assert!(playing("b", 179_000, 101_000).needs_update_from(&sent));
        assert!(Playback::Idle.needs_update_from(&sent));
        assert!(sent.needs_update_from(&Playback::Idle));
        assert!(Playback::Error.needs_update_from(&sent));
        assert!(sent.needs_update_from(&Playback::Error));
        assert!(!Playback::Idle.needs_update_from(&Playback::Idle));
        assert!(!Playback::Error.needs_update_from(&Playback::Error));
    }

    #[test]
    fn polls_at_track_end_before_the_regular_interval() {
        assert_eq!(track_poll_delay(180_000, 120_000), POLL_INTERVAL);
        assert_eq!(
            track_poll_delay(180_000, 177_630),
            Duration::from_millis(2_370)
        );
    }

    #[test]
    fn avoids_immediate_retries_if_spotify_still_reports_the_finished_track() {
        assert_eq!(track_poll_delay(180_000, 179_999), MIN_TRACK_END_DELAY);
        assert_eq!(track_poll_delay(180_000, 180_000), MIN_TRACK_END_DELAY);
    }
}
