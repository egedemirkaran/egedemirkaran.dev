import { createContext, useContext, useEffect, useState, type ReactNode } from 'react';
import { getBackendUrl } from './backend';

export interface SpotifySong {
    name: string;
    artists: string[];
    imageUrl: string | null;
    url: string;
    durationMs: number;
    progressMs: number;
    sampledAt: number;
}

type Playback = { status: 'idle' | 'error' | 'connecting' } | { status: 'playing'; song: SpotifySong };

const connecting: Playback = { status: 'connecting' };
const unavailable: Playback = { status: 'error' };
const SpotifyContext = createContext<Playback>(connecting);

export function SpotifyProvider({ children }: { children: ReactNode }) {
    const [playback, setPlayback] = useState<Playback>(connecting);

    useEffect(() => {
        const url = new URL('/ws/spotify', getBackendUrl());
        url.protocol = url.protocol === 'https:' ? 'wss:' : 'ws:';

        let socket: WebSocket | undefined;
        let retry: number | undefined;
        let retryDelay = 1_000;

        function disconnect() {
            window.clearTimeout(retry);
            const previous = socket;
            socket = undefined;
            previous?.close();
        }

        function connect() {
            const connection = new WebSocket(url);
            socket = connection;
            connection.onmessage = event => {
                if (socket !== connection) return;
                try {
                    const next: Playback = JSON.parse(event.data);
                    setPlayback(next);
                    retryDelay = 1_000;
                } catch {
                    setPlayback(unavailable);
                }
            };
            connection.onclose = () => {
                if (socket !== connection) return;
                socket = undefined;
                setPlayback(unavailable);
                retry = window.setTimeout(connect, retryDelay + Math.random() * 250);
                retryDelay = Math.min(retryDelay * 2, 30_000);
            };
        }

        function resume() {
            setPlayback(connecting);
            retryDelay = 1_000;
            connect();
        }

        // Defer the initial socket so React's development effect replay doesn't connect twice.
        retry = window.setTimeout(connect, 0);
        window.addEventListener('pagehide', disconnect);
        window.addEventListener('pageshow', onPageShow);
        function onPageShow(event: PageTransitionEvent) {
            if (event.persisted) resume();
        }

        return () => {
            disconnect();
            window.removeEventListener('pagehide', disconnect);
            window.removeEventListener('pageshow', onPageShow);
        };
    }, []);

    return <SpotifyContext.Provider value={playback}>{children}</SpotifyContext.Provider>;
}

export function useSpotify(): Playback {
    return useContext(SpotifyContext);
}
