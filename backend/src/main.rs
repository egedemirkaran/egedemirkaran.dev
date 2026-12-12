mod health;
mod rate_limit;
mod spotify;
mod stream;
mod weather;

use axum::http::{HeaderValue, Method};
use axum::{
    Json, Router,
    extract::{State, WebSocketUpgrade},
    http::StatusCode,
    response::Response,
    routing::get,
};
use serde::Serialize;
use spotify::Spotify;
use std::{
    env,
    net::{IpAddr, SocketAddr},
};
use stream::PlaybackStream;
use tokio::net::TcpListener;
use tower_http::cors::{Any, CorsLayer};

#[derive(Serialize)]
struct ApiResponse<T> {
    success: bool,
    message: &'static str,
    data: Option<T>,
}

impl<T> ApiResponse<T> {
    fn success(message: &'static str, data: T) -> Json<Self> {
        Json(Self {
            success: true,
            message,
            data: Some(data),
        })
    }
}

impl ApiResponse<()> {
    fn error(status: StatusCode, message: &'static str) -> (StatusCode, Json<Self>) {
        (
            status,
            Json(Self {
                success: false,
                message,
                data: None,
            }),
        )
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt::init();
    if let Err(error) = dotenvy::from_path(".env")
        && !error.not_found()
    {
        tracing::warn!("Could not load the local .env file");
    }

    let addr: SocketAddr = env::var("BIND_ADDR")
        .unwrap_or_else(|_| "127.0.0.1:3001".into())
        .parse()?;
    let trusted_proxy: Option<IpAddr> = match env::var("RATE_LIMIT_TRUSTED_PROXY_IP") {
        Ok(value) if !value.trim().is_empty() => Some(value.trim().parse()?),
        Ok(_) | Err(env::VarError::NotPresent) => None,
        Err(error) => return Err(error.into()),
    };
    let cors_origins =
        env::var("CORS_ALLOWED_ORIGINS").unwrap_or_else(|_| "https://egedemirkaran.dev".into());

    let cors_origins = cors_origins
        .split(',')
        .map(str::trim)
        .filter(|origin| !origin.is_empty())
        .map(str::parse::<HeaderValue>)
        .collect::<Result<Vec<_>, _>>()?;
    let spotify = Spotify::from_env()?;
    if spotify.is_none() {
        tracing::warn!("Spotify is not configured");
    }
    let spotify = spotify.map(|spotify| std::sync::Arc::new(tokio::sync::Mutex::new(spotify)));
    let weather = weather::WeatherService::from_env()?;

    let app = Router::new()
        .route(
            "/ws/spotify",
            rate_limit::limit(get(spotify_websocket), trusted_proxy, 2, 30),
        )
        .with_state(PlaybackStream::start(spotify.clone()))
        .merge(
            Router::new()
                .route(
                    "/api/weather",
                    rate_limit::limit(get(weather::current_weather), trusted_proxy, 1, 60),
                )
                .with_state(weather.clone()),
        )
        .merge(
            Router::new()
                .route("/health", get(health::check))
                .with_state(health::HealthState { spotify, weather }),
        )
        .fallback(not_found)
        .layer(
            CorsLayer::new()
                .allow_origin(cors_origins)
                .allow_methods([Method::GET])
                .allow_headers(Any),
        );

    let listener = TcpListener::bind(addr).await?;
    tracing::info!(address = %listener.local_addr()?, "Listening");
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(async {
        let _ = tokio::signal::ctrl_c().await;
    })
    .await?;
    Ok(())
}

async fn not_found() -> (StatusCode, Json<ApiResponse<()>>) {
    ApiResponse::error(
        StatusCode::NOT_FOUND,
        "The requested endpoint was not found.",
    )
}

async fn spotify_websocket(
    State(stream): State<PlaybackStream>,
    upgrade: WebSocketUpgrade,
) -> Response {
    upgrade
        .max_message_size(1024)
        .max_frame_size(1024)
        .on_upgrade(move |socket| stream.serve(socket))
}
