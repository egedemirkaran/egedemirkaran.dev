import { createContext, useContext, useEffect, useState, type ReactNode } from 'react';

export interface DiscordActivity {
    id: string;
    name: string;
    type: number;
    application_id?: string;
    assets?: { large_image?: string };
    details?: string;
    state?: string;
    timestamps?: { start?: number; end?: number };
}

export interface DiscordPresence {
    discord_user: {
        id: string;
        username: string;
        global_name?: string | null;
        avatar: string | null;
        public_flags?: number;
        primary_guild?: {
            identity_enabled: boolean | null;
            identity_guild_id: string | null;
            tag: string | null;
            badge: string | null;
        } | null;
    };
    discord_status: string;
    activities: DiscordActivity[];
}

type GatewayMessage =
    | { op: 1; d: { heartbeat_interval: number } }
    | { op: 0; t: 'INIT_STATE'; d: Record<string, DiscordPresence> }
    | { op: 0; t: 'PRESENCE_UPDATE'; d: DiscordPresence };

const LanyardContext = createContext<{ presence?: DiscordPresence; unavailable: boolean }>({
    unavailable: false,
});

export function LanyardProvider({ id, children }: { id: string; children: ReactNode }) {
    const [presence, setPresence] = useState<DiscordPresence>();
    const [unavailable, setUnavailable] = useState(false);

    useEffect(() => {
        let socket: WebSocket | undefined;
        let heartbeat: number | undefined;
        let reconnect: number | undefined;
        let connectTimeout: number | undefined;
        let retryDelay = 1_000;
        let receivedLivePresence = false;
        const request = new AbortController();

        function update(next: DiscordPresence) {
            setPresence(next);
            setUnavailable(false);
        }

        async function loadInitialPresence() {
            try {
                const response = await fetch(`https://api.lanyard.rest/v1/users/${id}`, {
                    signal: AbortSignal.any([request.signal, AbortSignal.timeout(8_000)]),
                });
                const result = await response.json();
                if (!response.ok || !result.success || result.data?.discord_user?.id !== id) {
                    throw new Error('Lanyard presence unavailable');
                }
                if (!request.signal.aborted && !receivedLivePresence) update(result.data);
            } catch {
                if (!request.signal.aborted && !receivedLivePresence) setUnavailable(true);
            }
        }

        function connect() {
            const connection = new WebSocket('wss://api.lanyard.rest/socket');
            socket = connection;
            connectTimeout = window.setTimeout(() => connection.close(), 10_000);

            connection.onmessage = ({ data }) => {
                if (request.signal.aborted) return;
                let message: GatewayMessage;
                try {
                    message = JSON.parse(data);
                } catch {
                    return;
                }

                if (message.op === 1) {
                    connection.send(JSON.stringify({ op: 2, d: { subscribe_to_ids: [id] } }));
                    window.clearInterval(heartbeat);
                    heartbeat = window.setInterval(() => {
                        if (connection.readyState === WebSocket.OPEN) connection.send(JSON.stringify({ op: 3 }));
                    }, message.d.heartbeat_interval);
                } else if (message.op === 0) {
                    const next = message.t === 'INIT_STATE' ? message.d[id] : message.d;
                    if (next?.discord_user?.id !== id) return;
                    window.clearTimeout(connectTimeout);
                    retryDelay = 1_000;
                    receivedLivePresence = true;
                    update(next);
                }
            };

            connection.onclose = () => {
                window.clearInterval(heartbeat);
                window.clearTimeout(connectTimeout);
                if (request.signal.aborted) return;
                reconnect = window.setTimeout(connect, retryDelay);
                retryDelay = Math.min(retryDelay * 2, 30_000);
            };
        }

        // Defer network activity so React's development effect replay does not open twice.
        reconnect = window.setTimeout(() => {
            void loadInitialPresence();
            connect();
        }, 0);
        return () => {
            request.abort();
            if (socket) socket.onclose = null;
            socket?.close();
            window.clearInterval(heartbeat);
            window.clearTimeout(connectTimeout);
            window.clearTimeout(reconnect);
        };
    }, [id]);

    return <LanyardContext.Provider value={{ presence, unavailable }}>
        {children}
    </LanyardContext.Provider>;
}

export function useLanyard() {
    return useContext(LanyardContext);
}
