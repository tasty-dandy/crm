//! A production that goes on in another database of its server, filled with one
//! of its backups. People keep the access that they have now: going back in
//! time never lets anyone in again.

use sqlx::PgPool;
use uuid::Uuid;

use super::members::{admins, has_admin};
use super::new_tenant::{LIMIT, PRODUCTION, address_of};
use super::profiles::{self, BuiltinProfile};
use super::{Permission, connections, objects, tenant_database};
use crate::db::{Address, SystemTx};
use crate::{Context, Db, Error, RegistryError, Result, TenantTx, events};

/// Makes an empty database for a tenant, next to its own. Dropped once its
/// update is over, unless [`settle`] is called.
pub(crate) async fn make_room(db: &Db, ctx: &Context) -> Result<Address> {
    let mut address = address_of(db, ctx.tenant_id).await?;
    let mark = tenant_database::mark(db.system(), ctx.tenant_id).await?;
    let mut server = db.enter(&address.server).await?;
    loop {
        let taken = tenant_database::names(&mut server).await?;
        let mut tx = db.begin_system(ctx, Permission::Admin).await?;
        let name: String = sqlx::query_scalar("SELECT name FROM system.tenants WHERE id = $1")
            .bind(ctx.tenant_id)
            .fetch_one(tx.conn())
            .await?;
        let id = address.server.id;
        address.database =
            tenant_database::free_name(&mut tx, id, &name, PRODUCTION, &taken).await?;
        add_spare(&mut tx, &address).await?;
        // Known before it exists, so that nothing is left behind.
        tx.commit().await?;
        if tenant_database::make(&mut server, &address.database, &mark).await? {
            return Ok(address);
        }
    }
}

async fn add_spare(tx: &mut SystemTx, address: &Address) -> Result<()> {
    sqlx::query(
        "INSERT INTO system.spare_databases (server_id, database_name, tenant_id)
         VALUES ($1, $2, system.current_tenant()) ON CONFLICT DO NOTHING",
    )
    .bind(address.server.id)
    .bind(&address.database)
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// Brings a database just filled with a backup up to date, and gives it the
/// people of now. Until `former` is over, nobody changes them there.
pub(crate) async fn bring_up(
    db: &Db,
    ctx: &Context,
    pool: &PgPool,
    former: &mut TenantTx,
) -> Result<()> {
    let mut database = pool.acquire().await?;
    db.prepare(&mut database)
        .await
        .map_err(|error| match error {
            RegistryError::Database(error) => error.into(),
            error => Error::Internal(error.to_string()),
        })?;
    drop(database);
    let (mut tx, owner) = db.start(pool, ctx).await?;
    if owner != Some(ctx.tenant_id) {
        return Err(Error::Internal(format!("the backup is that of {owner:?}")));
    }
    sqlx::query("LOCK TABLE kernel.members IN SHARE MODE")
        .execute(former.conn())
        .await?;
    let members: serde_json::Value =
        sqlx::query_scalar("SELECT COALESCE(jsonb_agg(to_jsonb(m)), '[]') FROM kernel.members m")
            .fetch_one(former.conn())
            .await?;
    // Whoever has a profile that did not exist gets the one that everyone has.
    sqlx::query(
        "INSERT INTO kernel.members (id, user_id, name, profile_id, active, culture, created_at)
         SELECT m.id, m.user_id, m.name,
                COALESCE((SELECT p.id FROM kernel.profiles p WHERE p.id = m.profile_id),
                         (SELECT p.id FROM kernel.profiles p WHERE p.builtin = 'default')),
                m.active, m.culture, m.created_at
         FROM jsonb_populate_recordset(NULL::kernel.members, $1) m
         ON CONFLICT (user_id) DO UPDATE
             SET name = EXCLUDED.name, profile_id = EXCLUDED.profile_id, active = EXCLUDED.active,
                 culture = EXCLUDED.culture",
    )
    .bind(&members)
    .execute(tx.conn())
    .await?;
    sqlx::query(
        "UPDATE kernel.members SET active = false
         WHERE active AND user_id NOT IN
             (SELECT m.user_id FROM jsonb_populate_recordset(NULL::kernel.members, $1) m)",
    )
    .bind(&members)
    .execute(tx.conn())
    .await?;
    connections::carry(former, &mut tx).await?;
    // The profiles are those of then. If nobody could administer any more, those
    // who do now still can.
    if !has_admin(&mut tx).await? {
        let profile_id = profiles::builtin(&mut tx, BuiltinProfile::Admin).await?;
        sqlx::query(
            "UPDATE kernel.members SET profile_id = $1 WHERE active AND user_id = ANY ($2)",
        )
        .bind(profile_id)
        .bind(admins(former).await?)
        .execute(tx.conn())
        .await?;
    }
    let kept: bool = sqlx::query_scalar("SELECT kept FROM kernel.settings_lock")
        .fetch_one(former.conn())
        .await?;
    // Its records may have been waiting when it was saved.
    sqlx::query(
        "UPDATE kernel.settings_lock SET update_id = NULL, locked = true, kept = kept OR $1",
    )
    .bind(kept)
    .execute(tx.conn())
    .await?;
    events::record(&mut tx, objects::SETTINGS_RESTORED, ctx.tenant_id).await?;
    tx.commit().await
}

/// From the end of the transaction on, the tenant is in this database. Its
/// former one becomes a spare one.
pub(crate) async fn settle(tx: &mut SystemTx, former: &Address, new: &Address) -> Result<()> {
    sqlx::query("DELETE FROM system.spare_databases WHERE server_id = $1 AND database_name = $2")
        .bind(new.server.id)
        .bind(&new.database)
        .execute(tx.conn())
        .await?;
    add_spare(tx, former).await?;
    sqlx::query("UPDATE system.tenants SET database_name = $1 WHERE id = system.current_tenant()")
        .bind(&new.database)
        .execute(tx.conn())
        .await?;
    let tenant_id = tx.tenant_id();
    events::record_system(tx, objects::TENANT_MOVED, tenant_id).await
}

/// Drops the databases that no longer serve, all of them or those of a tenant.
/// Those of a silent server wait.
pub(crate) async fn drop_spares(db: &Db, tenant: Option<Uuid>) -> Result<()> {
    let spares: Vec<Address> = sqlx::query_as(
        "SELECT d.server_id, s.host, s.port, s.username, s.password, d.database_name AS database
         FROM system.spare_databases d JOIN system.servers s ON s.id = d.server_id
         WHERE ($1 IS NULL OR d.tenant_id = $1)
           AND NOT EXISTS (SELECT FROM system.running_updates r WHERE r.tenant_id = d.tenant_id)",
    )
    .bind(tenant)
    .fetch_all(db.system())
    .await?;
    for spare in spares {
        let work = tokio::time::timeout(LIMIT, drop_spare(db, &spare)).await;
        if let Err(error) = work.unwrap_or(Err(Error::Unavailable)) {
            tracing::error!(
                ?error,
                database = spare.database,
                "a former database remains"
            );
        }
    }
    Ok(())
}

async fn drop_spare(db: &Db, spare: &Address) -> Result<()> {
    let mut guard = db.system().begin().await?;
    // Asked again once alone: a tenant may have started to use it.
    let tenant: Option<Uuid> = sqlx::query_scalar(
        "SELECT d.tenant_id FROM system.spare_databases d
         WHERE d.server_id = $1 AND d.database_name = $2
           AND NOT EXISTS (SELECT FROM system.running_updates r WHERE r.tenant_id = d.tenant_id)
         FOR UPDATE OF d SKIP LOCKED",
    )
    .bind(spare.server.id)
    .bind(&spare.database)
    .fetch_optional(&mut *guard)
    .await?;
    let Some(tenant) = tenant else { return Ok(()) };
    if address_of(db, tenant).await? != *spare {
        let mark = tenant_database::mark(db.system(), tenant).await?;
        let mut server = db.enter(&spare.server).await?;
        tenant_database::drop(&mut server, &spare.database, &mark).await?;
    }
    sqlx::query("DELETE FROM system.spare_databases WHERE server_id = $1 AND database_name = $2")
        .bind(spare.server.id)
        .bind(&spare.database)
        .execute(&mut *guard)
        .await?;
    guard.commit().await?;
    Ok(())
}
