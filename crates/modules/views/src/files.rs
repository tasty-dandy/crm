//! The files of the records, for the programs: sent before an action gives them to a record,
//! and read with the same rights as it.

use axum::Extension;
use axum::body::Body;
use axum::extract::State;
use axum::http::header::CONTENT_LENGTH;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use crm_kernel::files;
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::{Context, Db, Error, Permission, Result};
use serde::Deserialize;
use uuid::Uuid;

use crate::Program;
use crate::contract::File;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Named {
    name: String,
}

pub async fn send(
    State(db): State<Db>,
    Extension(program): Extension<Program>,
    ctx: Context,
    Path(field): Path<Uuid>,
    Query(Named { name }): Query<Named>,
    headers: HeaderMap,
    body: Body,
) -> Result<(StatusCode, Json<File>)> {
    let wanted = {
        let mut tx = db.begin(&ctx, Permission::Member).await?;
        crm_schemas::file_field(&mut tx, program.tables, field)
            .await?
            .1
    };
    let length = headers.get(CONTENT_LENGTH);
    let length = length.and_then(|length| length.to_str().ok()?.parse().ok());
    let file = files::receive(&db, &ctx, wanted, name, length, body).await?;
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let told = crm_schemas::file_details(&mut tx, &[file.id]).await?;
    let told = told.first().ok_or(Error::NotFound)?;
    Ok((StatusCode::CREATED, Json(File::from(told))))
}

pub async fn read(State(db): State<Db>, ctx: Context, Path(key): Path<Uuid>) -> Result<Response> {
    crm_schemas::give_file(&db, &ctx, key, false).await
}
