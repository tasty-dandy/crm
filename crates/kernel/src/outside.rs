//! Requests to servers that tenants name: nothing here trusts them. Only public
//! addresses are contacted, and answers are limited in time and size.

use std::future::Future;
use std::net::{IpAddr, SocketAddr};
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use openidconnect::reqwest::dns::{Addrs, Name, Resolve, Resolving};
use openidconnect::url::{Host, Url};
use openidconnect::{AsyncHttpClient, HttpClientError, HttpRequest, HttpResponse, http, reqwest};

const MAX_RESPONSE_BYTES: usize = 1024 * 1024;

pub(crate) fn is_local_http(url: &Url) -> bool {
    url.scheme() == "http"
        && match url.host() {
            Some(Host::Domain(name)) => name == "localhost",
            Some(Host::Ipv4(ip)) => ip.is_loopback(),
            Some(Host::Ipv6(ip)) => ip.is_loopback(),
            None => false,
        }
}

/// Checks every address before contacting it, including those found in answers.
#[derive(Clone)]
pub(crate) struct Http {
    client: reqwest::Client,
    pub allow_private_network: bool,
}

impl Http {
    /// Redirections are not followed: they are answers like others.
    pub fn new(allow_private_network: bool) -> std::result::Result<Self, reqwest::Error> {
        let mut client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(10));
        if !allow_private_network {
            // A proxy would resolve names itself, without our check.
            client = client.no_proxy().dns_resolver(Arc::new(PublicOnly));
        }
        Ok(Self {
            client: client.build()?,
            allow_private_network,
        })
    }

    pub fn allows(&self, url: &Url) -> bool {
        if self.allow_private_network {
            url.scheme() == "https" || is_local_http(url)
        } else {
            // Names are checked once resolved, but plain addresses never are.
            url.scheme() == "https" && matches!(url.host(), Some(Host::Domain(_)))
        }
    }

    pub async fn send(
        &self,
        request: HttpRequest,
    ) -> std::result::Result<HttpResponse, HttpClientError<reqwest::Error>> {
        let request: reqwest::Request = request.try_into().map_err(Box::new)?;
        if !self.allows(request.url()) {
            return Err(HttpClientError::Other("address not allowed".to_owned()));
        }
        let mut response = self.client.execute(request).await.map_err(Box::new)?;
        let mut builder = http::Response::builder().status(response.status());
        for (name, value) in response.headers() {
            builder = builder.header(name, value);
        }
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(Box::new)? {
            if body.len() + chunk.len() > MAX_RESPONSE_BYTES {
                return Err(HttpClientError::Other("response too large".to_owned()));
            }
            body.extend_from_slice(&chunk);
        }
        builder.body(body).map_err(HttpClientError::Http)
    }
}

impl<'c> AsyncHttpClient<'c> for Http {
    type Error = HttpClientError<reqwest::Error>;
    type Future =
        Pin<Box<dyn Future<Output = std::result::Result<HttpResponse, Self::Error>> + Send + 'c>>;

    fn call(&'c self, request: HttpRequest) -> Self::Future {
        Box::pin(self.send(request))
    }
}

/// Resolves names to public addresses only. Checking here, on the addresses
/// that are really used, leaves no time to change them after the check.
pub(crate) struct PublicOnly;

impl Resolve for PublicOnly {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let found: Vec<SocketAddr> = tokio::net::lookup_host((name.as_str(), 0))
                .await?
                .filter(|address| is_public(address.ip()))
                .collect();
            if found.is_empty() {
                return Err("no public address".into());
            }
            Ok(Box::new(found.into_iter()) as Addrs)
        })
    }
}

fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let [a, b, c, _] = ip.octets();
            !(ip.is_private()
                || ip.is_loopback()
                || ip.is_link_local()
                || ip.is_documentation()
                || ip.is_multicast()
                || a == 0
                || a >= 240
                || (a == 100 && (64..128).contains(&b))
                || (a == 192 && b == 0 && c == 0)
                || (a == 198 && (b == 18 || b == 19)))
        }
        // Only 2000::/3 is public, minus documentation and the ranges that
        // wrap IPv4 addresses (Teredo, 6to4).
        IpAddr::V6(ip) => {
            let [a, b, ..] = ip.segments();
            (a & 0xe000) == 0x2000
                && !(a == 0x2001 && (b == 0x0db8 || b < 0x0200))
                && a != 0x2002
                && a != 0x3fff
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn internal_addresses_are_never_contacted() {
        for ip in [
            "127.0.0.1",
            "10.0.0.1",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "100.64.0.1",
            "0.0.0.0",
            "::1",
            "::ffff:10.0.0.1",
            "64:ff9b::a00:1",
            "2002:a00:1::",
            "fd00::1",
            "fe80::1",
        ] {
            assert!(!is_public(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["8.8.8.8", "2606:4700::1111", "2001:4860:4860::8888"] {
            assert!(is_public(ip.parse().unwrap()), "{ip}");
        }

        let http = Http::new(false).unwrap();
        for url in [
            "https://127.0.0.1/",
            "https://0x7f.1/",
            "https://[::1]/",
            "http://example.com/",
            "http://localhost/",
            "file:///etc/passwd",
        ] {
            assert!(!http.allows(&Url::parse(url).unwrap()), "{url}");
        }
        // A name leading to this machine is only refused once resolved.
        let request = http::Request::get("https://localhost:1/").body(vec![]);
        let error = http.send(request.unwrap()).await.unwrap_err();
        assert!(
            format!("{error:?}").contains("no public address"),
            "{error:?}"
        );
    }
}
