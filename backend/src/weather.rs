use axum::{Json, extract::State, http::StatusCode};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::{env, sync::Arc, time::Duration};
use tokio::{sync::Mutex, time::Instant};

use crate::{ApiResponse, health::ServiceStatus};

const CACHE_TTL: Duration = Duration::from_secs(30 * 60);
const RETRY_DELAY: Duration = Duration::from_secs(60);

#[derive(Clone)]
pub struct WeatherService(Option<Arc<WeatherSource>>);

struct WeatherSource {
    client: Client,
    lat: f64,
    lon: f64,
    api_key: String,
    cache: Mutex<Cache>,
}

#[derive(Default)]
struct Cache {
    weather: Option<Weather>,
    refresh_at: Option<Instant>,
    failure: Option<ServiceStatus>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Weather {
    city: String,
    temperature: f64,
    feels_like: Option<f64>,
    humidity: Option<u8>,
    wind_kmh: Option<f64>,
    description: String,
    icon: String,
}

#[derive(Deserialize)]
struct CurrentWeather {
    name: String,
    main: Temperature,
    wind: Option<Wind>,
    weather: Vec<Condition>,
}

#[derive(Deserialize)]
struct Temperature {
    temp: f64,
    feels_like: Option<f64>,
    humidity: Option<u8>,
}

#[derive(Deserialize)]
struct Wind {
    speed: Option<f64>,
}

#[derive(Deserialize)]
struct Condition {
    description: String,
    icon: String,
}

impl WeatherService {
    pub fn from_env() -> Result<Self, Box<dyn std::error::Error>> {
        let Ok(api_key) = env::var("WEATHER_API_KEY") else {
            return Ok(Self(None));
        };
        if api_key.trim().is_empty() {
            return Ok(Self(None));
        }

        let lat: f64 = env::var("WEATHER_COORDS_LAT")?.parse()?;
        let lon: f64 = env::var("WEATHER_COORDS_LON")?.parse()?;
        if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
            return Err("Invalid weather coordinates".into());
        }

        Ok(Self(Some(Arc::new(WeatherSource {
            client: Client::builder().timeout(Duration::from_secs(5)).build()?,
            lat,
            lon,
            api_key,
            cache: Mutex::new(Cache::default()),
        }))))
    }

    pub(crate) async fn health(&self) -> (ServiceStatus, bool) {
        let Some(source) = &self.0 else {
            return (ServiceStatus::NotConfigured, false);
        };
        let mut cache = source.cache.lock().await;
        source.refresh_if_due(&mut cache).await;
        (
            cache.failure.unwrap_or(ServiceStatus::Healthy),
            cache.failure.is_some() && cache.weather.is_some(),
        )
    }
}

impl WeatherSource {
    async fn refresh_if_due(&self, cache: &mut Cache) {
        if cache
            .refresh_at
            .is_some_and(|deadline| Instant::now() < deadline)
        {
            return;
        }

        let delay = match self.fetch().await {
            Ok(weather) => {
                cache.weather = Some(weather);
                cache.failure = None;
                CACHE_TTL
            }
            Err(status) => {
                tracing::warn!(%status, "OpenWeatherMap request failed");
                cache.failure = Some(match status {
                    StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => {
                        ServiceStatus::InvalidCredentials
                    }
                    StatusCode::TOO_MANY_REQUESTS => ServiceStatus::RateLimited,
                    _ => ServiceStatus::Unavailable,
                });
                RETRY_DELAY
            }
        };
        cache.refresh_at = Some(Instant::now() + delay);
    }

    async fn fetch(&self) -> Result<Weather, StatusCode> {
        let response = self
            .client
            .get("https://api.openweathermap.org/data/2.5/weather")
            .query(&[
                ("lat", self.lat.to_string()),
                ("lon", self.lon.to_string()),
                ("appid", self.api_key.clone()),
                ("units", "metric".into()),
            ])
            .send()
            .await
            .map_err(|_| StatusCode::BAD_GATEWAY)?;
        let status = response.status();
        if !status.is_success() {
            return Err(status);
        }
        let current: CurrentWeather = response.json().await.map_err(|_| StatusCode::BAD_GATEWAY)?;
        let condition = current
            .weather
            .into_iter()
            .next()
            .ok_or(StatusCode::BAD_GATEWAY)?;

        Ok(Weather {
            city: current.name,
            temperature: current.main.temp,
            feels_like: current.main.feels_like,
            humidity: current.main.humidity,
            wind_kmh: current
                .wind
                .and_then(|wind| wind.speed)
                .map(|speed| speed * 3.6),
            description: condition.description,
            icon: condition.icon,
        })
    }
}

pub(crate) async fn current_weather(
    State(WeatherService(source)): State<WeatherService>,
) -> Result<Json<ApiResponse<Weather>>, (StatusCode, Json<ApiResponse<()>>)> {
    let source = source.ok_or_else(|| {
        ApiResponse::error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Weather is not configured.",
        )
    })?;
    let mut cache = source.cache.lock().await;
    source.refresh_if_due(&mut cache).await;

    cache
        .weather
        .clone()
        .map(|weather| ApiResponse::success("Current weather retrieved.", weather))
        .ok_or_else(|| {
            ApiResponse::error(
                StatusCode::BAD_GATEWAY,
                "Weather is temporarily unavailable.",
            )
        })
}
