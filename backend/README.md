# Backend

Rust/Axum service for `egedemirkaran.dev`. It streams Spotify playback and serves cached weather data to the Next.js frontend.

See [.env.example](.env.example) for available settings. The default listen address is `127.0.0.1:3001`.

The browser-facing backend origin is `https://pbackend.egedemirkaran.dev`. `CORS_ALLOWED_ORIGINS` is a comma-separated allowlist of website origins; its default allows the production website and the standard local development and preview ports. WebSocket connections also use the direct backend origin and do not rely on CORS headers.

## Spotify

Axum refreshes the access token automatically. It normally polls every 3 seconds while viewers are connected and checks near the expected end of a track. New viewers receive the latest cached snapshot when available. After the last viewer leaves, the baseline polling interval increases to 10 seconds. Polling stops and the snapshot is cleared after 30 minutes without viewers. Paused playback, empty sessions, and non-music items are reported as idle. Missing Spotify settings cause the WebSocket to report an error state.

## Weather

`GET /api/weather` caches a successful OpenWeatherMap reading for 30 minutes and serves the last successful reading if a refresh fails.

## Health

`GET /health` reports `data.status` as `healthy` or `partial_outage` with HTTP `200`. When both integrations are unavailable, it returns `unhealthy` with HTTP `503`. The `data.spotify` and `data.weather` fields report the individual results. Spotify reports `refresh_token_invalid` when Spotify rejects the refresh token with `invalid_grant`. `data.weather_serving_stale` indicates that the weather endpoint can still serve its last successful reading after a failed refresh.

Spotify health reuses results for up to 30 seconds. Weather health follows the existing weather cache and retry interval.

## Rate limits

- `/api/weather` allows 60 requests per minute per client IP, with a burst of 60 and one request replenished every second.
- `/ws/spotify` allows 30 connection attempts per minute per client IP, with a burst of 30 and one attempt replenished every two seconds. Established WebSocket connections continue streaming normally.
- `/health` is exempt. Requests over the limit receive HTTP `429`, a `Retry-After` header in seconds, and the usual JSON envelope with `success: false` and `data: null`.

`tower_governor` tracks the quotas in memory per Axum process. By default, Axum identifies clients by the TCP peer address. Set `RATE_LIMIT_TRUSTED_PROXY_IP` to the immediate proxy IP as seen by Axum to accept a single valid `CF-Connecting-IP` header from that peer. Missing or invalid headers fall back to the peer address.

## License

[MIT License](../LICENSE).
