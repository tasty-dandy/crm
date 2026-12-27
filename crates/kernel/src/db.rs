use sqlx::{PgConnection, PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::{Context, Permission, Result};

/// Database handle given to modules. It only opens transactions bound to a
/// tenant, so a module cannot run a query outside of one by accident.
#[derive(Clone)]
pub struct Db {
    pool: PgPool,
}

impl Db {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub(crate) fn pool(&self) -> &PgPool {
        &self.pool
    }

    /// Opens a transaction, provided the caller holds the permission. Asking
    /// for it here means that no handler can forget to check.
    pub async fn begin(&self, ctx: &Context, permission: Permission) -> Result<TenantTx> {
        ctx.require(permission)?;
        let mut tx = self.pool.begin().await?;
        // `true` limits the settings to this transaction: nothing leaks to the
        // next user of the pooled connection. The operation and the actor are
        // written by the database next to each change.
        sqlx::query(
            "SELECT set_config('app.tenant_id', $1, true),
                    set_config('app.operation_id', $2, true),
                    set_config('app.actor', $3, true)",
        )
        .bind(ctx.tenant_id.to_string())
        .bind(Uuid::now_v7().to_string())
        .bind(&ctx.actor)
        .execute(&mut *tx)
        .await?;
        Ok(TenantTx {
            tx,
            tenant_id: ctx.tenant_id,
        })
    }
}

/// Transaction bound to one tenant. Rolled back unless committed.
///
/// Modules pass it to one another, so that an operation spanning several
/// modules succeeds or fails as a whole.
pub struct TenantTx {
    tx: Transaction<'static, Postgres>,
    tenant_id: Uuid,
}

impl TenantTx {
    pub fn conn(&mut self) -> &mut PgConnection {
        &mut self.tx
    }

    pub fn tenant_id(&self) -> Uuid {
        self.tenant_id
    }

    pub async fn commit(self) -> Result<()> {
        Ok(self.tx.commit().await?)
    }
}
