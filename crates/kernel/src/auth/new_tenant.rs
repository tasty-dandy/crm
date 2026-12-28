//! Creating a tenant from the screens.

use axum::extract::State;
use serde::Deserialize;
use ts_rs::TS;
use uuid::Uuid;

use super::sign_in::{Profile, SignedIn, profile};
use super::{Context, Permission, objects, operator};
use crate::culture::Culture;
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
pub async fn create(
    State(db): State<Db>,
    signed_in: SignedIn,
    Json(input): Json<TenantInput>,
) -> Result<Json<Profile>> {
    if !signed_in.can_create_tenants {
        return Err(Error::forbidden(Reason::MissingPermission {
            permission: "create_tenants",
        }));
    }
    let name = required("name", input.name)?;
    let culture = input.culture.unwrap_or(Culture::DEFAULT);
    let user = signed_in.user;
    let context = Context::unrestricted(Uuid::now_v7(), format!("user:{}", user.id));
    let mut tx = db.begin(&context, Permission::Admin).await?;
    let tenant = operator::insert_tenant(&mut tx, &name, None, culture).await?;
    sqlx::query("INSERT INTO kernel.memberships (id, user_id, role_id) VALUES ($1, $2, $3)")
        .bind(Uuid::now_v7())
        .bind(user.id)
        .bind(tenant.admin_role_id)
        .execute(tx.conn())
        .await?;
    events::record(&mut tx, objects::USER_JOINED, user.id).await?;
    tx.commit().await?;
    Ok(Json(profile(&db, user, None).await?))
}
