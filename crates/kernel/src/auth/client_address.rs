//! Where a request comes from, to limit what anyone may do without signing in.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use axum::Router;
use axum::extract::{ConnectInfo, Request};
use axum::http::{HeaderMap, HeaderName};
use axum::middleware::{self, Next};

/// Network address of whoever sent a request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClientAddress(pub IpAddr);

impl ClientAddress {
    /// When nothing tells it: all those requests count together.
    pub(super) const UNKNOWN: Self = Self(IpAddr::V4(Ipv4Addr::UNSPECIFIED));

    /// What the requests of a same place have in common. With IPv6, anyone has
    /// a whole /64 of their own.
    pub(super) fn place(self) -> String {
        match self.0.to_canonical() {
            IpAddr::V4(address) => address.to_string(),
            IpAddr::V6(address) => {
                let network = address.to_bits() & (u128::MAX << 64);
                format!("{}/64", Ipv6Addr::from_bits(network))
            }
        }
    }
}

/// Tells each request where it comes from. `header` is the one in which the
/// proxy in front of the server writes it: without a proxy, anyone could.
pub fn with_client_address(router: Router, header: Option<HeaderName>) -> Router {
    router.layer(middleware::from_fn(
        move |mut request: Request, next: Next| {
            let written = header
                .as_ref()
                .and_then(|header| last_address(request.headers(), header));
            let connected = || {
                let info = request.extensions().get::<ConnectInfo<SocketAddr>>();
                info.map(|ConnectInfo(address)| address.ip())
            };
            if let Some(address) = written.or_else(connected) {
                request.extensions_mut().insert(ClientAddress(address));
            }
            next.run(request)
        },
    ))
}

/// A proxy adds its own at the end: what comes before may be made up.
fn last_address(headers: &HeaderMap, name: &HeaderName) -> Option<IpAddr> {
    let value = headers.get_all(name).iter().next_back()?.to_str().ok()?;
    value.rsplit(',').next()?.trim().parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_an_address_or_a_network() {
        for (address, place) in [
            ("203.0.113.7", "203.0.113.7"),
            ("::ffff:203.0.113.7", "203.0.113.7"),
            ("2001:db8:1:2:3:4:5:6", "2001:db8:1:2::/64"),
        ] {
            assert_eq!(ClientAddress(address.parse().unwrap()).place(), place);
        }
    }

    #[test]
    fn only_what_the_proxy_wrote_counts() {
        let name = HeaderName::from_static("x-forwarded-for");
        let mut headers = HeaderMap::new();
        assert_eq!(last_address(&headers, &name), None);
        headers.append(&name, "198.51.100.1".parse().unwrap());
        headers.append(&name, "198.51.100.2, 203.0.113.7".parse().unwrap());
        let expected = Some("203.0.113.7".parse().unwrap());
        assert_eq!(last_address(&headers, &name), expected);
        headers.append(&name, "unknown".parse().unwrap());
        assert_eq!(last_address(&headers, &name), None);
    }
}
