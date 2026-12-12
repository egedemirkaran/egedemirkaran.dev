const defaultBackendUrl = 'https://pbackend.egedemirkaran.dev';
const localBackendUrl = 'http://127.0.0.1:3001';

export function getBackendUrl() {
    const configured = process.env.NEXT_PUBLIC_BACKEND_URL;
    const fallback = process.env.NODE_ENV === 'development' ? localBackendUrl : defaultBackendUrl;
    return (configured || fallback).replace(/\/+$/, '');
}
