//! Creating a tenant, from the screens or the command line: its row in the
//! system database, then its own database, then what opens it.

use axum::extract::State;
use serde::Deserialize;
use sqlx::{AssertSqlSafe, PgPool};
use ts_rs::TS;
use uuid::Uuid;

use super::access::grant;
use super::operator::slug_error;
use super::sign_in::{Profile, SignedIn, User, insert_member, profile};
use super::{Context, Permission, objects};
use crate::culture::Culture;
use crate::db::{Address, SystemTx};
use crate::http::Json;
use crate::text::required;
use crate::{Db, Error, Reason, Result, events};

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct TenantInput {
    name: String,
    /// Its culture of reference. French of France by default.
    culture: Option<Culture>,
}

/// Creates a tenant administered by the person asking.
pub async fn from_screens(
    State(db): State<Db>,
    signed_in: SignedIn,
    Json(input): Json<TenantInput>,
) -> Result<Json<Profile>> {
    if !signed_in.can_create_tenants {
        return Err(Error::forbidden(Reason::MissingPermission {
            permission: "create_tenants",
        }));
    }
    let user = signed_in.user;
    let creation = Creation {
        name: required("name", input.name)?,
        slug: None,
        culture: input.culture.unwrap_or(Culture::DEFAULT),
        founder: Some(user.clone()),
    };
    creation.run(&db).await?;
    Ok(Json(profile(&db, user, None).await?))
}

pub struct NewTenant {
    pub id: Uuid,
    /// Its short name in addresses.
    pub slug: String,
}

pub struct Creation {
    pub name: String,
    /// Without one, it is made from the name.
    pub slug: Option<String>,
    pub culture: Culture,
    /// Its first administrator, if any.
    pub founder: Option<User>,
}

impl Creation {
    pub async fn run(self, db: &Db) -> Result<NewTenant> {
        let db = db.clone();
        // It goes to its end even if the person closes the page meanwhile.
        tokio::spawn(async move { self.run_to_the_end(&db).await })
            .await
            .map_err(|error| Error::Internal(error.to_string()))?
    }

    async fn run_to_the_end(&self, db: &Db) -> Result<NewTenant> {
        let id = Uuid::now_v7();
        let actor = match &self.founder {
            Some(user) => format!("user:{}", user.id),
            None => "operator".to_owned(),
        };
        let context = Context::unrestricted(id, actor);
        let (slug, address) = self.reserve(db, &context).await?;
        match self.build(db, &context, address).await {
            Ok(()) => Ok(NewTenant { id, slug }),
            Err(error) => {
                if let Err(error) = abandon(db, &context).await {
                    tracing::error!(?error, tenant_id = %id, "a half-made tenant remains");
                }
                Err(error)
            }
        }
    }

    /// Takes the slug and the name of the database.
    async fn reserve(&self, db: &Db, context: &Context) -> Result<(String, Address)> {
        let mut tx = db.begin_system(context, Permission::Admin).await?;
        let id = tx.tenant_id();
        let database = free_database(&mut tx, &self.name).await?;
        let slug = sqlx::query_scalar(
            "INSERT INTO system.tenants (id, name, slug, server_id, database_name)
             SELECT $1, $2, COALESCE($3, system.free_slug($2)), id, $4
             FROM system.servers WHERE host IS NULL RETURNING slug",
        )
        .bind(id)
        .bind(&self.name)
        .bind(&self.slug)
        .bind(&database)
        .fetch_one(tx.conn())
        .await
        .map_err(slug_error)?;
        events::record_system(&mut tx, objects::TENANT_CREATED, id).await?;
        tx.commit().await?;
        let address = Address {
            host: None,
            port: None,
            database,
        };
        Ok((slug, address))
    }

    async fn build(&self, db: &Db, context: &Context, mut address: Address) -> Result<()> {
        // Another program may take the name first: that database is not ours.
        while !create_database(db.system(), &address.database, context.tenant_id).await? {
            let mut tx = db.begin_system(context, Permission::Admin).await?;
            address.database = free_database(&mut tx, &self.name).await?;
            sqlx::query("UPDATE system.tenants SET database_name = $2 WHERE id = $1")
                .bind(context.tenant_id)
                .bind(&address.database)
                .execute(tx.conn())
                .await?;
            events::record_system(&mut tx, objects::TENANT_MOVED, context.tenant_id).await?;
            tx.commit().await?;
        }
        let pool = db.connect(&address);
        let filled = self.fill(db, context, &pool).await;
        pool.close().await;
        filled?;

        let mut tx = db.begin_system(context, Permission::Admin).await?;
        sqlx::query("UPDATE system.tenants SET state = 'open' WHERE id = $1")
            .bind(context.tenant_id)
            .execute(tx.conn())
            .await?;
        if let Some(founder) = &self.founder {
            grant(&mut tx, founder.id).await?;
        }
        events::record_system(&mut tx, objects::TENANT_OPENED, context.tenant_id).await?;
        tx.commit().await
    }

    /// Puts the tables in the new database, and its first administrator.
    async fn fill(&self, db: &Db, context: &Context, pool: &PgPool) -> Result<()> {
        db.prepare(pool)
            .await
            .map_err(|error| Error::Internal(error.to_string()))?;
        let (mut tx, _) = db.start(pool, context).await?;
        sqlx::query(
            "INSERT INTO kernel.settings (id, cultures, culture) VALUES ($1, ARRAY[$2], $2)",
        )
        .bind(context.tenant_id)
        .bind(self.culture)
        .execute(tx.conn())
        .await?;
        let role_id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO kernel.roles (id, name, is_admin) VALUES ($1, 'Administrateur', true)",
        )
        .bind(role_id)
        .execute(tx.conn())
        .await?;
        events::record(&mut tx, objects::SETTINGS_CREATED, context.tenant_id).await?;
        if let Some(founder) = &self.founder {
            insert_member(&mut tx, founder, role_id).await?;
        }
        tx.commit().await
    }
}

/// A name for the database of a tenant that nothing uses on the server.
async fn free_database(tx: &mut SystemTx, name: &str) -> Result<String> {
    // Two tenants created at once do not choose the same.
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('system.databases', 0))")
        .execute(tx.conn())
        .await?;
    Ok(sqlx::query_scalar(
        "SELECT candidate FROM (
             SELECT i, CASE WHEN plain ~ '^[a-z]' THEN '' ELSE 'crm_' END || plain || '_production'
                       || CASE WHEN i > 1 THEN '_' || i ELSE '' END AS candidate
             FROM replace(system.plain_name($1), '-', '_') plain, generate_series(1, 100000) i
         ) candidates
         WHERE NOT EXISTS (SELECT FROM pg_database WHERE datname = candidate)
           AND NOT EXISTS (SELECT FROM system.tenants t JOIN system.servers s ON s.id = t.server_id
                           WHERE s.host IS NULL AND t.database_name = candidate)
         ORDER BY i LIMIT 1",
    )
    .bind(name)
    .fetch_one(tx.conn())
    .await?)
}

/// Returns `false` if the name is taken. The comment tells to whom a database
/// belongs, for whoever looks at the server.
async fn create_database(system: &PgPool, name: &str, tenant_id: Uuid) -> Result<bool> {
    // `name` is made of [a-z0-9_].
    let created = sqlx::raw_sql(AssertSqlSafe(format!(
        "CREATE DATABASE \"{name}\" TEMPLATE template0"
    )))
    .execute(system)
    .await;
    if let Err(error) = created {
        let code = error.as_database_error().and_then(|e| e.code());
        // Taken, or being taken at this very moment.
        return match code.as_deref() {
            Some("42P04" | "23505") => Ok(false),
            _ => Err(error.into()),
        };
    }
    let owner: String = sqlx::query_scalar("SELECT current_database()::text")
        .fetch_one(system)
        .await?;
    let owner = owner.replace('\'', "''");
    sqlx::raw_sql(AssertSqlSafe(format!(
        "COMMENT ON DATABASE \"{name}\" IS 'crm {owner} {tenant_id}'"
    )))
    .execute(system)
    .await?;
    Ok(true)
}

/// Undoes a creation that failed. Only touches the database made for it.
async fn abandon(db: &Db, context: &Context) -> Result<()> {
    let mut tx = db.begin_system(context, Permission::Admin).await?;
    let database: Option<String> = sqlx::query_scalar(
        "DELETE FROM system.tenants WHERE id = $1 AND state = 'creating' RETURNING database_name",
    )
    .bind(context.tenant_id)
    .fetch_optional(tx.conn())
    .await?;
    events::record_system(&mut tx, objects::TENANT_ABANDONED, context.tenant_id).await?;
    tx.commit().await?;
    let Some(database) = database else {
        return Ok(());
    };
    let ours: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM pg_database
                        WHERE datname = $1 AND shobj_description(oid, 'pg_database')
                            = concat_ws(' ', 'crm', current_database(), $2))",
    )
    .bind(&database)
    .bind(context.tenant_id.to_string())
    .fetch_one(db.system())
    .await?;
    if ours {
        sqlx::raw_sql(AssertSqlSafe(format!(
            "DROP DATABASE \"{database}\" WITH (FORCE)"
        )))
        .execute(db.system())
        .await?;
    }
    Ok(())
}
