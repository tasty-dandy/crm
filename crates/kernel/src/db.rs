use sqlx::{PgConnection, PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::{Context, Result};

/// Database handle given to modules. It only opens transactions bound to a
/// tenant, so a module cannot run a query outside of one by accident.
#[derive(Clone)]
pub struct Db {
    pool: PgPool,
}

impl Db {
    pub(crate) fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub(crate) fn pool(&self) -> &PgPool {
        &self.pool
    }

    pub async fn begin(&self, ctx: &Context) -> Result<TenantTx> {
        let mut tx = self.pool.begin().await?;
        // `true` limits the setting to this transaction: nothing leaks to the
        // next user of the pooled connection.
        sqlx::query("SELECT set_config('app.tenant_id', $1, true)")
            .bind(ctx.tenant_id.to_string())
            .execute(&mut *tx)
            .await?;
        Ok(TenantTx {
            tx,
            ctx: ctx.clone(),
        })
    }
}

/// Transaction bound to one tenant. Rolled back unless committed.
///
/// Modules pass it to one another, so that an operation spanning several
/// modules succeeds or fails as a whole.
pub struct TenantTx {
    tx: Transaction<'static, Postgres>,
    ctx: Context,
}

impl TenantTx {
    pub fn conn(&mut self) -> &mut PgConnection {
        &mut self.tx
    }

    pub fn tenant_id(&self) -> Uuid {
        self.ctx.tenant_id
    }

    pub fn actor(&self) -> &str {
        &self.ctx.actor
    }

    pub async fn commit(self) -> Result<()> {
        Ok(self.tx.commit().await?)
    }
}
