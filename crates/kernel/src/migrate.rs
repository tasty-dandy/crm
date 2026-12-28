use sqlx::{AssertSqlSafe, PgPool, Postgres, Transaction};

use crate::RegistryError;

/// One step of a module's schema. Never edit a migration once it has been
/// released: add a new one.
pub struct Migration {
    pub version: i32,
    pub sql: &'static str,
}

const KERNEL: &[Migration] = &[
    Migration {
        version: 1,
        sql: include_str!("../migrations/0001_kernel.sql"),
    },
    Migration {
        version: 2,
        sql: include_str!("../migrations/0002_tracking.sql"),
    },
    Migration {
        version: 3,
        sql: include_str!("../migrations/0003_users.sql"),
    },
    Migration {
        version: 4,
        sql: include_str!("../migrations/0004_tenant_oidc_providers.sql"),
    },
    Migration {
        version: 5,
        sql: include_str!("../migrations/0005_tenant_slugs.sql"),
    },
    Migration {
        version: 6,
        sql: include_str!("../migrations/0006_own_roles.sql"),
    },
    Migration {
        version: 7,
        sql: include_str!("../migrations/0007_tenant_creators.sql"),
    },
    Migration {
        version: 8,
        sql: include_str!("../migrations/0008_site.sql"),
    },
    Migration {
        version: 9,
        sql: include_str!("../migrations/0009_cultures.sql"),
    },
    Migration {
        version: 10,
        sql: include_str!("../migrations/0010_countries.sql"),
    },
    Migration {
        version: 11,
        sql: include_str!("../migrations/0011_holidays.sql"),
    },
    Migration {
        version: 12,
        sql: include_str!("../migrations/0012_events.sql"),
    },
];

/// Applies pending migrations, all or nothing. `modules` must be sorted so
/// that each one comes after its dependencies.
pub(crate) async fn run(
    pool: &PgPool,
    modules: impl Iterator<Item = (&'static str, &'static [Migration])>,
) -> Result<(), RegistryError> {
    let mut tx = pool.begin().await?;
    // Several instances may start at once: only one migrates at a time.
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('crm.migrations', 0))")
        .execute(&mut *tx)
        .await?;
    sqlx::raw_sql(
        "CREATE SCHEMA IF NOT EXISTS kernel;
         CREATE TABLE IF NOT EXISTS kernel.migrations (
             module     text NOT NULL,
             version    int NOT NULL,
             sql        text NOT NULL,
             applied_at timestamptz NOT NULL DEFAULT now(),
             PRIMARY KEY (module, version)
         )",
    )
    .execute(&mut *tx)
    .await?;

    apply(&mut tx, "kernel", KERNEL).await?;
    for (name, migrations) in modules {
        // The registry only accepts names made of [a-z_].
        sqlx::raw_sql(AssertSqlSafe(format!("CREATE SCHEMA IF NOT EXISTS {name}")))
            .execute(&mut *tx)
            .await?;
        apply(&mut tx, name, migrations).await?;
        check_tables(&mut tx, name).await?;
    }
    tx.commit().await?;
    Ok(())
}

async fn apply(
    tx: &mut Transaction<'static, Postgres>,
    module: &'static str,
    migrations: &'static [Migration],
) -> Result<(), RegistryError> {
    for Migration { version, sql } in migrations {
        let applied: Option<String> = sqlx::query_scalar(
            "SELECT sql FROM kernel.migrations WHERE module = $1 AND version = $2",
        )
        .bind(module)
        .bind(version)
        .fetch_optional(&mut **tx)
        .await?;
        match applied {
            Some(applied) if applied == *sql => continue,
            Some(_) => {
                return Err(RegistryError::MigrationChanged {
                    module,
                    version: *version,
                });
            }
            None => {}
        }
        sqlx::raw_sql(*sql).execute(&mut **tx).await?;
        sqlx::query("INSERT INTO kernel.migrations (module, version, sql) VALUES ($1, $2, $3)")
            .bind(module)
            .bind(version)
            .bind(*sql)
            .execute(&mut **tx)
            .await?;
        tracing::info!(module, version, "migration applied");
    }
    Ok(())
}

/// Refuses a module that forgot `kernel.protect_table` or `kernel.track_table`
/// on one of its tables.
async fn check_tables(
    tx: &mut Transaction<'static, Postgres>,
    module: &'static str,
) -> Result<(), RegistryError> {
    let tables: Vec<(String, bool, bool)> = sqlx::query_as(
        "SELECT c.relname::text,
                c.relrowsecurity AND c.relforcerowsecurity,
                -- History tables are append-only instead of being tracked.
                EXISTS (SELECT FROM pg_trigger t JOIN pg_proc p ON p.oid = t.tgfoid
                        WHERE t.tgrelid = c.oid AND t.tgenabled <> 'D'
                          AND t.tgname IN ('track_change', 'append_only')
                          AND p.pronamespace = 'kernel'::regnamespace)
         FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace
         WHERE n.nspname = $1 AND c.relkind IN ('r', 'p')",
    )
    .bind(module)
    .fetch_all(&mut **tx)
    .await?;
    for (table, protected, tracked) in tables {
        if !protected {
            return Err(RegistryError::UnprotectedTable { module, table });
        }
        if !tracked {
            return Err(RegistryError::UntrackedTable { module, table });
        }
    }
    Ok(())
}
