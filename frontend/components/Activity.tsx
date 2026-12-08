import { useCallback, useState } from 'react';
import { FiClock, FiMusic } from 'react-icons/fi';
import { IoGameControllerOutline } from 'react-icons/io5';
import { SiSpotify } from 'react-icons/si';
import { Counter } from './Counter';
import { useSpotify } from '../util/spotify';
import type { DiscordActivity, DiscordPresence } from '../util/lanyard';

interface ActivityItem {
    id: string;
    name: string;
    imageURL: string | null;
    state?: string;
    details?: string;
    timestamps?: { start?: number; end?: number };
    trackUrl?: string;
    type?: number;
}

function ActivityArtwork({ src, music }: { src: string | null; music: boolean }) {
    const [unavailable, setUnavailable] = useState(false);
    const [loaded, setLoaded] = useState(false);
    const checkImage = useCallback((image: HTMLImageElement | null) => {
        if (!image?.complete) return;
        if (image.naturalWidth > 0) setLoaded(true);
        else setUnavailable(true);
    }, []);
    const FallbackIcon = music ? FiMusic : IoGameControllerOutline;
    const loading = src && !unavailable && !loaded;

    return <div className={`grid aspect-square w-16 shrink-0 place-items-center overflow-hidden rounded-md sm:w-[84px] ${loading ? 'bg-slate-700 motion-safe:animate-pulse' : 'bg-slate-900/70'}`}>
        {src && !unavailable ? (
            // eslint-disable-next-line @next/next/no-img-element -- Render artwork directly from Spotify and Discord.
            <img ref={checkImage} src={src} alt="" className={`h-full w-full object-contain ${loaded ? '' : 'opacity-0'}`} width={84} height={84} decoding="async" onLoad={() => setLoaded(true)} onError={() => setUnavailable(true)} />
        ) : <FallbackIcon aria-hidden="true" className="h-6 w-6 text-slate-400" />}
    </div>;
}

function activityImage(activity: DiscordActivity) {
    const image = activity.assets?.large_image;
    if (!image) return null;
    if (image.startsWith('mp:')) return `https://media.discordapp.net/${image.slice(3)}`;
    return activity.application_id ? `https://cdn.discordapp.com/app-assets/${activity.application_id}/${image}.webp` : null;
}

export function Activity({ user, discordLoading, discordUnavailable, className = '' }: {
    user?: DiscordPresence;
    discordLoading: boolean;
    discordUnavailable: boolean;
    className?: string;
}) {
    const playback = useSpotify();
    const loading = discordLoading || playback.status === 'connecting';
    const items: ActivityItem[] = [];

    if (playback.status === 'playing') {
        const { song } = playback;
        const start = song.sampledAt - song.progressMs;
        items.push({
            id: 'spotify:1', name: song.name, imageURL: song.imageUrl,
            state: song.artists.join(', '),
            timestamps: { start, end: start + song.durationMs }, trackUrl: song.url,
        });
    }

    for (const activity of user?.activities ?? []) {
        if (activity.name === 'Spotify' || activity.id === 'spotify:1' || activity.type === 4) continue;
        items.push({
            id: activity.id, name: activity.name, imageURL: activityImage(activity),
            state: activity.state, details: activity.details, timestamps: activity.timestamps,
            type: activity.type,
        });
    }

    if (!items.length && !loading) {
        const unavailable = discordUnavailable || playback.status === 'error';
        if (unavailable) {
            return <p className={`text-base text-slate-400 ${className}`}>Activity unavailable.</p>;
        }

        return <p className={`text-sm text-slate-400 ${className}`} data-activity-state="empty">No activity right now.</p>;
    }

    return <ul className={`divide-y divide-slate-700 rounded-lg border border-slate-700 bg-slate-900/30 ${className}`}>
        {items.map(({ id, name, imageURL, state, details, timestamps, trackUrl, type }) => (
            <li key={id} className="flex items-start gap-3 px-3 py-4 sm:items-center sm:gap-5 sm:px-5">
                <ActivityArtwork key={imageURL} src={imageURL} music={Boolean(trackUrl)} />
                <div className="min-w-0 flex-1 sm:flex sm:items-center sm:gap-5">
                    <div className="min-w-0 flex-1 break-words">
                        {trackUrl && (
                            <p className="mb-1 flex items-center gap-1.5 text-xs font-medium leading-4 text-slate-300">
                                <SiSpotify aria-hidden="true" className="shrink-0 text-[#1ed760]" /> Spotify
                            </p>
                        )}
                        {type === 0 && <p className="mb-1 text-xs font-medium leading-4 text-slate-400">Playing</p>}
                        <h2 className="text-lg font-semibold leading-snug text-white sm:text-xl">
                            {trackUrl ? <a href={trackUrl} target="_blank" rel="noreferrer" className="hover:underline focus-visible:underline">{name}</a> : name}
                        </h2>
                        {details && <p className="mt-0.5 text-sm leading-snug text-slate-300">{details}</p>}
                        {state && state !== details && <p className="mt-0.5 text-sm leading-snug text-slate-400">{state}</p>}
                        {trackUrl && timestamps?.start != null && (
                            <div className="mt-2 text-xs leading-4 tabular-nums text-slate-400">
                                <Counter start={timestamps.start} end={timestamps.end} showProgress />
                            </div>
                        )}
                    </div>
                    {!trackUrl && timestamps?.start != null && (
                        <div className="mt-2 flex shrink-0 items-center gap-1.5 whitespace-nowrap text-xs leading-4 tabular-nums text-slate-400 sm:mt-0">
                            <FiClock aria-hidden="true" />
                            <span className="sr-only">Elapsed time</span>
                            <Counter start={timestamps.start} end={timestamps.end} />
                        </div>
                    )}
                </div>
            </li>
        ))}
        {loading && items.length === 0 && (
            <li className="px-3 py-4 sm:px-5">
                <div role="status" className="flex items-center gap-3 sm:gap-5">
                    <span className="sr-only">Loading activity</span>
                    <div aria-hidden="true" className="aspect-square w-16 shrink-0 rounded-md bg-slate-700 motion-safe:animate-pulse sm:w-[84px]" />
                    <div aria-hidden="true" className="min-w-0 flex-1 space-y-2 motion-safe:animate-pulse">
                        <div className="h-4 w-36 max-w-full rounded bg-slate-700" />
                        <div className="h-3 w-24 max-w-full rounded bg-slate-700" />
                    </div>
                </div>
            </li>
        )}
    </ul>;
}
