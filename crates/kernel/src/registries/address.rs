//! Where a registry is, and what is the name of a package in it.

use openidconnect::url::{Host, Url};

use crate::{Error, Reason, Result, text};

const MAX_ADDRESS: usize = 255;
const MAX_VERSION: usize = 128;

/// `ghcr.io/example`: a registry, or only an account or a folder of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Address(String);

/// A part of the name of a package: lowercase letters and digits, with `.`, `_` or `-` inside.
fn is_part(part: &str) -> bool {
    let letter = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit();
    let bytes = part.as_bytes();
    bytes.first().is_some_and(|byte| letter(*byte))
        && bytes.last().is_some_and(|byte| letter(*byte))
        && bytes
            .iter()
            .all(|byte| letter(*byte) || b"._-".contains(byte))
        && !part.contains("..")
}

impl Address {
    /// As it was kept.
    pub fn stored(address: String) -> Self {
        Self(address)
    }

    /// As someone types it, in the field `address`. With or without `https://`.
    pub fn read(typed: String) -> Result<Self> {
        let refused = |reason| Error::invalid(reason).on("address");
        let typed = text::required("address", typed)?.to_lowercase();
        let bare = match typed.split_once("://") {
            Some(("https", bare)) => bare,
            Some(_) => return Err(refused(Reason::RegistryNotHttps)),
            None => &typed,
        };
        let bare = bare.trim_end_matches('/');
        let (host, path) = bare.split_once('/').unwrap_or((bare, ""));
        // As an address of the web would be read: a port too high is refused there.
        let url = Url::parse(&format!("https://{host}")).ok();
        let right = url.as_ref().is_some_and(|url| {
            let plain = url.username().is_empty() && url.password().is_none();
            // `ghcr` alone would be the name of an account.
            let named = match url.host() {
                Some(Host::Domain(name)) => name == "localhost" || name.contains('.'),
                Some(_) => true,
                None => false,
            };
            plain && named && url.path() == "/" && url.query().is_none() && url.fragment().is_none()
        });
        let parts = path.is_empty() || path.split('/').all(is_part);
        if !right || !parts || bare.len() > MAX_ADDRESS {
            return Err(refused(Reason::RegistryAddressFormat));
        }
        Ok(Self(bare.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// With its port, if it has one.
    pub fn host(&self) -> &str {
        self.0.split_once('/').map_or(&self.0, |(host, _)| host)
    }

    fn path(&self) -> Option<&str> {
        self.0.split_once('/').map(|(_, path)| path)
    }

    /// What people call a package of this registry, and its whole name there. They can type it
    /// with or without the address of the registry; nothing out of it is allowed.
    pub fn package(&self, typed: &str) -> std::result::Result<(String, String), Reason> {
        let typed = typed
            .trim()
            .trim_start_matches("https://")
            .trim_matches('/');
        let first = typed.split('/').next().unwrap_or_default();
        let is_host = first.contains(['.', ':']) && !first.starts_with('.');
        let whole = typed.contains('/') && (is_host || first == "localhost");
        let inside = typed
            .strip_prefix(self.as_str())
            .and_then(|rest| rest.strip_prefix('/'));
        let short = match inside {
            Some(short) => short,
            None if whole => {
                let address = self.0.clone();
                return Err(Reason::PackageOutside { address });
            }
            None => typed,
        };
        if short.is_empty() || short.len() > MAX_ADDRESS || !short.split('/').all(is_part) {
            return Err(Reason::PackageFormat);
        }
        let name = match self.path() {
            Some(path) => format!("{path}/{short}"),
            None => short.to_owned(),
        };
        Ok((short.to_owned(), name))
    }
}

pub(super) fn is_version(version: &str) -> bool {
    let mut bytes = version.bytes();
    let first = (bytes.next()).is_some_and(|byte| byte.is_ascii_alphanumeric() || byte == b'_');
    let sign = |byte: u8| byte.is_ascii_alphanumeric() || b"._-".contains(&byte);
    first && bytes.all(sign) && version.len() <= MAX_VERSION
}

/// `1.4.0`, with its numbers and whether it is a final one: `1.5.0-beta` comes before `1.5.0`.
type Numbers = ([u64; 3], bool);

fn numbers(version: &str) -> Option<Numbers> {
    let version = version.strip_prefix('v').unwrap_or(version);
    let (numbers, rest) = version.split_once('-').unwrap_or((version, ""));
    let mut parts = numbers.split('.').map(str::parse);
    let found = [
        parts.next()?.ok()?,
        parts.next()?.ok()?,
        parts.next()?.ok()?,
    ];
    parts.next().is_none().then_some((found, rest.is_empty()))
}

/// The newest first, then what is not a number, such as `latest`.
pub(super) fn sort(versions: &mut Vec<String>) {
    versions.retain(|version| is_version(version));
    versions.sort_by(|a, b| (numbers(b), b).cmp(&(numbers(a), a)));
    versions.dedup();
}

/// Whether a final version came after this one.
pub fn is_newer(version: &str, than: &str) -> bool {
    match (numbers(version), numbers(than)) {
        (Some(found), Some(known)) => found.1 && found > known,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_a_registry_or_a_folder_of_it() {
        for (typed, kept) in [
            (" GHCR.io/Exemple/ ", "ghcr.io/exemple"),
            (
                "https://registry.example.com:5000",
                "registry.example.com:5000",
            ),
            ("docker.io/a/b-c", "docker.io/a/b-c"),
        ] {
            assert_eq!(Address::read(typed.into()).unwrap().as_str(), kept);
        }
        for refused in [
            "",
            "http://registry.example.com",
            "ghcr",
            "ghcr.io/../other",
            "ghcr.io//a",
            "ghcr.io/a?b",
            "user:key@ghcr.io/a",
            "ghcr.io:99999/a",
            "ghcr.io/a b",
        ] {
            assert!(Address::read(refused.into()).is_err(), "{refused}");
        }
    }

    #[test]
    fn nothing_out_of_the_allowed_folder_is_taken() {
        let folder = Address::stored("ghcr.io/example".into());
        let price = ("price".to_owned(), "example/price".to_owned());
        assert_eq!(folder.package("price").unwrap(), price);
        assert_eq!(folder.package(" ghcr.io/example/price ").unwrap(), price);
        for outside in [
            "ghcr.io/other/price",
            "ghcr.io/example2/price",
            "evil.example/price",
        ] {
            assert!(
                matches!(folder.package(outside), Err(Reason::PackageOutside { .. })),
                "{outside}"
            );
        }
        for bad in [
            "",
            "../other/price",
            "a/../../b",
            "price:1.0",
            "Price",
            "a%2fb",
            "a?b",
        ] {
            assert!(
                matches!(folder.package(bad), Err(Reason::PackageFormat)),
                "{bad}"
            );
        }
        let all = Address::stored("registry.example.com".into());
        assert_eq!(all.package("team/price").unwrap().1, "team/price");
    }

    #[test]
    fn the_newest_version_comes_first() {
        let mut versions: Vec<String> = ["1.4.0", "latest", "1.10.0", "1.9.0", "2.0.0-beta", "a b"]
            .map(str::to_owned)
            .into();
        sort(&mut versions);
        assert_eq!(
            versions,
            ["2.0.0-beta", "1.10.0", "1.9.0", "1.4.0", "latest"]
        );
        assert!(is_newer("1.10.0", "1.9.0"));
        for not in ["2.0.0-beta", "1.9.0", "1.8.9", "latest"] {
            assert!(!is_newer(not, "1.9.0"), "{not}");
        }
    }
}
