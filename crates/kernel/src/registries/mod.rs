//! The registries where the modules of the companies may take services written in Rust.
//!
//! - Whoever administers the CRM allows them, for all the companies. A company only sees their
//!   names and addresses, and takes nothing from anywhere else.
//! - The key to a registry is encrypted in the system database. It is in no answer, no trace
//!   and no log.
//! - A file that a company takes is kept here, once, by what it is bit for bit: what the
//!   registry becomes changes nothing to it.

mod address;
mod client;
mod routes;

use futures_util::StreamExt as _;
use futures_util::stream;
use serde::Serialize;
use sha2::{Digest, Sha256};
use ts_rs::TS;
use uuid::Uuid;

use self::address::{Address, is_version, sort};
use self::client::Client;
use crate::culture::Labels;
use crate::outside::Http;
use crate::services::{Caller, Secret};
use crate::{Context, Db, Error, Permission, Reason, Result, TenantTx};

pub use self::address::is_newer;
pub(crate) use self::routes::routes;

/// Companies that are asked at the same time what they use.
const AT_ONCE: usize = 8;

/// A registry, as the companies see it.
#[derive(Clone, Debug, Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct Registry {
    pub name: String,
    pub address: String,
}

/// A service that a module has from a registry.
#[derive(Clone, Debug)]
pub struct PackageUse {
    /// The address of the registry: what a module keeps means the same in another CRM.
    pub registry: String,
    pub module: Labels,
    pub service: Labels,
}

/// The file of a version of a package, as it came.
pub struct Package {
    /// Its name in the registry, without the address of the latter.
    pub name: String,
    pub version: String,
    /// The SHA-256 of the file, in hexadecimal.
    pub digest: String,
    pub file: Vec<u8>,
}

struct Access {
    username: String,
    key: Secret,
}

#[derive(sqlx::FromRow)]
struct Kept {
    id: Uuid,
    address: String,
    username: Option<String>,
    access_key: Option<Vec<u8>>,
}

pub async fn all(db: &Db) -> Result<Vec<Registry>> {
    let query = "SELECT name, address FROM system.registries ORDER BY lower(name)";
    Ok(sqlx::query_as(query).fetch_all(db.system()).await?)
}

/// The same, for whoever works in a company.
pub async fn all_for(tx: &TenantTx) -> Result<Vec<Registry>> {
    let query = "SELECT name, address FROM system.registries ORDER BY lower(name)";
    Ok(sqlx::query_as(query).fetch_all(&tx.system).await?)
}

/// Its address, and what opens it.
async fn known(db: &Db, id: Uuid) -> Result<Option<(Address, Option<Access>)>> {
    let query = "SELECT id, address, username, access_key FROM system.registries WHERE id = $1";
    let row = sqlx::query_as(query).bind(id);
    opened(db, row.fetch_optional(db.system()).await?)
}

/// The one that is allowed at this address, in the field `registry`.
async fn allowed(db: &Db, address: &str) -> Result<(Address, Option<Access>)> {
    let query =
        "SELECT id, address, username, access_key FROM system.registries WHERE address = $1";
    let row = sqlx::query_as(query).bind(address);
    let found = opened(db, row.fetch_optional(db.system()).await?)?;
    found.ok_or_else(|| Error::invalid(Reason::RegistryGone).on("registry"))
}

fn opened(db: &Db, row: Option<Kept>) -> Result<Option<(Address, Option<Access>)>> {
    let Some(Kept {
        id,
        address,
        username,
        access_key,
    }) = row
    else {
        return Ok(None);
    };
    let access = match username.zip(access_key) {
        Some((username, key)) => Some(Access {
            username,
            key: Secret::stored(db.secret_key()?.decrypt(id, &key)?),
        }),
        None => None,
    };
    Ok(Some((Address::stored(address), access)))
}

/// Checks that a registry answers and recognises its key.
async fn check(http: &Http, address: &Address, access: Option<&Access>) -> Result<()> {
    let client = Client {
        http,
        address,
        access,
    };
    client.check().await.map_err(|reason| {
        let field = match reason {
            Reason::RegistryKeyRefused => "key",
            _ => "address",
        };
        Error::invalid(reason).on(field)
    })
}

impl Caller {
    fn registry_http(&self) -> Result<&Http> {
        self.registries()
            .ok_or_else(|| Error::conflict(Reason::RegistrySilent))
    }

    /// The versions of a package of a registry, the newest first. Whoever asks has checked the
    /// right to build, and has no transaction open.
    pub async fn package_versions(
        &self,
        db: &Db,
        ctx: &Context,
        registry: &str,
        package: &str,
    ) -> Result<Vec<String>> {
        let _place = self.take_place(ctx)?;
        let (address, access) = allowed(db, registry).await?;
        let (_, name) = address.package(package).map_err(on_package)?;
        let client = Client {
            http: self.registry_http()?,
            address: &address,
            access: access.as_ref(),
        };
        let mut versions = client.versions(&name).await.map_err(on_package)?;
        sort(&mut versions);
        Ok(versions)
    }

    /// The file of a version, as the registry has it now. Nothing is kept: see [`keep`]. The
    /// same conditions as [`Self::package_versions`].
    pub async fn package(
        &self,
        db: &Db,
        ctx: &Context,
        registry: &str,
        package: &str,
        version: &str,
    ) -> Result<Package> {
        let _place = self.take_place(ctx)?;
        let (address, access) = allowed(db, registry).await?;
        let (short, name) = address.package(package).map_err(on_package)?;
        let version = version.trim();
        if !is_version(version) {
            return Err(Error::invalid(Reason::VersionFormat).on("version"));
        }
        let client = Client {
            http: self.registry_http()?,
            address: &address,
            access: access.as_ref(),
        };
        let (digest, file) = client.file(&name, version).await.map_err(on_package)?;
        Ok(Package {
            name: short,
            version: version.to_owned(),
            digest,
            file,
        })
    }
}

fn on_package(reason: Reason) -> Error {
    Error::invalid(reason).on("package")
}

/// Keeps a file for good, unless it is already there. Returns its SHA-256.
pub async fn keep(db: &Db, file: &[u8]) -> Result<String> {
    let digest = hex::encode(Sha256::digest(file));
    sqlx::query(
        "INSERT INTO system.service_files (digest, content) VALUES ($1, $2)
         ON CONFLICT (digest) DO NOTHING",
    )
    .bind(&digest)
    .bind(file)
    .execute(db.system())
    .await?;
    Ok(digest)
}

/// A file that was kept.
pub async fn kept(db: &Db, digest: &str) -> Result<Option<Vec<u8>>> {
    let query = "SELECT content FROM system.service_files WHERE digest = $1";
    let found = sqlx::query_scalar(query).bind(digest);
    Ok(found.fetch_optional(db.system()).await?)
}

/// The same, for whoever works in a company.
pub async fn kept_for(tx: &TenantTx, digest: &str) -> Result<Option<Vec<u8>>> {
    let query = "SELECT content FROM system.service_files WHERE digest = $1";
    let found = sqlx::query_scalar(query).bind(digest);
    Ok(found.fetch_optional(&tx.system).await?)
}

/// Those of these files that are not here: their settings came from another CRM.
pub async fn missing(tx: &TenantTx, digests: &[String]) -> Result<Vec<String>> {
    let query = "SELECT one FROM unnest($1::text[]) one
         WHERE NOT EXISTS (SELECT FROM system.service_files WHERE digest = one)";
    let found = sqlx::query_scalar(query).bind(digests);
    Ok(found.fetch_all(&tx.system).await?)
}

/// A service that a company has from a registry, for whoever administers the CRM.
#[derive(Clone, Debug, Serialize, TS)]
#[ts(export)]
struct RegistryUse {
    /// The company, with the name of the copy if it is one.
    tenant: String,
    module: Labels,
    service: Labels,
    #[serde(skip)]
    registry: String,
}

/// What all the companies use, and how many could not tell.
async fn uses(db: &Db) -> Result<(Vec<RegistryUse>, usize)> {
    let tenants: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT t.id, concat_ws(' · ', p.name, t.name)
         FROM system.tenants t LEFT JOIN system.tenants p ON p.id = t.production_id
         WHERE t.state = 'open' ORDER BY 2, 1",
    )
    .fetch_all(db.system())
    .await?;
    let asked = tenants.into_iter().map(async |(id, tenant)| {
        let found = uses_of(db, id).await.inspect_err(|error| {
            tracing::warn!(?error, tenant_id = %id, "what a company uses is unknown");
        });
        found.ok().map(|found| (tenant, found))
    });
    let (mut all, mut silent) = (Vec::new(), 0);
    let mut asked = stream::iter(asked).buffered(AT_ONCE);
    while let Some(found) = asked.next().await {
        let Some((tenant, found)) = found else {
            silent += 1;
            continue;
        };
        all.extend(found.into_iter().map(|one| RegistryUse {
            tenant: tenant.clone(),
            module: one.module,
            service: one.service,
            registry: one.registry,
        }));
    }
    Ok((all, silent))
}

async fn uses_of(db: &Db, tenant: Uuid) -> Result<Vec<PackageUse>> {
    let ctx = Context::unrestricted(tenant, "system:registries");
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let mut all = Vec::new();
    for module in db.settings().modules() {
        all.extend(module.packages(&mut tx).await?);
    }
    Ok(all)
}
