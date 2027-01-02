//! Countries, the cultures of each, their languages and their currencies. This
//! reference is common to all tenants and comes with the program.

use std::collections::{HashMap, HashSet};

use axum::Router;
use axum::extract::State;
use axum::routing::get;
use serde::Serialize;
use sqlx::types::Json as Jsonb;
use ts_rs::TS;

use crate::culture::{Labels, Language};
use crate::http::Json;
use crate::{Db, Error, Reason, Result, TenantTx, holidays};

#[derive(Debug, Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct Country {
    /// ISO 3166-1, two letters.
    iso2: String,
    /// ISO 3166-1, three letters.
    iso3: String,
    #[sqlx(json)]
    names: Labels,
    #[sqlx(skip)]
    cultures: Vec<CountryCulture>,
    /// Codes of each [`Currency`] in use today, the main one first.
    currencies: Vec<String>,
    /// Whether its public holidays are known.
    has_holidays: bool,
}

/// Not only those of the screens, which are a [`Culture`](crate::culture::Culture).
#[derive(Debug, Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct CountryCulture {
    /// `fr-CH`, or `sr-Latn-RS` when a language has several alphabets.
    tag: String,
    #[serde(skip)]
    country: String,
    /// Code of a [`SpokenLanguage`].
    language: String,
    /// Number that Microsoft gives to the culture, if any.
    lcid: Option<i32>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct SpokenLanguage {
    /// ISO 639.
    code: String,
    names: Labels,
}

#[derive(Debug, Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct Currency {
    /// ISO 4217, three letters.
    code: String,
    /// ISO 4217, three digits: `008` keeps its zeros.
    numeric_code: String,
    /// Several currencies share `$`. The code itself when there is no sign.
    symbol: String,
    #[sqlx(json)]
    names: Labels,
    /// How many digits an amount has after the decimal separator.
    decimals: i16,
}

/// Open to all: these are public standards, and screens outside a tenant show
/// them too.
pub(crate) fn routes(db: Db) -> Router {
    Router::new()
        .route("/countries", get(countries))
        .route("/countries/{iso2}/holidays", get(holidays::of_country))
        .route("/currencies", get(currencies))
        .route("/languages", get(languages))
        .with_state(db)
}

async fn countries(State(db): State<Db>) -> Result<Json<Vec<Country>>> {
    let rows: Vec<CountryCulture> = sqlx::query_as(
        "SELECT tag, country, language, lcid FROM system.cultures ORDER BY tag COLLATE \"C\"",
    )
    .fetch_all(db.system())
    .await?;
    let mut cultures: HashMap<String, Vec<CountryCulture>> = HashMap::new();
    for culture in rows {
        cultures
            .entry(culture.country.clone())
            .or_default()
            .push(culture);
    }
    let mut countries: Vec<Country> = sqlx::query_as(
        "SELECT iso2, iso3, names, calendar IS NOT NULL AS has_holidays, \
                ARRAY(SELECT currency FROM system.country_currencies \
                      WHERE country = iso2 ORDER BY rank) AS currencies \
         FROM system.countries ORDER BY iso2",
    )
    .fetch_all(db.system())
    .await?;
    for country in &mut countries {
        country.cultures = cultures.remove(&country.iso2).unwrap_or_default();
    }
    Ok(Json(countries))
}

async fn currencies(State(db): State<Db>) -> Result<Json<Vec<Currency>>> {
    let currencies = sqlx::query_as(
        "SELECT code, numeric_code, symbol, names, decimals \
         FROM system.currencies ORDER BY code",
    )
    .fetch_all(db.system())
    .await?;
    Ok(Json(currencies))
}

async fn languages(State(db): State<Db>) -> Result<Json<Vec<SpokenLanguage>>> {
    let rows: Vec<(String, Jsonb<Labels>)> =
        sqlx::query_as("SELECT code, names FROM system.languages ORDER BY code")
            .fetch_all(db.system())
            .await?;
    let languages = rows
        .into_iter()
        .map(|(code, Jsonb(names))| SpokenLanguage { code, names });
    Ok(Json(languages.collect()))
}

/// ISO codes of all the countries, in two letters.
pub async fn codes(tx: &TenantTx) -> Result<HashSet<String>> {
    let codes: Vec<String> = sqlx::query_scalar("SELECT iso2 FROM system.countries")
        .fetch_all(&tx.system)
        .await?;
    Ok(codes.into_iter().collect())
}

/// The same codes, in the order of the names in a language.
pub async fn by_name(tx: &TenantTx, language: Language) -> Result<Vec<String>> {
    Ok(
        sqlx::query_scalar("SELECT iso2 FROM system.countries ORDER BY lower(names ->> $1), iso2")
            .bind(language.code())
            .fetch_all(&tx.system)
            .await?,
    )
}

/// Every country, with its names.
pub async fn all_names(tx: &TenantTx) -> Result<Vec<(String, Labels)>> {
    let rows: Vec<(String, Jsonb<Labels>)> =
        sqlx::query_as("SELECT iso2, names FROM system.countries ORDER BY iso2")
            .fetch_all(&tx.system)
            .await?;
    let rows = rows.into_iter().map(|(iso2, Jsonb(names))| (iso2, names));
    Ok(rows.collect())
}

/// What a country is called. `None` if it is not in the reference.
pub async fn name(tx: &TenantTx, iso2: &str, language: Language) -> Result<Option<String>> {
    let names: Option<Jsonb<Labels>> =
        sqlx::query_scalar("SELECT names FROM system.countries WHERE iso2 = $1")
            .bind(iso2)
            .fetch_optional(&tx.system)
            .await?;
    Ok(names.and_then(|Jsonb(names)| names.get(language).map(str::to_owned)))
}

/// Refuses a country that is not in the reference.
pub async fn check(tx: &TenantTx, field: &str, iso2: &str) -> Result<()> {
    let known: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT FROM system.countries WHERE iso2 = $1)")
            .bind(iso2)
            .fetch_one(&tx.system)
            .await?;
    if known {
        Ok(())
    } else {
        Err(Error::invalid(Reason::UnknownCountry).on(field))
    }
}
