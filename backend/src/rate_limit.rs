use crate::ApiResponse;
use axum::{
    extract::ConnectInfo,
    http::{HeaderValue, Request, StatusCode, header},
    response::IntoResponse,
    routing::MethodRouter,
};
use std::{
    net::{IpAddr, SocketAddr},
    time::Duration,
};
use tower_governor::{
    GovernorError, GovernorLayer, governor::GovernorConfigBuilder, key_extractor::KeyExtractor,
};

#[derive(Clone)]
struct ClientIp(Option<IpAddr>);

impl KeyExtractor for ClientIp {
    type Key = IpAddr;

    fn extract<T>(&self, request: &Request<T>) -> Result<IpAddr, GovernorError> {
        let ConnectInfo(peer) = request
            .extensions()
            .get::<ConnectInfo<SocketAddr>>()
            .ok_or(GovernorError::UnableToExtractKey)?;
        let peer = peer.ip().to_canonical();
        if self.0 != Some(peer) {
            return Ok(peer);
        }

        let mut values = request.headers().get_all("cf-connecting-ip").iter();
        let ip = match (values.next(), values.next()) {
            (Some(value), None) => value
                .to_str()
                .ok()
                .and_then(|value| value.parse::<IpAddr>().ok()),
            _ => None,
        };
        Ok(ip.map(|ip| ip.to_canonical()).unwrap_or(peer))
    }
}

pub fn limit<S: Clone + Send + Sync + 'static>(
    route: MethodRouter<S>,
    trusted_proxy: Option<IpAddr>,
    refill_seconds: u64,
    burst: u32,
) -> MethodRouter<S> {
    let config = GovernorConfigBuilder::default()
        .per_second(refill_seconds)
        .burst_size(burst)
        .key_extractor(ClientIp(trusted_proxy.map(|ip| ip.to_canonical())))
        .finish()
        .expect("rate limits must have a positive refill interval and burst size");

    let limiter = config.limiter().clone();
    tokio::spawn(async move {
        let mut cleanup = tokio::time::interval(Duration::from_secs(60));
        loop {
            cleanup.tick().await;
            limiter.retain_recent();
        }
    });

    route.route_layer(GovernorLayer::new(config).error_handler(|error| {
        match error {
            GovernorError::TooManyRequests { wait_time, .. } => {
                let mut response =
                    ApiResponse::error(StatusCode::TOO_MANY_REQUESTS, "Too many requests.")
                        .into_response();
                response
                    .headers_mut()
                    .insert(header::RETRY_AFTER, HeaderValue::from(wait_time.max(1)));
                response
                    .headers_mut()
                    .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
                response
            }
            _ => ApiResponse::error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Unable to identify client.",
            )
            .into_response(),
        }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn honors_cloudflare_header_only_from_trusted_proxy() {
        let proxy: IpAddr = "127.0.0.1".parse().unwrap();
        let visitor: IpAddr = "2001:db8::1".parse().unwrap();
        let mut request = Request::builder()
            .extension(ConnectInfo(SocketAddr::new(proxy, 40000)))
            .header("cf-connecting-ip", "2001:db8::1")
            .body(())
            .unwrap();

        assert_eq!(ClientIp(Some(proxy)).extract(&request).unwrap(), visitor);
        assert_eq!(ClientIp(None).extract(&request).unwrap(), proxy);
        request
            .headers_mut()
            .append("cf-connecting-ip", HeaderValue::from_static("192.0.2.1"));
        assert_eq!(ClientIp(Some(proxy)).extract(&request).unwrap(), proxy);
    }
}
