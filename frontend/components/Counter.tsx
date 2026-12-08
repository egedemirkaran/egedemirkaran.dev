import { useEffect, useState } from 'react';

function formatDuration(ms: number, showHours: boolean) {
    const seconds = Math.floor(Math.max(0, ms) / 1000);
    const hours = Math.floor(seconds / 3600);
    const minutes = Math.floor(seconds / 60);
    const pad = (value: number) => String(value).padStart(2, '0');
    const clock = `${pad(showHours ? minutes % 60 : minutes)}:${pad(seconds % 60)}`;
    return showHours && hours > 0 ? `${pad(hours)}:${clock}` : clock;
}

export function Counter({ start, end, showProgress = false }: { start: number; end?: number; showProgress?: boolean }) {
    const [now, setNow] = useState(Date.now);
    useEffect(() => {
        const update = () => setNow(Date.now());
        update();
        const id = setInterval(update, 1000);
        return () => clearInterval(id);
    }, [start]);

    const elapsedMs = Math.max(0, Math.min(now, end ?? now) - start);
    const elapsed = formatDuration(elapsedMs, true);
    if (end == null) return <span>{elapsed}</span>;

    const durationMs = end - start;
    const duration = formatDuration(durationMs, showProgress);
    if (!showProgress || durationMs <= 0) return <span>{elapsed} / {duration}</span>;

    return <>
        <div aria-hidden="true" className="h-1 overflow-hidden rounded-full bg-slate-700">
            <div className="h-full rounded-full bg-[#1ed760]" style={{ width: `${elapsedMs / durationMs * 100}%` }} />
        </div>
        <div className="mt-1 flex justify-between gap-2">
            <span>{elapsed}</span>
            <span>{duration}</span>
        </div>
    </>;
}
