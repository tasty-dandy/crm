//! The feed itself, by OData V4: <https://docs.oasis-open.org/odata/odata/v4.01/>. Only to
//! read. Who asks was settled before: see `crm_kernel::auth`.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::Duration;

use axum::extract::{Request, State};
use axum::http::header::CONTENT_TYPE;
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::any;
use axum::{Extension, Router};
use crm_guards::{Catalogue, Conditions};
use crm_kernel::auth::{CalledAt, check_reader};
use crm_kernel::{Context, Db, Error, Permission, TenantTx, culture};
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use uuid::Uuid;

use crate::description;
use crate::exposure::{self, Exposed};
use crate::options::{Options, Wishes};
use crate::reading::Reader;
use crate::refused::{Refused, Result, invalid, no_table, read_only, unsupported};
use crate::tables::{self, Table, Type};
use crate::views;

/// Under that of the API for programs.
const PATH: &str = "/data";
/// A reading that takes longer is given up: people are working.
const LONGEST: Duration = Duration::from_secs(20);
/// How many at the same time for a company. The others wait, for so long at most.
const AT_ONCE: usize = 3;
const WAIT: Duration = Duration::from_secs(20);

pub fn routes() -> Router<Db> {
    Router::new()
        .route(PATH, any(serve))
        .route(&format!("{PATH}/"), any(serve))
        .route(&format!("{PATH}/{{*rest}}"), any(serve))
}

/// The tables that the key of this request reads.
async fn tables(tx: &mut TenantTx, catalogue: &Catalogue) -> crm_kernel::Result<Vec<Table>> {
    let exposed = Exposed::read(tx).await?;
    let tables = tables::all(tx).await?;
    let views = views::tables(tx, &tables, catalogue).await?;
    Ok(exposure::exposed(tables, views, &exposed, tx.context()))
}

/// A place among the readings of a company.
async fn place(tenant: Uuid) -> crm_kernel::Result<OwnedSemaphorePermit> {
    static READINGS: LazyLock<Mutex<HashMap<Uuid, Arc<Semaphore>>>> = LazyLock::new(Mutex::default);
    let readings = {
        let mut all = READINGS.lock().unwrap_or_else(PoisonError::into_inner);
        let readings = all.entry(tenant);
        readings
            .or_insert_with(|| Arc::new(Semaphore::new(AT_ONCE)))
            .clone()
    };
    let place = tokio::time::timeout(WAIT, readings.acquire_owned()).await;
    match place {
        Ok(Ok(place)) => Ok(place),
        _ => Err(Error::TooManyCalls(Duration::from_secs(10))),
    }
}

async fn serve(
    State(db): State<Db>,
    Extension(CalledAt(origin)): Extension<CalledAt>,
    ctx: Context,
    request: Request,
) -> Response {
    let (parts, _) = request.into_parts();
    let asked = Asked {
        method: &parts.method,
        // Without what the router took away.
        path: parts.uri.path().trim_start_matches(PATH).trim_matches('/'),
        query: parts.uri.query().unwrap_or_default(),
        headers: &parts.headers,
        base: format!("{origin}/api/v1{PATH}"),
    };
    match answer(&db, &ctx, &asked).await {
        Ok(response) => response,
        Err(refused) => refused.into_response(),
    }
}

struct Asked<'a> {
    method: &'a Method,
    path: &'a str,
    query: &'a str,
    headers: &'a HeaderMap,
    /// Full address of the feed.
    base: String,
}

fn sent(kind: &str, body: String) -> Response {
    let mut response = (StatusCode::OK, body).into_response();
    let headers = response.headers_mut();
    if let Ok(kind) = HeaderValue::from_str(kind) {
        headers.insert(CONTENT_TYPE, kind);
    }
    headers.insert("odata-version", HeaderValue::from_static("4.0"));
    // What a key reads is not for a cache on the way.
    headers.insert("cache-control", HeaderValue::from_static("no-store"));
    response
}

async fn answer(db: &Db, ctx: &Context, asked: &Asked<'_>) -> Result<Response> {
    if !matches!(*asked.method, Method::GET | Method::HEAD) {
        return Err(read_only());
    }
    let parameters = parameters(asked.query)?;
    let _place = place(ctx.tenant_id()).await?;
    let mut tx = db.begin(ctx, Permission::Member).await?;
    tx.limit_time(LONGEST).await?;
    check_reader(&mut tx).await?;
    let catalogue = Catalogue::load(&mut tx).await?;
    let tables = tables(&mut tx, &catalogue).await?;
    let language = culture::reference(&mut tx).await?.language();
    let path = decoded(asked.path, false)?;
    if path == "$metadata" {
        let body = description::metadata(&tables, language);
        return Ok(sent("application/xml", body));
    }
    let format = parameters.iter().find(|(name, _)| name == "$format");
    let wishes = Wishes::read(asked.headers, format.map(|(_, value)| value.as_str()))?;
    let json = match wishes.exact {
        true => "application/json;odata.metadata=minimal;IEEE754Compatible=true",
        false => "application/json;odata.metadata=minimal",
    };
    if path.is_empty() {
        let body = description::service(&tables, &asked.base, language);
        return Ok(sent(json, body));
    }
    let options = Options::read(&parameters)?;
    let guards: Vec<_> = tables.iter().filter_map(|one| one.guard.clone()).collect();
    let conditions = Conditions::load(&mut tx, ctx, &catalogue, &guards, 1).await?;
    let reader = Reader {
        tables: &tables,
        catalogue: &catalogue,
        conditions,
        wishes,
    };
    let place = Place::read(&path)?;
    let table = tables.iter().find(|table| table.name == place.table);
    let table = table.ok_or_else(|| no_table(place.table))?;
    let context = format!("{}/$metadata#{}", asked.base, table.name);
    match place.what {
        What::Count => {
            let count = reader.count(table, &options)?.count(&mut tx).await?;
            Ok(sent("text/plain", count.to_string()))
        }
        What::One(key) => {
            let key = key_of(table, key)?;
            let row = reader.one(table, &key, &options)?.row(&mut tx).await?;
            let row = row.ok_or_else(|| Refused::Told {
                status: StatusCode::NOT_FOUND,
                code: "NotFound",
                message: "There is no such row for this key.".to_owned(),
            })?;
            let context = context + "/$entity";
            let body = with_first(&row, "@odata.context", &context);
            Ok(sent(json, body))
        }
        What::All => {
            let page = reader.page(table, &options)?.read(&mut tx).await?;
            drop(tx);
            let mut body = format!("{{\"@odata.context\":{}", quoted(&context));
            if let Some(count) = page.count {
                // In the form that goes with the other numbers.
                let count = match wishes.exact {
                    true => format!("\"{count}\""),
                    false => count.to_string(),
                };
                body.push_str(&format!(",\"@odata.count\":{count}"));
            }
            body.push_str(",\"value\":[");
            body.push_str(&page.rows.join(","));
            body.push(']');
            if let Some(after) = page.next {
                let left = options.top.map(|top| top - page.rows.len());
                let next = next(&asked.base, &table.name, &parameters, left, &after.token());
                body.push_str(&format!(",\"@odata.nextLink\":{}", quoted(&next)));
            }
            body.push('}');
            Ok(sent(json, body))
        }
    }
}

fn quoted(text: &str) -> String {
    serde_json::Value::from(text).to_string()
}

/// The JSON of an object, with one more value at the start.
fn with_first(row: &str, name: &str, value: &str) -> String {
    let rest = row.trim_start().trim_start_matches('{');
    format!("{{{}:{},{rest}", quoted(name), quoted(value))
}

/// The address of the next page: the same one, further.
fn next(
    base: &str,
    table: &str,
    parameters: &[(String, String)],
    left: Option<usize>,
    token: &str,
) -> String {
    let encoded = |text: &str| {
        const KEPT: &AsciiSet = &NON_ALPHANUMERIC.remove(b'$').remove(b'-').remove(b'_');
        utf8_percent_encode(text, KEPT).to_string()
    };
    let kept = parameters
        .iter()
        .filter(|(name, _)| !matches!(name.as_str(), "$skip" | "$skiptoken" | "$top"));
    let mut all: Vec<_> = kept
        .map(|(name, value)| format!("{}={}", encoded(name), encoded(value)))
        .collect();
    all.extend(left.map(|left| format!("$top={left}")));
    all.push(format!("$skiptoken={token}"));
    format!("{base}/{table}?{}", all.join("&"))
}

fn decoded(text: &str, spaces: bool) -> Result<String> {
    let text = match spaces {
        true => text.replace('+', " "),
        false => text.to_owned(),
    };
    let text = percent_decode_str(&text).decode_utf8();
    let text = text.map_err(|_| invalid("The address is not in UTF-8."))?;
    Ok(text.into_owned())
}

fn parameters(query: &str) -> Result<Vec<(String, String)>> {
    let pairs = query.split('&').filter(|pair| !pair.is_empty());
    let pairs = pairs.map(|pair| {
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        Ok((decoded(name, true)?, decoded(value, true)?))
    });
    pairs.collect()
}

/// What a path leads to.
#[derive(Debug, PartialEq, Eq)]
struct Place<'a> {
    table: &'a str,
    what: What<'a>,
}

#[derive(Debug, PartialEq, Eq)]
enum What<'a> {
    All,
    Count,
    /// What is between parentheses.
    One(&'a str),
}

impl<'a> Place<'a> {
    fn read(path: &'a str) -> Result<Self> {
        if path == "$batch" {
            return Err(unsupported("$batch"));
        }
        if let Some(table) = path.strip_suffix("/$count") {
            let what = What::Count;
            return Ok(Self { table, what });
        }
        if let Some((table, rest)) = path.split_once('(') {
            let key = rest.strip_suffix(')');
            let key = key.ok_or_else(|| unsupported("What follows the key of a row"))?;
            let what = What::One(key);
            return Ok(Self { table, what });
        }
        let what = What::All;
        Ok(Self { table: path, what })
    }
}

/// The values of a key, in the order of its columns: `(…)`, or `(a=…,b=…)`.
fn key_of(table: &Table, text: &str) -> Result<Vec<String>> {
    let wrong = || invalid("The key of a row cannot be read.");
    let value = |column: Type, text: &str| match column {
        Type::Text => {
            let inner = text
                .strip_prefix('\'')
                .and_then(|text| text.strip_suffix('\''));
            let inner = inner.filter(|inner| !inner.contains('\0'));
            inner
                .map(|inner| inner.replace("''", "'"))
                .ok_or_else(wrong)
        }
        Type::Integer => text
            .parse::<i32>()
            .map(|one| one.to_string())
            .map_err(|_| wrong()),
        _ => text
            .parse::<Uuid>()
            .map(|id| id.to_string())
            .map_err(|_| wrong()),
    };
    if let [only] = table.key() {
        let text = text
            .strip_prefix(&format!("{}=", only.name))
            .unwrap_or(text);
        return Ok(vec![value(only.kind, text)?]);
    }
    let given: HashMap<_, _> = text
        .split(',')
        .filter_map(|one| one.split_once('='))
        .collect();
    let values = table.key().iter().map(|column| {
        let text = given.get(column.name.as_str()).ok_or_else(wrong)?;
        value(column.kind, text)
    });
    values.collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tables::sample;

    #[test]
    fn a_path_leads_to_rows_or_to_one() {
        let all = Place::read("account").unwrap();
        assert_eq!((all.table, all.what), ("account", What::All));
        assert_eq!(Place::read("account/$count").unwrap().what, What::Count);
        assert_eq!(Place::read("account(x)").unwrap().what, What::One("x"));
        assert!(Place::read("account(x)/name").is_err() && Place::read("$batch").is_err());
    }

    #[test]
    fn a_key_has_or_not_the_name_of_its_column() {
        let id = "0190e5a0-0000-7000-8000-000000000000";
        for text in [id.to_owned(), format!("id={id}")] {
            assert_eq!(key_of(&sample(), &text).unwrap(), [id]);
        }
        assert!(key_of(&sample(), "1 OR true").is_err());
    }

    #[test]
    fn the_next_page_keeps_what_was_asked() {
        let asked = parameters("$filter=name+eq+'a%26b'&$top=10&$skip=2&x=%C3%A9").unwrap();
        assert_eq!(asked[0].1, "name eq 'a&b'");
        let next = next("https://a/data", "account", &asked, Some(4), "tok");
        let expected = "https://a/data/account?$filter=name%20eq%20%27a%26b%27&x=%C3%A9\
                        &$top=4&$skiptoken=tok";
        assert_eq!(next, expected);
    }

    #[test]
    fn a_row_alone_starts_with_its_context() {
        assert_eq!(
            with_first("{\"id\":1}", "@c", "d"),
            "{\"@c\":\"d\",\"id\":1}"
        );
    }
}
