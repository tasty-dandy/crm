//! The currencies that a tenant works in, one being its reference. Its administrators choose
//! them among those of the [reference](crate::countries). Until then, it has a single one:
//! the main one of its country of reference.

use axum::Router;
use axum::extract::State;
use axum::routing::{delete, get, put};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::tenant::identity;
use super::{Context, Permission, objects};
use crate::actions::Action;
use crate::culture::{Culture, Names};
use crate::http::{Json, Path};
use crate::{Db, Error, Reason, Result, TenantTx, environments, events};

pub(super) fn routes() -> Router<Db> {
    Router::new()
        .route("/tenant/currencies", get(list).post(accept))
        .route("/tenant/currencies/{code}", delete(remove))
        .route("/tenant/currencies/{code}/reference", put(refer))
}

/// What is changed here. The screens have something to do for each one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
enum CurrencyAction {
    Accept,
    SetReference,
    Remove,
}

impl CurrencyAction {
    const fn names(self) -> Names {
        match self {
            Self::Accept => Names::new(
                "Accepter une devise",
                "Accept a currency",
                "Aceptar una moneda",
                "Währung akzeptieren",
                "Accetta una valuta",
            ),
            Self::SetReference => Names::new(
                "Mettre en référence",
                "Make it the reference",
                "Usar como referencia",
                "Als Referenz festlegen",
                "Imposta come riferimento",
            ),
            Self::Remove => Names::new("Retirer", "Remove", "Quitar", "Entfernen", "Rimuovi"),
        }
    }
}

type Told = Action<CurrencyAction>;

#[derive(Serialize, TS)]
#[ts(export)]
struct TenantCurrencies {
    /// In the order in which they were accepted.
    currencies: Vec<AcceptedCurrency>,
    accept: Told,
    /// The main one of the country of reference, when it is not accepted.
    proposed: Option<ProposedCurrency>,
}

#[derive(Serialize, TS)]
#[ts(export)]
struct AcceptedCurrency {
    /// Code of a [`Currency`](crate::countries::Currency).
    code: String,
    is_reference: bool,
    /// None on that of reference: another has to take its place first.
    actions: Vec<Told>,
}

#[derive(Serialize, TS)]
#[ts(export)]
struct ProposedCurrency {
    code: String,
    /// ISO2 code of the country.
    country: String,
}

#[derive(Deserialize, TS)]
#[ts(export)]
struct CurrencyInput {
    /// ISO 4217, three letters.
    code: String,
}

/// What a tenant works in.
#[derive(Debug)]
pub(super) struct Accepted {
    codes: Vec<String>,
    /// One of them.
    reference: String,
    /// By someone. Otherwise, it is the one that every tenant starts with.
    chosen: bool,
}

pub(super) async fn accepted(tx: &mut TenantTx) -> Result<Accepted> {
    let (codes, reference, culture): (Option<Vec<String>>, Option<String>, Culture) =
        sqlx::query_as("SELECT currencies, currency, culture FROM kernel.settings")
            .fetch_one(tx.conn())
            .await?;
    if let (Some(codes), Some(reference)) = (codes, reference) {
        return Ok(Accepted {
            codes,
            reference,
            chosen: true,
        });
    }
    // Antarctica has none: then that of the culture, whose country always has one.
    let first: String = sqlx::query_scalar(
        "SELECT c.currency
         FROM system.tenants t
              CROSS JOIN LATERAL (VALUES (1, COALESCE(t.first_country, t.country, $2)), (2, $2))
                  AS place (turn, country)
              JOIN system.country_currencies c ON c.country = place.country
         WHERE t.id = $1
         ORDER BY place.turn, c.rank LIMIT 1",
    )
    .bind(tx.tenant_id())
    .bind(culture.country())
    .fetch_one(&tx.system)
    .await?;
    Ok(Accepted {
        codes: vec![first.clone()],
        reference: first,
        chosen: false,
    })
}

/// Until the end of the transaction, nobody else changes them.
async fn lock(tx: &mut TenantTx) -> Result<Accepted> {
    sqlx::query("SELECT FROM kernel.settings FOR UPDATE")
        .execute(tx.conn())
        .await?;
    accepted(tx).await
}

async fn save(tx: &mut TenantTx, kept: &Accepted) -> Result<()> {
    sqlx::query("UPDATE kernel.settings SET currencies = $1, currency = $2")
        .bind(&kept.codes)
        .bind(&kept.reference)
        .execute(tx.conn())
        .await?;
    Ok(())
}

/// Keeps what the tenant had before its culture changed: the currencies never change on
/// their own.
pub(super) async fn stay(tx: &mut TenantTx, before: &Accepted) -> Result<()> {
    if !before.chosen && accepted(tx).await?.reference != before.reference {
        save(tx, before).await?;
    }
    Ok(())
}

async fn told(tx: &mut TenantTx, ctx: &Context, now: Accepted) -> Result<TenantCurrencies> {
    let off = match ctx.require(Permission::Admin) {
        Err(error) => Some(error),
        Ok(()) => environments::settings_lock(tx).await?.any,
    };
    let action = |key: CurrencyAction| Action::new(key, key.names(), off.as_ref());
    let country = identity(tx).await?.country;
    let main: Option<String> = sqlx::query_scalar(
        "SELECT currency FROM system.country_currencies WHERE country = $1 ORDER BY rank LIMIT 1",
    )
    .bind(&country)
    .fetch_optional(&tx.system)
    .await?;
    let proposed = main
        .filter(|code| !now.codes.contains(code))
        .map(|code| ProposedCurrency { code, country });
    let currencies = now.codes.into_iter().map(|code| {
        let is_reference = code == now.reference;
        let actions = match is_reference {
            true => Vec::new(),
            false => vec![
                action(CurrencyAction::SetReference),
                action(CurrencyAction::Remove),
            ],
        };
        AcceptedCurrency {
            code,
            is_reference,
            actions,
        }
    });
    Ok(TenantCurrencies {
        currencies: currencies.collect(),
        accept: action(CurrencyAction::Accept),
        proposed,
    })
}

/// Every member can read them, as the other settings.
async fn list(State(db): State<Db>, ctx: Context) -> Result<Json<TenantCurrencies>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let now = accepted(&mut tx).await?;
    Ok(Json(told(&mut tx, &ctx, now).await?))
}

/// Saves what changed, if anything did, and tells what there is now.
async fn finish(
    mut tx: TenantTx,
    ctx: &Context,
    now: Accepted,
    changed: bool,
) -> Result<Json<TenantCurrencies>> {
    if changed {
        save(&mut tx, &now).await?;
        let id = tx.tenant_id();
        events::record(&mut tx, objects::SETTINGS_CURRENCIES_CHANGED, id).await?;
    }
    let told = told(&mut tx, ctx, now).await?;
    tx.commit().await?;
    Ok(Json(told))
}

fn written(code: &str) -> String {
    code.trim().to_ascii_uppercase()
}

async fn accept(
    State(db): State<Db>,
    ctx: Context,
    Json(input): Json<CurrencyInput>,
) -> Result<Json<TenantCurrencies>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let code = written(&input.code);
    let known: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT FROM system.currencies WHERE code = $1)")
            .bind(&code)
            .fetch_one(&tx.system)
            .await?;
    if !known {
        return Err(Error::invalid(Reason::UnknownCurrency).on("code"));
    }
    let mut now = lock(&mut tx).await?;
    let changed = !now.codes.contains(&code);
    if changed {
        now.codes.push(code);
    }
    finish(tx, &ctx, now, changed).await
}

async fn refer(
    State(db): State<Db>,
    ctx: Context,
    Path(code): Path<String>,
) -> Result<Json<TenantCurrencies>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let code = written(&code);
    let mut now = lock(&mut tx).await?;
    if !now.codes.contains(&code) {
        return Err(Error::missing(Reason::CurrencyNotAccepted));
    }
    let changed = now.reference != code;
    now.reference = code;
    finish(tx, &ctx, now, changed).await
}

async fn remove(
    State(db): State<Db>,
    ctx: Context,
    Path(code): Path<String>,
) -> Result<Json<TenantCurrencies>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let code = written(&code);
    let mut now = lock(&mut tx).await?;
    if !now.codes.contains(&code) {
        return Err(Error::missing(Reason::CurrencyNotAccepted));
    }
    if now.reference == code {
        return Err(Error::conflict(Reason::ReferenceCurrency));
    }
    now.codes.retain(|one| *one != code);
    finish(tx, &ctx, now, true).await
}
