import { createContext, useContext, useEffect, useState, type ReactNode } from 'react';
import { getBackendUrl } from './backend';

interface Weather {
    city: string;
    temperature: number;
    feelsLike?: number | null;
    humidity?: number | null;
    windKmh?: number | null;
    description: string;
    icon: string;
}

type WeatherResponse =
    | { success: true; message: string; data: Weather }
    | { success: false; message: string; data: null };

const WeatherContext = createContext<Weather | null | undefined>(undefined);

export function WeatherProvider({ children }: { children: ReactNode }) {
    const [weather, setWeather] = useState<Weather | null>();

    useEffect(() => {
        const request = new AbortController();
        let timer: number;

        async function refresh() {
            let delay = 30 * 60_000;
            try {
                const response = await fetch(`${getBackendUrl()}/api/weather`, {
                    signal: AbortSignal.any([request.signal, AbortSignal.timeout(8_000)]),
                });
                if (!response.ok) throw new Error('Weather unavailable');
                const current: WeatherResponse = await response.json();
                if (!current.success) throw new Error(current.message);
                if (!request.signal.aborted) setWeather(current.data);
            } catch {
                if (!request.signal.aborted) setWeather(previous => previous ?? null);
                delay = 60_000;
            }
            if (!request.signal.aborted) timer = window.setTimeout(refresh, delay);
        }

        timer = window.setTimeout(refresh, 0);
        return () => {
            request.abort();
            window.clearTimeout(timer);
        };
    }, []);

    return <WeatherContext.Provider value={weather}>{children}</WeatherContext.Provider>;
}

export function useWeather() {
    return useContext(WeatherContext);
}
