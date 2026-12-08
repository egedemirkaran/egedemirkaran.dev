use std::sync::Arc;

use axum::{
    Json,
    extract::State,
    http::{StatusCode, header},
    response::IntoResponse,
};
use serde::Serialize;
use tokio::sync::Mutex;

use crate::{ApiResponse, spotify::Spotify, weather::WeatherService};

#[derive(Clone)]
pub(crate) struct HealthState {
    pub spotify: Option<Arc<Mutex<Spotify>>>,
    pub weather: WeatherService,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ServiceStatus {
    Healthy,
    Unavailable,
    RefreshTokenInvalid,
    InvalidCredentials,
    RateLimited,
    NotConfigured,
}

#[derive(Serialize)]
struct Health {
    status: &'static str,
    spotify: ServiceStatus,
    weather: ServiceStatus,
    weather_serving_stale: bool,
}

fn overall(
    spotify: ServiceStatus,
    weather: ServiceStatus,
) -> (StatusCode, &'static str, &'static str) {
    match (spotify, weather) {
        (ServiceStatus::Healthy, ServiceStatus::Healthy) => {
            (StatusCode::OK, "healthy", "Both services are healthy.")
        }
        (ServiceStatus::Healthy, _) | (_, ServiceStatus::Healthy) => (
            StatusCode::OK,
            "partial_outage",
            "One service is unavailable.",
        ),
        _ => (
            StatusCode::SERVICE_UNAVAILABLE,
            "unhealthy",
            "Both services are unavailable.",
        ),
    }
}

pub(crate) async fn check(State(state): State<HealthState>) -> impl IntoResponse {
    let spotify = async {
        match state.spotify {
            Some(spotify) => spotify.lock().await.health().await,
            None => ServiceStatus::NotConfigured,
        }
    };
    let (spotify, (weather, weather_serving_stale)) = tokio::join!(spotify, state.weather.health());
    let (code, status, message) = overall(spotify, weather);

    (
        code,
        [(header::CACHE_CONTROL, "no-store")],
        Json(ApiResponse {
            success: code.is_success(),
            message,
            data: Some(Health {
                status,
                spotify,
                weather,
                weather_serving_stale,
            }),
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unhealthy_requires_both_services_to_fail() {
        use ServiceStatus::*;

        for failure in [
            Unavailable,
            RefreshTokenInvalid,
            InvalidCredentials,
            RateLimited,
            NotConfigured,
        ] {
            assert_eq!(overall(failure, Healthy).1, "partial_outage");
            assert_eq!(overall(Healthy, failure).1, "partial_outage");
            assert_eq!(
                overall(failure, Unavailable).0,
                StatusCode::SERVICE_UNAVAILABLE
            );
        }
        assert_eq!(overall(Healthy, Healthy).1, "healthy");
    }
}
