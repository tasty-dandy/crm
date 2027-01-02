//! The data for reports, sent to Snowflake: when, what, and what happens when it goes wrong.

use std::collections::{BTreeMap, HashSet};
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::to_bytes;
use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use crm_feed::send_to_snowflake;
use crm_kernel::Db;
use crm_kernel::auth::{Oidc, OidcConfig};
use rsa::pkcs1v15::{Signature, VerifyingKey};
use rsa::pkcs8::DecodePublicKey;
use rsa::sha2::{Digest, Sha256};
use rsa::signature::Verifier;
use rsa::{RsaPublicKey, pkcs1v15};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::api_keys::{key_for_now, profile};
use crate::common::{Client, app_with, as_tenant, db, secret_key};
use crate::copies::{company, reason};
use crate::feed::expose;

const LINK: &str = "/feed/snowflake";
const TRY: &str = "/feed/snowflake/try";
const SEND: &str = "/feed/snowflake/send";

/// Stands in for Snowflake, on this machine: it only knows the few statements of the CRM.
#[derive(Clone, Default)]
struct Snowflake(Arc<Mutex<Inside>>);

#[derive(Default)]
struct Inside {
    /// Given by its administrator.
    key: String,
    tables: BTreeMap<String, Vec<Value>>,
    done: Vec<String>,
    /// The requests that went well: none is done twice.
    seen: HashSet<String>,
    /// Statements that go on for a while, until someone looks.
    slow: Option<String>,
    /// It fails as soon as a statement has this.
    refuses: Option<&'static str>,
    /// How many times it has too much to do.
    busy: usize,
    /// It does what it is asked, and the answer is lost.
    loses: bool,
}

const HANDLE: &str = "01b2c3d4-0000-0000-0000-000000000001";

/// Who it is, as the signed text has it. `None` if the key is another.
fn known(inside: &Inside, token: &str) -> Option<Value> {
    let mut parts = token.split('.');
    let mut part = || parts.next().unwrap();
    let (header, claims, signature) = (part(), part(), part());
    let der = STANDARD.decode(&inside.key).ok()?;
    let key = VerifyingKey::<Sha256>::new(RsaPublicKey::from_public_key_der(&der).ok()?);
    let signature = URL_SAFE_NO_PAD.decode(signature).unwrap();
    let signature: Signature = pkcs1v15::Signature::try_from(signature.as_slice()).unwrap();
    let text = format!("{header}.{claims}");
    key.verify(text.as_bytes(), &signature).ok()?;
    let claims: Value = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(claims).unwrap()).unwrap();
    let print = STANDARD.encode(Sha256::digest(&der));
    assert_eq!(claims["sub"], "NEAR.CRM_SENDER");
    assert_eq!(claims["iss"], format!("NEAR.CRM_SENDER.SHA256:{print}"));
    Some(claims)
}

/// What is between the first quotes after `start`.
fn named(statement: &str, start: &str) -> Option<String> {
    let rest = statement.strip_prefix(start)?;
    Some(rest.split('"').next().unwrap().to_owned())
}

fn did(inside: &mut Inside, statement: &str, data: Option<&str>) {
    if let Some(name) = named(statement, "CREATE OR REPLACE TRANSIENT TABLE \"") {
        let from = statement.split(" FROM \"").nth(1);
        let rows = from.map(|from| inside.tables[from.trim_end_matches('"')].clone());
        inside.tables.insert(name, rows.unwrap_or_default());
    } else if let Some(name) = named(statement, "CREATE TRANSIENT TABLE IF NOT EXISTS \"") {
        inside.tables.entry(name).or_default();
    } else if let Some(name) = named(statement, "INSERT INTO \"") {
        let rows: Vec<Value> = serde_json::from_str(data.unwrap()).unwrap();
        inside.tables.get_mut(&name).unwrap().extend(rows);
    } else if let Some(name) = named(statement, "DROP TABLE IF EXISTS \"") {
        inside.tables.remove(&name);
    } else {
        panic!("{statement}");
    }
    inside.done.push(statement.to_owned());
}

async fn answer(State(snowflake): State<Snowflake>, request: Request) -> Response {
    let (parts, body) = request.into_parts();
    let body = to_bytes(body, usize::MAX).await.unwrap();
    let mut inside = snowflake.0.lock().unwrap();
    let token = parts.headers["authorization"].to_str().unwrap();
    if known(&inside, token.strip_prefix("Bearer ").unwrap()).is_none() {
        let said = json!({ "code": "390144", "message": "JWT token is invalid." });
        return (StatusCode::UNAUTHORIZED, said.to_string()).into_response();
    }
    if parts.method == "GET" {
        assert!(parts.uri.path().ends_with(HANDLE));
        return match inside.slow.take() {
            Some(_) => (
                StatusCode::ACCEPTED,
                json!({ "statementHandle": HANDLE }).to_string(),
            ),
            None => (StatusCode::OK, "{}".to_owned()),
        }
        .into_response();
    }
    if inside.busy > 0 {
        inside.busy -= 1;
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    }
    let asked: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(asked["role"], "CRM_SENDER");
    assert_eq!(
        (&asked["database"], &asked["schema"]),
        (&json!("CRM"), &json!("DATA"))
    );
    let statement = asked["statement"].as_str().unwrap();
    if inside.refuses.is_some_and(|one| statement.contains(one)) {
        let said = json!({ "code": "003001", "message": "Insufficient\n privileges" });
        return (StatusCode::UNPROCESSABLE_ENTITY, said.to_string()).into_response();
    }
    let query = parts.uri.query().unwrap();
    let id = query.split('&').next().unwrap().to_owned();
    assert!(!inside.seen.contains(&id) || query.ends_with("&retry=true"));
    if inside.seen.insert(id) {
        did(
            &mut inside,
            statement,
            asked["bindings"]["1"]["value"].as_str(),
        );
    }
    if std::mem::take(&mut inside.loses) {
        return StatusCode::BAD_GATEWAY.into_response();
    }
    if inside
        .slow
        .as_ref()
        .is_some_and(|one| statement.contains(one.as_str()))
    {
        let said = json!({ "code": "333334", "statementHandle": HANDLE }).to_string();
        return (StatusCode::ACCEPTED, said).into_response();
    }
    "{}".into_response()
}

fn oidc() -> Oidc {
    Oidc::new(OidcConfig {
        public_url: "https://crm.example.com".to_owned(),
        secret_key: secret_key(),
        allow_private_network: true,
    })
    .unwrap()
}

struct Site {
    pool: PgPool,
    db: Db,
    ada: Client,
    snowflake: Snowflake,
    address: String,
}

impl Site {
    async fn start(pool: &PgPool) -> Self {
        let db = db(pool).await;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let snowflake = Snowflake::default();
        let site = Router::new().fallback(answer).with_state(snowflake.clone());
        tokio::spawn(async move { axum::serve(listener, site).await });
        let mut ada = Client {
            app: app_with(&db, oidc()),
            token: String::new(),
            tenant: None,
        };
        let account = json!({ "name": "Ada", "email": "ada@example.com",
                              "password": "a long enough password" });
        let session = ada.ok("POST", "/auth/setup", account).await;
        ada.token = session["token"].as_str().unwrap().to_owned();
        let profile = ada.create_tenant(json!({ "name": "Norélia" })).await;
        ada.tenant = Some(profile["tenants"][0]["id"].as_str().unwrap().to_owned());
        Self {
            pool: pool.clone(),
            db,
            ada,
            snowflake,
            address,
        }
    }

    fn input(&self) -> Value {
        json!({ "place": { "account": self.address, "username": "crm_sender",
                           "role": "CRM_SENDER", "warehouse": "CRM_SENDER",
                           "database": "CRM", "schema": "DATA" },
                "hour": 3, "timezone": "Europe/Paris" })
    }

    async fn shown(&self) -> Value {
        self.ada.ok("GET", LINK, Value::Null).await
    }

    /// Its administrator runs the script.
    async fn let_in(&self) {
        let shown = self.shown().await;
        let script = shown["link"]["script"].as_str().unwrap();
        let key = script.split("RSA_PUBLIC_KEY = '").nth(1).unwrap();
        self.inside().key = key.split('\'').next().unwrap().to_owned();
    }

    fn inside(&self) -> std::sync::MutexGuard<'_, Inside> {
        self.snowflake.0.lock().unwrap()
    }

    async fn linked(&self) {
        self.ada.ok("PUT", LINK, self.input()).await;
        self.let_in().await;
        self.ada.ok("POST", TRY, Value::Null).await;
    }

    /// Changes how it stands, as time does.
    async fn goes_by(&self, change: &str) {
        let mut tx = self.pool.begin().await.unwrap();
        let tenant = "SELECT set_config('app.tenant_id', $1, true)";
        let tenant = sqlx::query(tenant).bind(self.ada.tenant.as_ref().unwrap());
        tenant.execute(&mut *tx).await.unwrap();
        let change = format!("UPDATE system.snowflake_states SET {change}");
        let change = sqlx::query(sqlx::AssertSqlSafe(change));
        assert_eq!(change.execute(&mut *tx).await.unwrap().rows_affected(), 1);
        tx.commit().await.unwrap();
    }

    async fn a_day_goes_by(&self) {
        let back =
            ["ready_at", "tried_at", "sent_at"].map(|at| format!("{at} = {at} - interval '1 day'"));
        self.goes_by(&back.join(", ")).await;
    }

    async fn night(&self) {
        send_to_snowflake(&self.db, &oidc().caller()).await.unwrap();
    }

    fn rows(&self, table: &str) -> Vec<Value> {
        self.inside().tables[table].clone()
    }

    fn tables(&self) -> Vec<String> {
        self.inside().tables.keys().cloned().collect()
    }
}

#[sqlx::test(migrations = false)]
async fn the_data_go_each_night_once_a_try_went_well(pool: PgPool) {
    let site = Site::start(&pool).await;
    let shown = site.shown().await;
    assert_eq!(
        (&shown["link"], &shown["save"]["off"]),
        (&Value::Null, &Value::Null)
    );
    assert_eq!(shown["try_it"]["off"]["reason"], "snowflake_not_linked");
    assert_eq!(site.ada.status("POST", TRY, Value::Null).await, 404);

    site.ada.ok("PUT", LINK, site.input()).await;
    let shown = site.shown().await;
    assert_eq!(shown["link"]["place"]["username"], "CRM_SENDER");
    assert_eq!(
        (&shown["link"]["ready"], &shown["link"]["sent"]),
        (&json!(false), &Value::Null)
    );
    assert_eq!(shown["send"]["off"]["reason"], "snowflake_not_tried");
    assert_eq!(site.ada.status("POST", SEND, Value::Null).await, 409);
    // Nobody ran the script yet.
    let (status, refused) = site.ada.send("POST", TRY, Value::Null).await;
    assert_eq!(status, 409);
    assert_eq!(refused["error"]["reason"], "snowflake_closed", "{refused}");
    assert_eq!(refused["error"]["message"], "JWT token is invalid.");
    site.a_day_goes_by().await;
    site.night().await;

    site.let_in().await;
    site.ada.ok("POST", TRY, Value::Null).await;
    assert_eq!(site.tables(), Vec::<String>::new());
    site.inside().done.clear();

    let rivages = site.ada.create("Rivages", None).await;
    let account =
        json!({ "name": "L'« Étoile » \"\\", "status": "customer", "parent_id": rivages });
    site.ada.ok("POST", "/accounts", account).await;
    expose(&site.ada, &[("account", &[])]).await;
    // It waits for the night.
    site.night().await;
    assert_eq!(site.inside().done.len(), 0);
    site.a_day_goes_by().await;
    site.night().await;
    let accounts = site.rows("ACCOUNT");
    let names: Vec<_> = accounts.iter().map(|row| row["name"].clone()).collect();
    assert_eq!(names, ["Rivages", "L'« Étoile » \"\\"]);
    assert_eq!(accounts[1]["parent_id"], rivages);
    assert!(site.tables().contains(&"ACCOUNT__ADDRESSES".to_owned()));
    assert!(site.tables().iter().all(|name| !name.starts_with('~')));
    let link = &site.shown().await["link"];
    assert_eq!(link["sent"]["tables"], site.tables().len());
    assert!(link["sent"]["rows"].as_u64().unwrap() >= 2);
    assert_eq!(
        (&link["failure"], &link["sending"]),
        (&Value::Null, &json!(false))
    );
    // Whoever may read there still can: a new table takes the rights given beforehand, and the
    // next ones copy them.
    let prepared = "CREATE TRANSIENT TABLE IF NOT EXISTS \"ACCOUNT\"";
    assert!(
        site.inside()
            .done
            .iter()
            .any(|one| one.starts_with(prepared))
    );
    let replaced = "CREATE OR REPLACE TRANSIENT TABLE \"ACCOUNT\" COPY GRANTS";
    assert!(
        site.inside()
            .done
            .iter()
            .any(|one| one.starts_with(replaced))
    );

    // Once a night.
    let count = site.inside().done.len();
    site.night().await;
    assert_eq!(site.inside().done.len(), count);

    // What is not exposed any more is taken away.
    expose(&site.ada, &[("contact", &[])]).await;
    site.a_day_goes_by().await;
    site.night().await;
    let tables = site.tables();
    assert!(tables.contains(&"CONTACT".to_owned()) && !tables.contains(&"ACCOUNT".to_owned()));

    // And nothing goes once it is stopped. What is there stays.
    site.ada.ok("DELETE", LINK, Value::Null).await;
    assert_eq!(site.shown().await["link"], Value::Null);
    site.night().await;
    assert_eq!(site.tables(), tables);
}

#[sqlx::test(migrations = false)]
async fn what_goes_wrong_is_told_and_tried_again(pool: PgPool) {
    let site = Site::start(&pool).await;
    site.linked().await;
    site.ada.create("Rivages", None).await;
    expose(&site.ada, &[("account", &[])]).await;
    site.a_day_goes_by().await;
    site.night().await;
    assert_eq!(site.rows("ACCOUNT").len(), 1);

    // Half-way: what was there is still whole.
    site.ada.create("Morel", None).await;
    site.inside().refuses = Some("TABLE \"ACCOUNT\"");
    site.a_day_goes_by().await;
    site.night().await;
    assert_eq!(site.rows("ACCOUNT").len(), 1);
    assert!(site.tables().iter().all(|name| !name.starts_with('~')));
    let link = &site.shown().await["link"];
    let why = json!({ "reason": "snowflake_refuses", "code": "003001",
                      "message": "Insufficient privileges" });
    assert_eq!(link["failure"]["why"], why);
    assert!(link["sent"]["rows"].as_u64().unwrap() >= 1);

    // An hour later, not before.
    site.inside().refuses = None;
    site.night().await;
    assert_eq!(site.rows("ACCOUNT").len(), 1);
    site.goes_by("tried_at = tried_at - interval '2 hours'")
        .await;
    {
        // Each of these is waited for, or asked again, and nothing goes twice.
        let mut inside = site.inside();
        (inside.busy, inside.loses) = (1, true);
        inside.slow = Some("INSERT".to_owned());
    }
    site.night().await;
    assert_eq!(site.rows("ACCOUNT").len(), 2);
    assert!(site.inside().slow.is_none());
    assert_eq!(site.shown().await["link"]["failure"], Value::Null);
}

#[sqlx::test(migrations = false)]
async fn someone_who_does_not_wait_has_them_sent_at_once(pool: PgPool) {
    let site = Site::start(&pool).await;
    site.linked().await;
    site.ada.create("Rivages", None).await;
    expose(&site.ada, &[("account", &[])]).await;
    site.ada.ok("POST", SEND, Value::Null).await;
    for _ in 0..200 {
        if site.shown().await["link"]["sending"] == false {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert_eq!(site.rows("ACCOUNT").len(), 1);

    // Somewhere else is tried first, and nothing is taken away from where it was.
    let mut input = site.input();
    input["place"]["warehouse"] = json!("other");
    site.ada.ok("PUT", LINK, input.clone()).await;
    assert_eq!(site.shown().await["link"]["ready"], false);
    assert_eq!(site.ada.status("POST", SEND, Value::Null).await, 409);
    // Another hour changes nothing of it.
    site.ada.ok("POST", TRY, Value::Null).await;
    input["hour"] = json!(5);
    site.ada.ok("PUT", LINK, input).await;
    assert_eq!(site.shown().await["link"]["ready"], true);
}

#[sqlx::test(migrations = false)]
async fn only_an_administrator_of_a_production_links_it(pool: PgPool) {
    let site = Site::start(&pool).await;
    let wrong = async |field: &str, value: &str| {
        let mut input = site.input();
        input["place"][field] = json!(value);
        let (status, refused) = site.ada.send("PUT", LINK, input).await;
        assert_eq!(status, 422, "{refused}");
        assert_eq!(refused["error"]["field"], field);
        refused["error"]["reason"].as_str().unwrap().to_owned()
    };
    assert_eq!(
        wrong("account", "https://evil.com").await,
        "snowflake_account_format"
    );
    assert_eq!(wrong("account", " ").await, "required");
    for name in ["a b", "x; DROP", "1a", "é", "a\"b"] {
        assert_eq!(wrong("role", name).await, "snowflake_name_format");
    }
    let mut late = site.input();
    late["hour"] = json!(24);
    assert_eq!(site.ada.status("PUT", LINK, late).await, 422);

    site.linked().await;
    // The secret key is nowhere to be read.
    let shown = site.shown().await;
    assert!(!shown.to_string().contains("private"));
    let kept: Vec<u8> = {
        let mut tx = site.pool.begin().await.unwrap();
        let tenant = "SELECT set_config('app.tenant_id', $1, true)";
        let tenant = sqlx::query(tenant).bind(site.ada.tenant.as_ref().unwrap());
        tenant.execute(&mut *tx).await.unwrap();
        let key = sqlx::query_scalar("SELECT private_key FROM system.snowflake_keys");
        key.fetch_one(&mut *tx).await.unwrap()
    };
    // The start of any such key, once written as text.
    assert!(!String::from_utf8_lossy(&kept).contains("MII"));

    // A program does not decide where the data go.
    let all = profile(&site.ada, "Reading", &["accounts.read"]).await;
    let (program, _) = key_for_now(&site.ada, "Robot", &all).await;
    let refused = program.send("PUT", LINK, site.input()).await;
    assert_eq!(refused.0, StatusCode::FORBIDDEN, "{}", refused.1);

    // The history tells it, without any key.
    let mut tx = as_tenant(
        &site.pool,
        site.ada.tenant.as_ref().unwrap().parse().unwrap(),
    )
    .await;
    let events: i64 =
        sqlx::query_scalar("SELECT count(*) FROM system.events WHERE kind = 'snowflake.linked'")
            .fetch_one(&mut *tx)
            .await
            .unwrap();
    assert_eq!(events, 1);
}

#[sqlx::test(migrations = false)]
async fn a_copy_sends_nothing(pool: PgPool) {
    let db = db(&pool).await;
    let company = company(&db).await;
    let main = company.main.clone();
    company.link().await;
    company.give(json!([main]), 1).await;
    let copy = company.copy(company.input("Recette")).await;
    let recette = company.within(&copy);
    let shown = recette.ok("GET", LINK, Value::Null).await;
    assert_eq!(shown["save"]["off"]["reason"], "copy_refuses");
    let place = json!({ "account": "myorg-myaccount", "username": "crm", "role": "crm",
                        "warehouse": "crm", "database": "crm", "schema": "data" });
    let input = json!({ "place": place, "hour": 3, "timezone": "Europe/Paris" });
    let refused = recette.send("PUT", LINK, input.clone()).await;
    assert_eq!(reason(&refused), (409, "copy_refuses"));
    company.client.ok("PUT", LINK, input).await;
    assert_eq!(
        recette.ok("GET", LINK, Value::Null).await["link"],
        Value::Null
    );
}
