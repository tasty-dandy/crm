use std::sync::Arc;

use sqlx::{AssertSqlSafe, Connection, PgConnection, PgPool};
use uuid::Uuid;

use crate::{Module, RegistryError, standard};

/// One step of a module's schema. Never edit a migration once it has been
/// released: add a new one.
pub struct Migration {
    pub version: i32,
    pub sql: &'static str,
}

const SYSTEM: &[Migration] = &[
    Migration {
        version: 1,
        sql: include_str!("../migrations/system/0001_system.sql"),
    },
    Migration {
        version: 2,
        sql: include_str!("../migrations/system/0002_countries.sql"),
    },
    Migration {
        version: 3,
        sql: include_str!("../migrations/system/0003_holidays.sql"),
    },
    Migration {
        version: 4,
        sql: include_str!("../migrations/system/0004_creations.sql"),
    },
    Migration {
        version: 5,
        sql: include_str!("../migrations/system/0005_waiting_host.sql"),
    },
    Migration {
        version: 6,
        sql: include_str!("../migrations/system/0006_customers.sql"),
    },
    Migration {
        version: 7,
        sql: include_str!("../migrations/system/0007_servers.sql"),
    },
    Migration {
        version: 8,
        sql: include_str!("../migrations/system/0008_resources.sql"),
    },
    Migration {
        version: 9,
        sql: include_str!("../migrations/system/0009_customer_tenants.sql"),
    },
    Migration {
        version: 10,
        sql: include_str!("../migrations/system/0010_space.sql"),
    },
    Migration {
        version: 11,
        sql: include_str!("../migrations/system/0011_customer_invitations.sql"),
    },
    Migration {
        version: 12,
        sql: include_str!("../migrations/system/0012_provider_tests.sql"),
    },
    Migration {
        version: 13,
        sql: include_str!("../migrations/system/0013_journal.sql"),
    },
    Migration {
        version: 14,
        sql: include_str!("../migrations/system/0014_git_repositories.sql"),
    },
    Migration {
        version: 15,
        sql: include_str!("../migrations/system/0015_settings_versions.sql"),
    },
    Migration {
        version: 16,
        sql: include_str!("../migrations/system/0016_copies.sql"),
    },
    Migration {
        version: 17,
        sql: include_str!("../migrations/system/0017_copy_sources.sql"),
    },
    Migration {
        version: 18,
        sql: include_str!("../migrations/system/0018_settings_batches.sql"),
    },
    Migration {
        version: 19,
        sql: include_str!("../migrations/system/0019_settings_updates.sql"),
    },
    Migration {
        version: 20,
        sql: include_str!("../migrations/system/0020_deleted_copies.sql"),
    },
    Migration {
        version: 21,
        sql: include_str!("../migrations/system/0021_copies_catch_up.sql"),
    },
    Migration {
        version: 22,
        sql: include_str!("../migrations/system/0022_restored_backups.sql"),
    },
    Migration {
        version: 23,
        sql: include_str!("../migrations/system/0023_failed_upgrades.sql"),
    },
    Migration {
        version: 24,
        sql: include_str!("../migrations/system/0024_tenant_country.sql"),
    },
    Migration {
        version: 25,
        sql: include_str!("../migrations/system/0025_invitation_profile.sql"),
    },
    Migration {
        version: 26,
        sql: include_str!("../migrations/system/0026_calendars_without_source.sql"),
    },
    Migration {
        version: 27,
        sql: include_str!("../migrations/system/0027_accepted_code.sql"),
    },
    Migration {
        version: 28,
        sql: include_str!("../migrations/system/0028_repository_key_expiry.sql"),
    },
    Migration {
        version: 29,
        sql: include_str!("../migrations/system/0029_git_branches.sql"),
    },
    Migration {
        version: 30,
        sql: include_str!("../migrations/system/0030_git_branches_gone.sql"),
    },
    Migration {
        version: 31,
        sql: include_str!("../migrations/system/0031_service_access.sql"),
    },
    Migration {
        version: 32,
        sql: include_str!("../migrations/system/0032_translation.sql"),
    },
    Migration {
        version: 33,
        sql: include_str!("../migrations/system/0033_receivers.sql"),
    },
    Migration {
        version: 34,
        sql: include_str!("../migrations/system/0034_connection_keys.sql"),
    },
    Migration {
        version: 35,
        sql: include_str!("../migrations/system/0035_currencies.sql"),
    },
    Migration {
        version: 36,
        sql: include_str!("../migrations/system/0036_emails.sql"),
    },
    Migration {
        version: 37,
        sql: include_str!("../migrations/system/0037_backups.sql"),
    },
    Migration {
        version: 38,
        sql: include_str!("../migrations/system/0038_entrance.sql"),
    },
    Migration {
        version: 39,
        sql: include_str!("../migrations/system/0039_agents.sql"),
    },
    Migration {
        version: 40,
        sql: include_str!("../migrations/system/0040_anonymised.sql"),
    },
    Migration {
        version: 41,
        sql: include_str!("../migrations/system/0041_retention.sql"),
    },
    Migration {
        version: 42,
        sql: include_str!("../migrations/system/0042_batch_connections.sql"),
    },
    Migration {
        version: 43,
        sql: include_str!("../migrations/system/0043_files.sql"),
    },
    Migration {
        version: 44,
        sql: include_str!("../migrations/system/0044_approved_sites.sql"),
    },
    Migration {
        version: 45,
        sql: include_str!("../migrations/system/0045_snowflake.sql"),
    },
    Migration {
        version: 46,
        sql: include_str!("../migrations/system/0046_first_country.sql"),
    },
    Migration {
        version: 47,
        sql: include_str!("../migrations/system/0047_registries.sql"),
    },
    Migration {
        version: 48,
        sql: include_str!("../migrations/system/0048_report_visits.sql"),
    },
    Migration {
        version: 49,
        sql: include_str!("../migrations/system/0049_legal_texts.sql"),
    },
];

/// Longest wait for a table that someone else is using, so that nobody waits
/// behind for long.
pub(crate) const LOCK_TIMEOUT: &str = "SET LOCAL lock_timeout = '10s'";

const TENANT: &[Migration] = &[
    Migration {
        version: 1,
        sql: include_str!("../migrations/company/0001_kernel.sql"),
    },
    Migration {
        version: 2,
        sql: include_str!("../migrations/company/0002_member_role.sql"),
    },
    Migration {
        version: 3,
        sql: include_str!("../migrations/company/0003_journal.sql"),
    },
    Migration {
        version: 4,
        sql: include_str!("../migrations/company/0004_settings_versions.sql"),
    },
    Migration {
        version: 5,
        sql: include_str!("../migrations/company/0005_settings_lock.sql"),
    },
    Migration {
        version: 6,
        sql: include_str!("../migrations/company/0006_records_lock.sql"),
    },
    Migration {
        version: 7,
        sql: include_str!("../migrations/company/0007_settings_updates.sql"),
    },
    Migration {
        version: 8,
        sql: include_str!("../migrations/company/0008_inner_tables.sql"),
    },
    Migration {
        version: 9,
        sql: include_str!("../migrations/company/0009_profiles.sql"),
    },
    Migration {
        version: 10,
        sql: include_str!("../migrations/company/0010_teams.sql"),
    },
    Migration {
        version: 11,
        sql: include_str!("../migrations/company/0011_scopes.sql"),
    },
    Migration {
        version: 12,
        sql: include_str!("../migrations/company/0012_own_objects.sql"),
    },
    Migration {
        version: 13,
        sql: include_str!("../migrations/company/0013_followers.sql"),
    },
    Migration {
        version: 14,
        sql: include_str!("../migrations/company/0014_business_events.sql"),
    },
    Migration {
        version: 15,
        sql: include_str!("../migrations/company/0015_previous_event.sql"),
    },
    Migration {
        version: 16,
        sql: include_str!("../migrations/company/0016_timezone.sql"),
    },
    Migration {
        version: 17,
        sql: include_str!("../migrations/company/0017_coming.sql"),
    },
    Migration {
        version: 18,
        sql: include_str!("../migrations/company/0018_incoming.sql"),
    },
    Migration {
        version: 19,
        sql: include_str!("../migrations/company/0019_identifiers.sql"),
    },
    Migration {
        version: 20,
        sql: include_str!("../migrations/company/0020_access_profiles.sql"),
    },
    Migration {
        version: 21,
        sql: include_str!("../migrations/company/0021_processing.sql"),
    },
    Migration {
        version: 22,
        sql: include_str!("../migrations/company/0022_connections.sql"),
    },
    Migration {
        version: 23,
        sql: include_str!("../migrations/company/0023_connection_cut_by.sql"),
    },
    Migration {
        version: 24,
        sql: include_str!("../migrations/company/0024_trials.sql"),
    },
    Migration {
        version: 25,
        sql: include_str!("../migrations/company/0025_api_limit.sql"),
    },
    Migration {
        version: 26,
        sql: include_str!("../migrations/company/0026_blockages.sql"),
    },
    Migration {
        version: 27,
        sql: include_str!("../migrations/company/0027_checks.sql"),
    },
    Migration {
        version: 28,
        sql: include_str!("../migrations/company/0028_connection_views.sql"),
    },
    Migration {
        version: 29,
        sql: include_str!("../migrations/company/0029_people.sql"),
    },
    Migration {
        version: 30,
        sql: include_str!("../migrations/company/0030_versions.sql"),
    },
    Migration {
        version: 31,
        sql: include_str!("../migrations/company/0031_tracking_time.sql"),
    },
    Migration {
        version: 32,
        sql: include_str!("../migrations/company/0032_retention.sql"),
    },
    Migration {
        version: 33,
        sql: include_str!("../migrations/company/0033_live_settings.sql"),
    },
    Migration {
        version: 34,
        sql: include_str!("../migrations/company/0034_named_people.sql"),
    },
    Migration {
        version: 35,
        sql: include_str!("../migrations/company/0035_files.sql"),
    },
    Migration {
        version: 36,
        sql: include_str!("../migrations/company/0036_open_records.sql"),
    },
    Migration {
        version: 37,
        sql: include_str!("../migrations/company/0037_merged.sql"),
    },
    Migration {
        version: 38,
        sql: include_str!("../migrations/company/0038_away.sql"),
    },
    Migration {
        version: 39,
        sql: include_str!("../migrations/company/0039_currencies.sql"),
    },
    Migration {
        version: 40,
        sql: include_str!("../migrations/company/0040_first_change.sql"),
    },
    Migration {
        version: 41,
        sql: include_str!("../migrations/company/0041_report_readers.sql"),
    },
    Migration {
        version: 42,
        sql: include_str!("../migrations/company/0042_leaving.sql"),
    },
];

/// Last step of the schema that the kernel has in the database of a tenant.
pub(crate) fn tenant_version() -> i32 {
    TENANT.last().map_or(0, |migration| migration.version)
}

/// Number of steps that the database of a tenant went through once up to date.
pub(crate) fn tenant_steps(modules: &[Arc<dyn Module>]) -> usize {
    let theirs = modules.iter().map(|module| module.migrations().len());
    TENANT.len() + theirs.sum::<usize>()
}

/// Brings the system database up to date, all or nothing.
pub(crate) async fn system(pool: &PgPool) -> Result<(), RegistryError> {
    let mut tx = pool.begin().await?;
    start(&mut tx, "system").await?;
    apply(&mut tx, "system", "system", SYSTEM).await?;
    Ok(tx.commit().await?)
}

/// Brings the database of a tenant up to date, all or nothing. `modules` must
/// be sorted so that each one comes after its dependencies.
pub(crate) async fn tenant(
    database: &mut PgConnection,
    modules: &[Arc<dyn Module>],
) -> Result<(), RegistryError> {
    let mut tx = database.begin().await?;
    start(&mut tx, "kernel").await?;
    // Migrations can put the first rows of a table, which is tracked.
    sqlx::query(
        "SELECT set_config('app.operation_id', $1, true),
                set_config('app.actor', 'migration', true)",
    )
    .bind(Uuid::now_v7().to_string())
    .execute(&mut *tx)
    .await?;
    apply(&mut tx, "kernel", "kernel", TENANT).await?;
    for module in modules {
        let name = module.name();
        // The registry only accepts names made of [a-z_].
        sqlx::raw_sql(AssertSqlSafe(format!("CREATE SCHEMA IF NOT EXISTS {name}")))
            .execute(&mut *tx)
            .await?;
        apply(&mut tx, "kernel", name, module.migrations()).await?;
        check_tables(&mut tx, name, module.derived()).await?;
        let unlocked = [module.unlocked(), module.derived()].concat();
        check_guards(&mut tx, name, &unlocked).await?;
        standard::check_tables(&mut tx, module.as_ref()).await?;
        standard::check_holdings(&mut tx, module.as_ref(), modules).await?;
    }
    Ok(tx.commit().await?)
}

/// `schema` holds the list of the migrations applied.
async fn start(tx: &mut PgConnection, schema: &'static str) -> Result<(), RegistryError> {
    // Several instances may start at once: only one migrates at a time.
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('crm.migrations', 0))")
        .execute(&mut *tx)
        .await?;
    // After the wait for the other instance, that may be a long one.
    sqlx::raw_sql(LOCK_TIMEOUT).execute(&mut *tx).await?;
    sqlx::raw_sql(AssertSqlSafe(format!(
        "CREATE SCHEMA IF NOT EXISTS {schema};
         CREATE TABLE IF NOT EXISTS {schema}.migrations (
             module     text NOT NULL,
             version    int NOT NULL,
             sql        text NOT NULL,
             applied_at timestamptz NOT NULL DEFAULT now(),
             PRIMARY KEY (module, version)
         )"
    )))
    .execute(&mut *tx)
    .await?;
    Ok(())
}

async fn apply(
    tx: &mut PgConnection,
    schema: &'static str,
    module: &'static str,
    migrations: &'static [Migration],
) -> Result<(), RegistryError> {
    for Migration { version, sql } in migrations {
        let applied: Option<String> = sqlx::query_scalar(AssertSqlSafe(format!(
            "SELECT sql FROM {schema}.migrations WHERE module = $1 AND version = $2"
        )))
        .bind(module)
        .bind(version)
        .fetch_optional(&mut *tx)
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
        if schema == "kernel" {
            // The views for reports would keep the tables as they are. They are made again
            // once all is done.
            sqlx::raw_sql("DROP SCHEMA IF EXISTS report CASCADE")
                .execute(&mut *tx)
                .await?;
        }
        sqlx::raw_sql(*sql).execute(&mut *tx).await?;
        sqlx::query(AssertSqlSafe(format!(
            "INSERT INTO {schema}.migrations (module, version, sql) VALUES ($1, $2, $3)"
        )))
        .bind(module)
        .bind(version)
        .bind(*sql)
        .execute(&mut *tx)
        .await?;
        tracing::info!(module, version, "migration applied");
    }
    Ok(())
}

/// Refuses a module that forgot `kernel.track_table` on one of its tables.
async fn check_tables(
    tx: &mut PgConnection,
    module: &'static str,
    derived: &[&str],
) -> Result<(), RegistryError> {
    let tables: Vec<(String, bool)> = sqlx::query_as(
        "SELECT c.relname::text,
                -- History tables are append-only instead of being tracked.
                EXISTS (SELECT FROM pg_trigger t JOIN pg_proc p ON p.oid = t.tgfoid
                        WHERE t.tgrelid = c.oid AND t.tgenabled <> 'D'
                          AND t.tgname IN ('track_change', 'append_only')
                          AND p.pronamespace = 'kernel'::regnamespace)
         FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace
         WHERE n.nspname = $1 AND c.relkind IN ('r', 'p')
           AND n.nspname || '.' || c.relname <> ALL ($2)",
    )
    .bind(module)
    .bind(derived)
    .fetch_all(&mut *tx)
    .await?;
    for (table, tracked) in tables {
        if !tracked {
            return Err(RegistryError::UntrackedTable { module, table });
        }
    }
    Ok(())
}

/// Refuses a module that forgot `kernel.guard_settings` or `kernel.guard_records`
/// on one of its tables: it could be written while it must not.
async fn check_guards(
    tx: &mut PgConnection,
    module: &'static str,
    unlocked: &[&str],
) -> Result<(), RegistryError> {
    let table: Option<String> = sqlx::query_scalar(
        "SELECT c.relname::text
         FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace
         WHERE n.nspname = $1 AND c.relkind IN ('r', 'p')
           -- Written by the tracking of the others.
           AND NOT EXISTS (SELECT FROM pg_trigger
                           WHERE tgrelid = c.oid AND tgname = 'append_only')
           AND NOT EXISTS (SELECT FROM pg_trigger
                           WHERE tgrelid = c.oid AND tgname = 'refuse_locked')
           AND n.nspname || '.' || c.relname <> ALL ($2)
         LIMIT 1",
    )
    .bind(module)
    .bind(unlocked)
    .fetch_optional(&mut *tx)
    .await?;
    match table {
        Some(table) => Err(RegistryError::UnguardedTable { module, table }),
        None => Ok(()),
    }
}
