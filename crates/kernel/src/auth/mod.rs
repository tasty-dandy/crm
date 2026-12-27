//! Who is calling, for which tenant, and what they may do.
//!
//! A person has one account for all their tenants. They sign in with a
//! password, or with an OpenID Connect provider declared by a tenant, which
//! then only opens that tenant. Each request names the tenant it is about.
//! Other software uses API tokens, which belong to a single tenant.

mod access;
mod external;
mod handoff;
mod members;
mod new_tenant;
mod oidc;
mod operator;
mod password;
mod providers;
mod setup;
mod sign_in;
mod site;
mod tenant;

pub(crate) use access::authenticate;
pub use access::{Context, Permission};
pub use members::is_active_member;
pub(crate) use members::routes as member_routes;
pub use oidc::{Oidc, OidcConfig, OidcConfigError};
pub use operator::{
    NewTenant, NewToken, create_tenant, create_token, invite_administrator, reset_password,
    revoke_token, set_slug, set_tenant_creator,
};
pub(crate) use providers::routes as provider_routes;
pub(crate) use setup::routes as setup_routes;
pub(crate) use sign_in::routes as sign_in_routes;
pub use site::set_host;

use sha2::{Digest, Sha256};

use crate::{Error, Result};

/// 256 random bits, prefixed to tell what they open.
fn new_secret(prefix: &str) -> String {
    format!("{prefix}_{}", hex::encode(rand::random::<[u8; 32]>()))
}

/// How secrets made by [`new_secret`] are stored. A plain hash is enough for
/// them, unlike passwords.
fn hash_secret(secret: &str) -> String {
    hex::encode(Sha256::digest(secret.as_bytes()))
}

fn normalized_email(email: &str) -> Result<String> {
    let email = email.trim().to_lowercase();
    let well_formed = email.len() <= 254
        && !email.chars().any(|c| c.is_whitespace() || c.is_control())
        && matches!(email.split_once('@'), Some((name, domain))
            if !name.is_empty() && !domain.is_empty() && !domain.contains('@'));
    if well_formed {
        Ok(email)
    } else {
        Err(Error::invalid("email : adresse invalide"))
    }
}
