use std::sync::Arc;

use axum::routing::get;
use axum::{Router, middleware};
use sqlx::PgPool;

use crate::auth::{self, Oidc};
use crate::{Db, Migration, Permission, countries, http::Json, migrate};

/// A functional block of the system. A module owns the database schema that
/// bears its name and is served under `/api/<name>`.
///
/// To use another module, declare it in `dependencies` and call the public
/// functions of its crate. Never query its tables directly.
pub trait Module: Send + Sync {
    /// Unique name, made of lowercase letters and underscores.
    fn name(&self) -> &'static str;

    /// Names of the modules this one relies on.
    fn dependencies(&self) -> &'static [&'static str] {
        &[]
    }

    fn migrations(&self) -> &'static [Migration];

    /// Permissions that roles can grant, named `<module>.<action>`.
    fn permissions(&self) -> &'static [Permission] {
        &[]
    }

    fn routes(&self) -> Router<Db>;
}

/// Paths used by the kernel under `/api`, and database schemas not available
/// to modules.
const RESERVED: [&str; 9] = [
    "auth",
    "kernel",
    "modules",
    "permissions",
    "public",
    "reference",
    "roles",
    "tenant",
    "users",
];

#[derive(Debug, thiserror::Error)]
pub enum RegistryError {
    #[error("invalid module name: {0:?}")]
    InvalidName(&'static str),
    #[error("permission {0:?} is not named after its module")]
    InvalidPermission(&'static str),
    #[error("module {0} is registered twice")]
    Duplicate(&'static str),
    #[error("module {module} needs module {dependency}, which is not registered")]
    MissingDependency {
        module: &'static str,
        dependency: &'static str,
    },
    #[error("circular dependency between modules: {0:?}")]
    Cycle(Vec<&'static str>),
    #[error("migration {version} of module {module} was modified after being applied")]
    MigrationChanged { module: &'static str, version: i32 },
    #[error("table {module}.{table} is not isolated by tenant: call kernel.protect_table")]
    UnprotectedTable { module: &'static str, table: String },
    #[error("changes to table {module}.{table} are not tracked: call kernel.track_table")]
    UntrackedTable { module: &'static str, table: String },
    #[error(
        "the database role bypasses tenant isolation: use a role without SUPERUSER nor BYPASSRLS"
    )]
    PrivilegedRole,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

/// The set of installed modules, sorted so that each one comes after its
/// dependencies.
pub struct Registry {
    modules: Vec<Box<dyn Module>>,
}

impl std::fmt::Debug for Registry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.names()).finish()
    }
}

impl Registry {
    pub fn new(mut pending: Vec<Box<dyn Module>>) -> Result<Self, RegistryError> {
        let names: Vec<_> = pending.iter().map(|m| m.name()).collect();
        for (i, module) in pending.iter().enumerate() {
            let name = module.name();
            let well_formed =
                !name.is_empty() && name.bytes().all(|b| b.is_ascii_lowercase() || b == b'_');
            if !well_formed || RESERVED.contains(&name) || name.starts_with("pg_") {
                return Err(RegistryError::InvalidName(name));
            }
            for permission in module.permissions() {
                let prefix = permission.name().split_once('.').map(|(prefix, _)| prefix);
                if prefix != Some(name) {
                    return Err(RegistryError::InvalidPermission(permission.name()));
                }
            }
            if names[..i].contains(&name) {
                return Err(RegistryError::Duplicate(name));
            }
            for &dependency in module.dependencies() {
                if !names.contains(&dependency) {
                    return Err(RegistryError::MissingDependency {
                        module: name,
                        dependency,
                    });
                }
            }
        }

        let mut modules: Vec<Box<dyn Module>> = Vec::with_capacity(pending.len());
        while !pending.is_empty() {
            let ready = pending.iter().position(|candidate| {
                candidate
                    .dependencies()
                    .iter()
                    .all(|dependency| modules.iter().any(|m| m.name() == *dependency))
            });
            match ready {
                Some(index) => modules.push(pending.remove(index)),
                None => {
                    return Err(RegistryError::Cycle(
                        pending.iter().map(|m| m.name()).collect(),
                    ));
                }
            }
        }
        Ok(Self { modules })
    }

    pub fn names(&self) -> Vec<&'static str> {
        self.modules.iter().map(|m| m.name()).collect()
    }

    /// Permissions that roles can grant.
    pub fn permissions(&self) -> Vec<Permission> {
        let permissions = self.modules.iter().flat_map(|m| m.permissions());
        permissions.copied().collect()
    }

    /// Checks that the database enforces tenant isolation, then brings its
    /// schema up to date.
    pub async fn prepare_database(&self, pool: &PgPool) -> Result<(), RegistryError> {
        let privileged: bool = sqlx::query_scalar(
            "SELECT rolsuper OR rolbypassrls FROM pg_roles WHERE rolname = current_user",
        )
        .fetch_one(pool)
        .await?;
        if privileged {
            return Err(RegistryError::PrivilegedRole);
        }
        migrate::run(
            pool,
            self.modules.iter().map(|m| (m.name(), m.migrations())),
        )
        .await
    }

    /// The whole HTTP API. Everything under `/api` requires authentication,
    /// except signing in and installing under `/api/auth`.
    pub fn router(&self, pool: PgPool, oidc: Oidc) -> Router {
        let db = Db::new(pool);
        let names = self.names();
        let oidc = Arc::new(oidc);
        let mut api = Router::new()
            .route("/modules", get(async move || Json(names)))
            .merge(auth::member_routes(self.permissions()))
            .merge(auth::provider_routes(oidc.clone()));
        for module in &self.modules {
            api = api.nest(&format!("/{}", module.name()), module.routes());
        }
        let api = api.layer(middleware::from_fn_with_state(
            db.clone(),
            auth::authenticate,
        ));
        Router::new()
            .route("/health", get(health))
            .nest("/api", api)
            .with_state(db.clone())
            .nest("/api/reference", countries::routes(db.clone()))
            .nest(
                "/api/auth",
                auth::sign_in_routes(db.clone(), oidc).merge(auth::setup_routes(db)),
            )
    }
}

async fn health(axum::extract::State(db): axum::extract::State<Db>) -> crate::Result<&'static str> {
    sqlx::query("SELECT 1").execute(db.pool()).await?;
    Ok("ok")
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake(&'static str, &'static [&'static str]);

    impl Module for Fake {
        fn name(&self) -> &'static str {
            self.0
        }
        fn dependencies(&self) -> &'static [&'static str] {
            self.1
        }
        fn migrations(&self) -> &'static [Migration] {
            &[]
        }
        fn routes(&self) -> Router<Db> {
            Router::new()
        }
    }

    fn registry(modules: Vec<Fake>) -> Result<Registry, RegistryError> {
        Registry::new(
            modules
                .into_iter()
                .map(|m| Box::new(m) as Box<dyn Module>)
                .collect(),
        )
    }

    #[test]
    fn sorts_modules_after_their_dependencies() {
        let registry = registry(vec![
            Fake("invoices", &["orders", "accounts"]),
            Fake("orders", &["accounts"]),
            Fake("accounts", &[]),
        ])
        .unwrap();
        assert_eq!(registry.names(), ["accounts", "orders", "invoices"]);
    }

    #[test]
    fn rejects_inconsistent_sets() {
        assert!(matches!(
            registry(vec![Fake("orders", &["accounts"])]),
            Err(RegistryError::MissingDependency { .. })
        ));
        assert!(matches!(
            registry(vec![Fake("a", &["b"]), Fake("b", &["a"])]),
            Err(RegistryError::Cycle(_))
        ));
        assert!(matches!(
            registry(vec![Fake("a", &[]), Fake("a", &[])]),
            Err(RegistryError::Duplicate("a"))
        ));
        for name in ["", "kernel", "users", "pg_x", "a; DROP"] {
            assert!(matches!(
                registry(vec![Fake(name, &[])]),
                Err(RegistryError::InvalidName(_))
            ));
        }
    }
}
