//! The outside services that a tenant describes in a module: how they are set, who
//! calls them, what leaves the CRM, and where their keys are.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::body::Bytes;
use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use crm_kernel::auth::{Oidc, OidcConfig};
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgConnection, PgPool};

use crate::backups::{BACKUPS, go_back, join_as, put};
use crate::batches::{CLOSE, lines, norelia, open};
use crate::common::{Client, app_with, as_tenant, db, inside, secret_key};
use crate::copies::Company;
use crate::modules::{MODULES, change, module, refusal, why};
use crate::objects::{add, field, object, schema_of};
use crate::service_base::{ask, calling};
use crate::updates::{ended, update_of};

const SERVICES: &str = "/services";
const FIND: &str = "m_postal:find_address";
const FILL: &str = "/services/fills/accounts.addresses";
pub const KEY: &str = "s3cret-of-the-site";

/// What a site received: the method, the address, the headers and the body.
pub type Received = (String, String, String, String);

#[derive(Clone, Copy)]
pub enum Trouble {
    /// Longer than the CRM waits.
    Silent,
    Refuses(StatusCode),
}

/// An outside site, on this machine.
#[derive(Clone)]
pub struct Site {
    pub url: String,
    pub received: Arc<Mutex<Vec<Received>>>,
    /// « Envoyer un SMS » answers this instead, until it is taken away.
    pub trouble: Arc<Mutex<Option<Trouble>>>,
    /// Looks at the transactions left open while it answers.
    pool: PgPool,
    pub waiting: Arc<Mutex<i64>>,
}

impl Site {
    pub async fn start(pool: &PgPool) -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let site = Self {
            url: format!("http://{}", listener.local_addr().unwrap()),
            received: Arc::default(),
            trouble: Arc::default(),
            pool: pool.clone(),
            waiting: Arc::default(),
        };
        let app = Router::new().fallback(answer).with_state(site.clone());
        tokio::spawn(async move { axum::serve(listener, app).await });
        site
    }

    pub fn calls(&self) -> usize {
        self.received.lock().unwrap().len()
    }

    /// What it can be asked, as « Site » in this module. `server`: where the calls go.
    pub async fn contract(&self, client: &Client, module: &str, name: &str, server: &str) {
        let url = format!("{}/api.json?server={server}", self.url);
        let path = "/services/contracts";
        let read = json!({ "url": url });
        let read = client.ok("POST", &format!("{path}/read"), read).await;
        let input = json!({ "module": module, "name": name, "category": null, "url": read["url"],
                            "site": read["sites"][0], "files": read["files"] });
        client.ok("POST", path, input).await;
    }

    fn last(&self) -> Received {
        self.received.lock().unwrap().last().unwrap().clone()
    }
}

/// The transactions that stay open as long as the site doesn't answer. One that was
/// just given up is closed a moment later, by its connection.
async fn left_open(pool: &PgPool) -> i64 {
    let mut open = 0;
    for _ in 0..100 {
        // Those of this test only: its databases have the name of its own one.
        open = sqlx::query_scalar(
            "SELECT count(*) FROM pg_stat_activity
             WHERE state LIKE 'idle in transaction%' AND (datname = current_database()
                 OR datname IN (SELECT database_name FROM system.tenants))",
        )
        .fetch_one(pool)
        .await
        .unwrap();
        if open == 0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    open
}

/// What the site tells of itself, in OpenAPI.
fn described(server: &str) -> Value {
    let text = json!({ "type": "string" });
    let found = json!({ "type": "object", "properties": { "features": { "type": "array",
        "items": { "type": "object", "properties": { "street": text, "city": text,
                   "postcode": { "type": ["string", "integer"] } } } } } });
    let page = |secured: bool, required: bool| {
        let parameter = json!({ "name": "q", "in": "query", "required": required, "schema": text });
        let security = if secured {
            json!([{ "key": [] }])
        } else {
            json!([])
        };
        json!({ "summary": "Chercher", "parameters": [parameter], "security": security,
                "responses": { "200": { "description": "Trouvé",
                    "content": { "application/json": { "schema": found } } } } })
    };
    let post = |media: &str, schema: Value, security: Value| {
        json!({ "post": { "summary": "Envoyer", "security": security,
            "requestBody": { "required": true, "content": { media: { "schema": schema } } },
            "responses": { "200": { "description": "Parti", "content": { "application/json": {
                "schema": { "type": "object", "properties": {
                    "id": { "type": "string", "examples": ["example-1"] } } } } } } } } })
    };
    let message = json!({ "type": "object", "required": ["to", "text"],
                          "properties": { "to": text, "text": text } });
    let typed = json!({ "type": "object", "required": ["phone"], "properties": {
        "phone": text, "count": { "type": ["number", "string", "null"] },
        "day": { "type": ["string", "null"] } } });
    let mut paths = json!({
        "/strict": { "get": page(false, true) },
        "/private": { "get": page(true, false) },
        "/echo": { "get": page(true, false) },
        "/sms": post("application/json", message, json!([{ "key": [] }])),
        "/typed": post("application/json", typed, json!([])),
        "/upload": post("multipart/form-data", json!({ "type": "object" }), json!([])),
        "/badge": post("application/json", json!({}), json!([{ "badge": [] }])),
        "/cities/{city}": { "get": { "parameters": [{ "name": "city", "in": "path",
            "required": true, "schema": text }], "responses": { "200": { "description": "x" } } } },
    });
    for open in [
        "/search", "/large", "/page", "/other", "/moved", "/broken", "/closed", "/slow",
    ] {
        paths[open] = json!({ "get": page(false, false) });
    }
    json!({ "openapi": "3.1.0", "info": { "title": "Site", "version": "1" },
            "servers": [{ "url": server }], "paths": paths,
            "components": { "securitySchemes": { "key": { "type": "http", "scheme": "bearer" },
                                                 "badge": { "type": "mutualTLS" } } } })
}

async fn answer(State(site): State<Site>, request: Request) -> Response {
    let (parts, body) = request.into_parts();
    if parts.uri.path() == "/api.json" {
        let server = parts.uri.query().unwrap().strip_prefix("server=");
        return axum::Json(described(server.unwrap())).into_response();
    }
    let body: Bytes = axum::body::to_bytes(body, usize::MAX).await.unwrap();
    let headers = format!("{:?}", parts.headers);
    let received = (
        parts.method.to_string(),
        parts.uri.to_string(),
        headers.clone(),
        String::from_utf8(body.to_vec()).unwrap(),
    );
    site.received.lock().unwrap().push(received);
    *site.waiting.lock().unwrap() += left_open(&site.pool).await;
    let found = json!({ "query": "12 quai", "features": [
        { "street": "12 quai des Belges", "postcode": 13001, "city": "Marseille", "geo": { "lat": 43.29 } },
        { "street": "12 quai du Port", "postcode": "13002", "city": "Marseille" },
    ] });
    let trouble = *site.trouble.lock().unwrap();
    match (trouble, parts.uri.path()) {
        (Some(Trouble::Refuses(status)), "/sms") => return status.into_response(),
        (Some(Trouble::Silent), "/sms") => tokio::time::sleep(Duration::from_secs(8)).await,
        _ => {}
    }
    match parts.uri.path() {
        "/private" if !headers.contains(KEY) => StatusCode::UNAUTHORIZED.into_response(),
        "/closed" => StatusCode::UNAUTHORIZED.into_response(),
        "/slow" => {
            tokio::time::sleep(Duration::from_secs(8)).await;
            axum::Json(found).into_response()
        }
        "/large" => format!("[\"{}\"]", "a".repeat(600_000)).into_response(),
        "/page" => "<html>Hello</html>".into_response(),
        "/other" => axum::Json(json!({ "features": [{ "name": "x" }] })).into_response(),
        "/moved" => (StatusCode::FOUND, [("location", "/search")]).into_response(),
        "/broken" => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        "/echo" => axum::Json(json!({ "features": [{ "street": headers, "city": "Lyon" }] }))
            .into_response(),
        "/sms" => axum::Json(json!({ "id": "sent-1" })).into_response(),
        _ => axum::Json(found).into_response(),
    }
}

fn labels(name: &str) -> Value {
    json!({ "fr": name })
}

const KEEP: &str = r#"[ { "$source": $.features, "street": $.street,
    "postcode": $.postcode, "city": $.city } ]"#;

/// « Trouver une adresse », on a page of this site.
fn find(page: &str) -> Value {
    json!({ "module": "postal", "key": "find_address", "labels": labels("Trouver une adresse"),
            "definition": {
        "type": "open_api", "effect": "reads", "contract": "m_postal:site",
        "method": format!("GET {page}"), "object": null,
        "inputs": [{ "key": "text", "labels": labels("Texte cherché") }],
        "parameters": r#"{ "q": $.text }"#, "body": "", "keep": KEEP,
    } })
}

pub fn sms() -> Value {
    json!({ "module": "postal", "key": "send_sms", "labels": labels("Envoyer un SMS"),
            "definition": {
        "type": "open_api", "effect": "changes", "contract": "m_postal:site",
        "method": "POST /sms", "object": null,
        "inputs": [{ "key": "number", "labels": labels("Numéro") },
                   { "key": "message", "labels": labels("Message") }],
        "parameters": "", "body": r#"{ "to": $.number, "text": $.message }"#,
        "keep": r#"{ "id": $.id }"#,
    } })
}

/// The same with some of its definition changed.
fn with(service: &Value, changes: Value) -> Value {
    let mut service = service.clone();
    for (key, value) in changes.as_object().unwrap() {
        service["definition"][key] = value.clone();
    }
    service
}

fn at(service: &Value) -> String {
    format!("{SERVICES}/{}", service["id"].as_str().unwrap())
}

fn version(service: &Value) -> String {
    format!(
        "{}?version={}",
        at(service),
        service["version"].as_str().unwrap()
    )
}

fn plugged() -> Value {
    json!({ "service": FIND, "fields": [
        { "output": "street", "field": "line1" },
        { "output": "postcode", "field": "postal_code" },
        { "output": "city", "field": "city" } ] })
}

/// Asks a service for good.
fn really(inputs: &Value) -> Value {
    json!({ "inputs": inputs, "call": true })
}

async fn listed(client: &Client) -> Value {
    client.ok("GET", SERVICES, Value::Null).await["services"].clone()
}

fn draft(service: &Value, more: Value) -> Value {
    let mut draft = json!({ "module": service["module"], "definition": service["definition"],
                            "asked": really(&json!({ "text": "12 quai" })) });
    for (key, value) in more.as_object().unwrap() {
        draft[key] = value.clone();
    }
    draft
}

/// Norelia, with a copy that has a module and an open batch, and a site.
async fn ready(pool: &PgPool, db: &crm_kernel::Db) -> (Company, Value, Client, Site) {
    ready_in(pool, norelia(db).await).await
}

async fn ready_in(pool: &PgPool, norelia: Company) -> (Company, Value, Client, Site) {
    let copy = norelia.copy(norelia.input("Recette")).await;
    let recette = norelia.within(&copy);
    open(&recette).await;
    let made = module("postal", "Adresses postales", &["base"]);
    recette.ok("POST", MODULES, made).await;
    let site = Site::start(pool).await;
    site.contract(&recette, "postal", "Site", &site.url).await;
    (norelia, copy, recette, site)
}

async fn close(client: &Client, name: &str) -> i64 {
    let made = client.ok("POST", CLOSE, json!({ "name": name })).await;
    made["number"].as_i64().unwrap()
}

/// Puts a version in the production with all that it asks for, and these keys.
pub async fn deliver(claire: &Client, copy: &Value, version: i64, keys: Value) {
    let update = update_of(copy);
    let shown = claire.ok("GET", &update, Value::Null).await;
    let code = shown["code"].as_array().unwrap().iter();
    let accepted: serde_json::Map<_, _> = code
        .map(|one| {
            (
                one["id"].as_str().unwrap().to_owned(),
                one["fingerprint"].clone(),
            )
        })
        .collect();
    let input = json!({ "version": version, "choices": {}, "accepted": accepted, "keys": keys });
    claire.ok("POST", &update, input).await;
    let shown = ended(claire).await;
    assert_eq!(shown["update"]["failure"], Value::Null, "{shown}");
}

async fn search(client: &Client, text: &str) -> (StatusCode, Value) {
    let path = format!("{FILL}/search");
    client.send("POST", &path, json!({ "text": text })).await
}

#[sqlx::test(migrations = false)]
async fn whoever_makes_modules_sets_services(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, _, recette, site) = ready(&pool, &db).await;
    let input = find("/search");

    // Only with the right to make modules, and only in a copy that is being changed.
    let role = json!({ "name": "Vente", "permissions": ["accounts.write"] });
    let role = recette.ok("POST", "/roles", role).await;
    let hugo = join_as(&recette, "hugo", &role["id"]).await;
    let answer = hugo.send("POST", SERVICES, input.clone()).await;
    assert_eq!(answer.0, 403, "{}", answer.1);
    assert_eq!(hugo.get(SERVICES).await.0, 403);
    let answer = norelia.client.send("POST", SERVICES, input.clone()).await;
    assert_eq!(answer.0, 409, "{}", answer.1);

    let made = recette.ok("POST", SERVICES, input.clone()).await;
    assert_eq!(made["key"], "find_address");
    assert_eq!(
        (&made["has_key"], &made["stopped"]),
        (&json!(true), &json!(false))
    );
    assert_eq!(made["used_by"], json!([]));
    let all = listed(&recette).await;
    assert_eq!(all.as_array().unwrap().len(), 1);
    let answer = recette.send("POST", SERVICES, input.clone()).await;
    assert_eq!(why(&answer), refusal(409, "key", "service_key_taken"));

    // Another module has a contract too, and this one does not need it.
    let other = module("claims", "Réclamations", &["base"]);
    recette.ok("POST", MODULES, other).await;
    site.contract(&recette, "claims", "Site", &site.url).await;
    let twice = json!({ "key": "text", "labels": labels("Autre") });
    let named = |key: &str| json!({ "key": key, "labels": labels("Nom") });
    for (changes, field, reason) in [
        (json!({ "contract": "" }), "contract", "required"),
        (
            json!({ "contract": "m_postal:none" }),
            "contract",
            "external_contract_unknown",
        ),
        (
            json!({ "contract": "m_claims:site" }),
            "contract",
            "part_out_of_reach",
        ),
        (json!({ "method": "" }), "method", "required"),
        (
            json!({ "method": "GET /none" }),
            "method",
            "external_method_unknown",
        ),
        (
            json!({ "method": "POST /upload" }),
            "method",
            "body_not_written",
        ),
        (
            json!({ "method": "POST /badge" }),
            "method",
            "access_not_known",
        ),
        (
            json!({ "object": "m_postal:none" }),
            "object",
            "unknown_object",
        ),
        (
            json!({ "object": "account", "inputs": [named("name")] }),
            "inputs[0].key",
            "input_taken",
        ),
        (
            json!({ "inputs": [named("record")] }),
            "inputs[0].key",
            "part_key_twice",
        ),
        (
            json!({ "inputs": [input["definition"]["inputs"][0], twice] }),
            "inputs[1].key",
            "part_key_twice",
        ),
        (
            json!({ "method": "GET /strict", "parameters": "" }),
            "parameters",
            "required",
        ),
        (
            json!({ "method": "POST /sms", "body": " " }),
            "body",
            "required",
        ),
        (json!({ "keep": "" }), "keep", "required"),
        (
            json!({ "keep": "{ \"a\": " }),
            "keep",
            "service_script_wrong",
        ),
        (
            json!({ "parameters": r#"{ "q": record("invoice", $.text) }"# }),
            "parameters",
            "script_object_unknown",
        ),
    ] {
        let mut wrong = with(&input, changes.clone());
        wrong["key"] = json!("other");
        let answer = recette.send("POST", SERVICES, wrong).await;
        let field = format!("definition.{field}");
        assert_eq!(why(&answer), refusal(422, &field, reason), "{changes}");
    }
    let mut wrong = with(
        &input,
        json!({ "parameters": "{ \"q\": $.text\n  \"b\": 1 }" }),
    );
    wrong["key"] = json!("other");
    let answer = recette.send("POST", SERVICES, wrong).await;
    assert_eq!(answer.1["error"]["line"], 2, "{}", answer.1);
    assert!(answer.1["error"]["column"].is_number(), "{}", answer.1);
    assert_eq!(site.calls(), 0);
}

#[sqlx::test(migrations = false)]
async fn a_service_is_tried_before_it_is_saved(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette, site) = ready(&pool, &db).await;
    let attempt = async |service: &Value, more: Value| {
        let path = format!("{SERVICES}/try");
        recette.ok("POST", &path, draft(service, more)).await
    };

    // Before anything is called: what would leave, and the answer that is announced.
    let look = |inputs: Value| json!({ "asked": { "inputs": inputs, "call": false } });
    let trial = attempt(&find("/search"), look(json!({ "text": "12 quai" }))).await;
    assert_eq!(trial["trouble"], Value::Null);
    let request = json!({ "verb": "GET", "url": format!("{}/search?q=12+quai", site.url),
                          "headers": {}, "body": null });
    assert_eq!(
        (&trial["request"], &trial["example"]),
        (&request, &json!(true))
    );
    assert!(
        trial["answer"]["features"][0]["street"].is_string(),
        "{trial}"
    );
    // What the method expects is not there: nothing would leave, and nothing does.
    let strict = with(
        &find("/strict"),
        json!({ "parameters": r#"{ "query": $.text }"# }),
    );
    for call in [false, true] {
        let asked = json!({ "inputs": { "text": "12" }, "call": call });
        let trial = attempt(&strict, json!({ "asked": asked })).await;
        let faults = json!([{ "field": "q", "wrong": "missing" },
                            { "field": "query", "wrong": "unknown" }]);
        let failure = json!({ "reason": "service_unfit", "faults": faults });
        assert_eq!(trial["trouble"]["failure"], failure, "{trial}");
    }
    // Nor does a script that fails.
    let broken = with(
        &find("/search"),
        json!({ "parameters": r#"{ "q": date($.text, "x") }"# }),
    );
    let trial = attempt(&broken, json!({})).await;
    assert_eq!(
        trial["trouble"]["failure"]["reason"], "service_script",
        "{trial}"
    );
    assert_eq!(trial["trouble"]["failure"]["script"], "parameters");
    assert_eq!(site.calls(), 0);
    // What goes in the address stays in its place.
    let city = with(
        &find("/cities/{city}"),
        json!({ "parameters": r#"{ "city": $.text }"# }),
    );
    let trial = attempt(&city, look(json!({ "text": "a/b?c" }))).await;
    let url = format!("{}/cities/a%2Fb%3Fc", site.url);
    assert_eq!(trial["request"]["url"], url, "{trial}");

    let trial = attempt(&find("/search"), json!({})).await;
    assert_eq!(site.last().1, "/search?q=12+quai");
    let first = json!({ "street": "12 quai des Belges", "postcode": "13001", "city": "Marseille" });
    assert_eq!(trial["results"][0], first);
    assert_eq!(trial["results"].as_array().unwrap().len(), 2);
    assert_eq!(trial["answer"]["query"], "12 quai");
    // The script changes: the same answer is read again, without any call.
    let calls = site.calls();
    let shorter = json!({ "keep": r#"{ "first": $.features[0].city }"# });
    let asked = json!({ "inputs": null, "call": false, "answer": trial["answer"] });
    let again = attempt(&with(&find("/search"), shorter), json!({ "asked": asked })).await;
    assert_eq!(
        again["results"],
        json!([{ "first": "Marseille" }]),
        "{again}"
    );
    assert_eq!(site.calls(), calls);

    // Whatever goes wrong is told, and nothing else of the answer.
    for (page, failure) in [
        ("/large", json!({ "reason": "service_too_large" })),
        ("/page", json!({ "reason": "service_unreadable" })),
        ("/other", json!({ "reason": "service_unreadable" })),
        (
            "/moved",
            json!({ "reason": "service_refuses", "status": 302 }),
        ),
        (
            "/broken",
            json!({ "reason": "service_refuses", "status": 500 }),
        ),
        (
            "/closed",
            json!({ "reason": "service_refuses", "status": 403 }),
        ),
        ("/slow", json!({ "reason": "service_silent" })),
    ] {
        let trial = attempt(&find(page), json!({})).await;
        let why = ["trouble", "unread"].map(|one| trial[one]["failure"].clone());
        assert!(why.contains(&failure), "{page}: {trial}");
        assert_eq!(trial["results"], json!([]), "{page}");
    }
    // The redirection was not followed.
    assert!(!site.last().1.starts_with("/search"));

    // With a key that is typed, and that nobody saved.
    let private = find("/private");
    let trial = attempt(&private, json!({})).await;
    assert_eq!(trial["trouble"]["failure"]["reason"], "service_key_missing");
    let trial = attempt(&private, json!({ "access_key": "wrong" })).await;
    assert_eq!(trial["trouble"]["failure"]["reason"], "service_key_refused");
    let trial = attempt(&private, json!({ "access_key": KEY })).await;
    assert_eq!(trial["results"][0]["city"], "Marseille");
    // No transaction was open while the site answered.
    assert_eq!(*site.waiting.lock().unwrap(), 0);
}

#[sqlx::test(migrations = false)]
async fn only_public_sites_are_called(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette, site) = ready(&pool, &db).await;
    // The program as it is anywhere else than in the tests.
    let config = OidcConfig {
        public_url: "https://crm.example.com".to_owned(),
        secret_key: secret_key(),
        allow_private_network: false,
    };
    let strict = Client {
        app: app_with(&db, Oidc::new(config).unwrap()),
        token: recette.token.clone(),
        tenant: recette.tenant.clone(),
    };
    let addresses = [
        site.url.as_str(),
        "http://api.example.com/",
        "https://127.0.0.1/",
        "https://169.254.169.254/latest",
        "https://[::1]/",
        "https://2130706433/",
        "https://localhost/",
    ];
    // None of them can be chosen: they come from elsewhere.
    let own = inside(&pool, "Recette").await;
    let moved = async |address: &str| {
        let mut tx = own.begin().await.unwrap();
        sqlx::query("ALTER TABLE services.contracts DISABLE TRIGGER USER")
            .execute(&mut *tx)
            .await
            .unwrap();
        sqlx::query("UPDATE services.contracts SET site = $1")
            .bind(address.trim_end_matches('/'))
            .execute(&mut *tx)
            .await
            .unwrap();
        tx.commit().await.unwrap();
    };
    let service = find("/search");
    for address in addresses {
        moved(address).await;
        let expected = refusal(422, "definition.method", "address_not_public");
        let answer = strict.send("POST", SERVICES, service.clone()).await;
        assert_eq!(why(&answer), expected, "{address}");
        let path = format!("{SERVICES}/try");
        let answer = strict.send("POST", &path, draft(&service, json!({}))).await;
        assert_eq!(why(&answer), expected, "{address}");
    }

    // The address is checked at each call, wherever its name leads by then.
    moved(&site.url).await;
    let made = recette.ok("POST", SERVICES, service).await;
    moved("https://localhost").await;
    let path = format!("{}/try", at(&made));
    let trial = strict
        .ok("POST", &path, really(&json!({ "text": "a" })))
        .await;
    assert_eq!(
        trial["trouble"]["failure"]["reason"], "service_not_public",
        "{trial}"
    );
    assert_eq!(site.calls(), 0);
}

/// « Adresses » of an account, filled in with what a service finds.
#[sqlx::test(migrations = false)]
async fn a_table_is_filled_with_what_a_service_finds(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette, site) = ready(&pool, &db).await;
    recette.ok("POST", SERVICES, find("/search")).await;

    let send = async |input: Value| why(&recette.send("PUT", FILL, input).await);
    let one = |output: &str, field: &str| json!({ "service": FIND, "fields": [{ "output": output, "field": field }] });
    for (input, field, reason) in [
        (
            json!({ "service": "m_postal:none", "fields": [] }),
            "service",
            "unknown_service",
        ),
        (
            json!({ "service": FIND, "fields": [] }),
            "fields",
            "required",
        ),
        (one("lat", "city"), "fields.city", "unknown_output"),
        (one("city", "town"), "fields.town", "unknown_property"),
        (
            one("city", "extended.town"),
            "fields.extended.town",
            "unknown_property",
        ),
    ] {
        assert_eq!(send(input).await, refusal(422, field, reason));
    }
    recette.ok("PUT", FILL, plugged()).await;

    // Everyone's screens know it, and nothing of how the service is called.
    let role = json!({ "name": "Vente", "permissions": ["accounts.write"] });
    let role = recette.ok("POST", "/roles", role).await;
    let hugo = join_as(&recette, "hugo", &role["id"]).await;
    let fills = hugo.ok("GET", "/services/fills", Value::Null).await;
    assert_eq!(fills[0]["target"], "accounts.addresses");
    assert_eq!(fills[0]["labels"]["fr"], "Trouver une adresse");
    assert!(!fills.to_string().contains(&site.url), "{fills}");

    let (status, found) = search(&hugo, " 12 quai ").await;
    assert_eq!(status, 200, "{found}");
    assert_eq!(
        found[0],
        json!({ "title": "12 quai des Belges, 13001, Marseille", "extended": {},
                "fields": { "line1": "12 quai des Belges", "postal_code": "13001",
                            "city": "Marseille", "is_verified": true } })
    );
    assert_eq!(site.last().1, "/search?q=12+quai");
    assert_eq!(*site.waiting.lock().unwrap(), 0);

    let role = json!({ "name": "Lecture", "permissions": ["accounts.read"] });
    let role = recette.ok("POST", "/roles", role).await;
    let ines = join_as(&recette, "ines", &role["id"]).await;
    close(&recette, "Adresses").await;

    // What is found is only typed for the person: they save it, with their rights.
    let account = hugo.create("Aciéries Durand", None).await;
    let mut address = found[0]["fields"].clone();
    address["kind"] = json!("billing");
    address["line1"] = json!("12 bis quai des Belges");
    address["country"] = json!("FR");
    let kept = hugo
        .ok("POST", &format!("/accounts/{account}/addresses"), address)
        .await;
    assert_eq!(kept["line1"], "12 bis quai des Belges");

    // Whoever may not add an address calls nothing.
    let calls = site.calls();
    assert_eq!(search(&ines, "12").await.0, 403);
    assert_eq!(site.calls(), calls);
    // Nor does anyone call the service for itself.
    let service = listed(&recette).await[0].clone();
    let path = format!("{}/try", at(&service));
    assert_eq!(hugo.status("POST", &path, really(&json!({}))).await, 403);
}

#[sqlx::test(migrations = false)]
async fn what_a_service_finds_respects_the_kinds_of_the_fields(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette, _) = ready(&pool, &db).await;
    recette.ok("POST", SERVICES, find("/search")).await;
    add(&recette, "postal", object("depot", "Dépôt", "Dépôts")).await;
    let fields = schema_of(&recette, "m_postal.depot").await;
    for (key, kind) in [("zone", "number"), ("since", "date")] {
        recette.ok("POST", &fields, field(key, key, kind)).await;
    }
    let town = field("town", "Ville", "text");
    let town = recette.ok("POST", &fields, town).await;
    let mut list = field("place", "Lieu", "list");
    list["new_list"] = json!({ "labels": labels("Lieux"), "tree": false });
    let list = recette.ok("POST", &fields, list).await;
    let values = format!("/schemas/lists/{}/values", list["list"].as_str().unwrap());
    let value = json!({ "labels": labels("marseille") });
    recette.ok("POST", &values, value).await;

    let fill = "/services/fills/m_postal.depot";
    let input = json!({ "service": FIND, "fields": [
        { "output": "street", "field": "extended.town" },
        { "output": "street", "field": "extended.since" },
        { "output": "postcode", "field": "extended.zone" },
        { "output": "city", "field": "extended.place" } ] });
    recette.ok("PUT", fill, input).await;
    let found = recette
        .ok("POST", &format!("{fill}/search"), json!({ "text": "12" }))
        .await;
    // A street is no date: it is left out, and the rest stays.
    assert_eq!(
        found[0]["extended"],
        json!({ "town": "12 quai des Belges", "zone": 13001, "place": "marseille" })
    );
    // The field that the service fills is not deleted meanwhile.
    let path = format!("{fields}/{}", town["id"].as_str().unwrap());
    let answer = recette.send("DELETE", &path, Value::Null).await;
    assert_eq!(answer.1["error"]["reason"], "setting_used", "{}", answer.1);
    assert_eq!(answer.1["error"]["used_by"][0]["object"], "service_fill");
}

#[sqlx::test(migrations = false)]
async fn a_used_service_tells_where(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette, _) = ready(&pool, &db).await;
    let input = find("/search");
    let made = recette.ok("POST", SERVICES, input.clone()).await;
    recette.ok("PUT", FILL, plugged()).await;
    let made = recette.ok("GET", &at(&made), Value::Null).await;
    assert_eq!(made["used_by"][0]["object"], "service_fill");
    assert_eq!(made["used_by"][0]["labels"]["fr"], "Adresses");

    // Its name asks for nothing, what it does is confirmed.
    let mut named = input.clone();
    named["labels"] = labels("Chercher une adresse");
    let made = recette.ok("PUT", &version(&made), named.clone()).await;
    let mut changed = with(&named, json!({ "method": "GET /other" }));
    let answer = recette.send("PUT", &version(&made), changed.clone()).await;
    assert_eq!(why(&answer), refusal(409, "-", "service_in_use"));
    assert_eq!(answer.1["error"]["used_by"][0]["labels"]["fr"], "Adresses");
    changed["confirmed"] = json!(true);
    let former = version(&made);
    let made = recette.ok("PUT", &former, changed.clone()).await;
    let answer = recette.send("PUT", &former, changed).await;
    assert_eq!(why(&answer), refusal(409, "-", "service_changed"));

    // What the table could not do with is refused, even confirmed.
    let keep = json!({ "keep": r#"[ { "$source": $.features, "street": $.street } ]"# });
    let mut less = with(&named, keep);
    less["confirmed"] = json!(true);
    let answer = recette.send("PUT", &version(&made), less).await;
    assert_eq!(why(&answer), refusal(409, "-", "service_needed"));

    let answer = recette.send("DELETE", &at(&made), Value::Null).await;
    assert_eq!(why(&answer), refusal(409, "-", "setting_used"));
    assert_eq!(answer.1["error"]["used_by"][0]["labels"]["fr"], "Adresses");
    // The module says that it needs the base one, for that table.
    let path = format!("{MODULES}/postal");
    let answer = recette
        .send("PUT", &path, change("Adresses postales", &[]))
        .await;
    assert_eq!(why(&answer), refusal(409, "needs.base", "module_in_use"));
    assert_eq!(answer.1["error"]["uses"][0]["fill"]["fr"], "Adresses");

    recette.ok("DELETE", FILL, Value::Null).await;
    recette.ok("DELETE", &at(&made), Value::Null).await;
    assert_eq!(listed(&recette).await, json!([]));
}

#[sqlx::test(migrations = false)]
async fn a_service_that_fails_is_told_to_who_sets_it(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette, site) = ready(&pool, &db).await;
    let private = find("/private");
    let made = recette.ok("POST", SERVICES, private.clone()).await;
    recette.ok("PUT", FILL, plugged()).await;
    let shown = async || recette.ok("GET", &at(&made), Value::Null).await;
    let key = async |key: &str| {
        let input = json!({ "access_key": key });
        recette
            .ok("PUT", &format!("{}/key", at(&made)), input)
            .await;
    };

    // Without its key, nothing goes.
    let answer = search(&recette, "12").await;
    assert_eq!(why(&answer), refusal(409, "-", "service_key_missing"));
    assert_eq!(site.calls(), 0);
    assert_eq!(shown().await["has_key"], false);

    key("an old one").await;
    let answer = search(&recette, "12").await;
    assert_eq!(why(&answer), refusal(409, "-", "service_key_refused"));
    let first = shown().await["access"].clone();
    assert_eq!(first["failure"]["reason"], "service_key_refused");
    // The date is that of the first time.
    search(&recette, "13").await;
    assert_eq!(
        shown().await["access"]["failing_since"],
        first["failing_since"]
    );

    // Another key is given the benefit of the doubt, and this one works.
    key(KEY).await;
    assert_eq!(shown().await["access"]["failure"], Value::Null);
    assert_eq!(search(&recette, "12").await.0, 200);
    let access = shown().await["access"].clone();
    assert_eq!(access["failure"], Value::Null);
    assert_eq!(access["site"], site.url);

    // Never elsewhere than on the site that it was given for.
    let other = site.url.replace("127.0.0.1", "localhost");
    site.contract(&recette, "postal", "Ailleurs", &other).await;
    let mut moved = with(&private, json!({ "contract": "m_postal:ailleurs" }));
    moved["confirmed"] = json!(true);
    let moved = recette.ok("PUT", &version(&shown().await), moved).await;
    assert_eq!(moved["has_key"], false);
    let calls = site.calls();
    let answer = search(&recette, "12").await;
    assert_eq!(why(&answer), refusal(409, "-", "service_key_missing"));
    assert_eq!(site.calls(), calls);

    // A site that says the key again does not have it shown.
    let echo = find("/echo");
    let path = format!("{SERVICES}/try");
    let input = draft(&echo, json!({ "service": made["id"] }));
    let trial = recette.ok("POST", &path, input).await;
    assert!(site.last().2.contains(KEY));
    assert_eq!(trial["results"], json!([{ "city": "Lyon" }]));
    assert!(!trial.to_string().contains(KEY), "{trial}");
}

#[sqlx::test(migrations = false)]
async fn nobody_calls_too_often(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette, site) = ready(&pool, &db).await;
    recette.ok("POST", SERVICES, find("/search")).await;
    recette.ok("PUT", FILL, plugged()).await;
    let mut refused = None;
    for _ in 0..200 {
        let answer = search(&recette, "12").await;
        if answer.0 != 200 {
            refused = Some(answer);
            break;
        }
    }
    let refused = refused.expect("a limit");
    assert_eq!(why(&refused), refusal(409, "-", "service_too_many_calls"));
    // Its contract was read first: that is a call too.
    assert_eq!(site.calls(), 119);
}

/// How many keys an environment has, all of them encrypted.
async fn keys_of(pool: &PgPool, client: &Client) -> usize {
    let mut tx = as_tenant(pool, client.tenant.as_ref().unwrap().parse().unwrap()).await;
    let kept: Vec<Vec<u8>> = sqlx::query_scalar("SELECT access_key FROM system.service_keys")
        .fetch_all(&mut *tx)
        .await
        .unwrap();
    let clear = |key: &Vec<u8>| String::from_utf8_lossy(key).contains("key");
    assert!(!kept.iter().any(clear));
    kept.len()
}

/// Every text of every table of a database, but those of the encrypted columns.
pub async fn everywhere(database: &mut PgConnection, text: &str) -> Vec<String> {
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT format('%I.%I', n.nspname, c.relname) FROM pg_class c
         JOIN pg_namespace n ON n.oid = c.relnamespace
         WHERE c.relkind = 'r' AND n.nspname NOT IN ('pg_catalog', 'information_schema')",
    )
    .fetch_all(&mut *database)
    .await
    .unwrap();
    assert!(tables.len() > 10);
    let mut found = Vec::new();
    for table in tables {
        let query = format!("SELECT EXISTS (SELECT FROM {table} t WHERE strpos(t::text, $1) > 0)");
        let there: bool = sqlx::query_scalar(AssertSqlSafe(query))
            .bind(text)
            .fetch_one(&mut *database)
            .await
            .unwrap();
        found.extend(there.then_some(table));
    }
    found
}

#[sqlx::test(migrations = false)]
async fn a_test_sends_nothing_unless_someone_says_so(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, _, recette, site) = ready(&pool, &db).await;
    let made = recette.ok("POST", SERVICES, sms()).await;
    let path = format!("{}/try", at(&made));
    let inputs = json!({ "number": "0601", "message": "Bonjour" });
    let trial = recette.ok("POST", &path, really(&inputs)).await;
    assert_eq!(trial["example"], true);
    assert_eq!(trial["results"], json!([{ "id": "example-1" }]));
    let given = json!({ "module": "postal", "service": made["id"], "access_key": KEY,
                        "definition": sms()["definition"], "asked": really(&inputs) });
    let draft = format!("{SERVICES}/try");
    let trial = recette.ok("POST", &draft, given).await;
    assert_eq!(trial["example"], true);
    assert_eq!(site.calls(), 0);

    let key = json!({ "access_key": KEY });
    recette
        .ok("PUT", &format!("{}/key", at(&made)), key.clone())
        .await;
    let live = format!("{}/live", at(&made));
    recette.ok("PUT", &live, json!({ "live": true })).await;
    let trial = recette.ok("POST", &path, really(&inputs)).await;
    assert_eq!(trial["example"], false);
    assert_eq!(trial["results"], json!([{ "id": "sent-1" }]));
    let (method, address, headers, body) = site.last();
    assert_eq!((method.as_str(), address.as_str()), ("POST", "/sms"));
    assert!(headers.contains(&format!("Bearer {KEY}")), "{headers}");
    let body: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(body, json!({ "to": "0601", "text": "Bonjour" }));

    // Another copy has the service, and neither the key nor the box.
    close(&recette, "SMS").await;
    let mut input = norelia.input("Autre");
    input["source_id"] = json!(recette.tenant);
    let other = norelia.copy(input).await;
    let other = norelia.within(&other);
    let shown = other.ok("GET", &at(&made), Value::Null).await;
    assert_eq!(shown["key"], "send_sms");
    assert_eq!(shown["has_key"], false);
    assert_eq!(shown["access"]["live"], false);
    let trial = other.ok("POST", &path, really(&inputs)).await;
    assert_eq!(trial["example"], true);
    assert_eq!(site.calls(), 1);
    // The box is not for a production, that always calls.
    assert_eq!(
        why(&norelia
            .client
            .send("PUT", &live, json!({ "live": true }))
            .await)
        .0,
        404
    );
}

#[sqlx::test(migrations = false)]
async fn what_leaves_a_production_is_accepted_there(pool: PgPool) {
    let db = db(&pool).await;
    // Its roles are no longer changed there once it has a copy.
    let norelia = norelia(&db).await;
    let maker = json!(["schemas.create_modules"]);
    let (hugo, _) = crate::modules::hugo(&norelia.client, maker).await;
    let (norelia, copy, recette, site) = ready_in(&pool, norelia).await;
    let claire = &norelia.client;
    let private = find("/private");
    let made = recette.ok("POST", SERVICES, private.clone()).await;
    recette.ok("PUT", FILL, plugged()).await;
    let key = json!({ "access_key": "of the test" });
    recette.ok("PUT", &format!("{}/key", at(&made)), key).await;
    let number = close(&recette, "Adresses").await;

    // Where, what, and the key that is missing here.
    let update = update_of(&copy);
    let shown = claire.ok("GET", &update, Value::Null).await;
    let code = &shown["code"][0];
    assert_eq!(code["module"]["fr"], "Adresses postales");
    assert_eq!(
        code["sends"],
        json!({ "site": site.url, "what": [{ "fr": "Texte cherché" }], "changes": false,
                "needs_key": true,
                "scripts": { "parameters": r#"{ "q": $.text }"#, "keep": KEEP } })
    );
    assert_eq!(code["sent"], Value::Null);
    assert_eq!(shown["keys"][0]["id"], made["id"]);
    assert_eq!(shown["keys"][0]["site"], site.url);

    let id = made["id"].as_str().unwrap();
    let ask = |accepted: Value, keys: Value| json!({ "version": number, "choices": {}, "accepted": accepted, "keys": keys });
    for accepted in [json!({}), json!({ id: "0".repeat(64) })] {
        let answer = claire.send("POST", &update, ask(accepted, json!({}))).await;
        assert_eq!(why(&answer), refusal(409, "-", "code_not_accepted"));
    }
    let accepted = json!({ id: code["fingerprint"] });
    let answer = claire
        .send(
            "POST",
            &update,
            ask(accepted.clone(), json!({ id: "a\nb" })),
        )
        .await;
    assert_eq!(
        why(&answer),
        refusal(422, &format!("keys.{id}"), "forbidden_character")
    );

    // It goes without its key too: the service only waits for it.
    claire.ok("POST", &update, ask(accepted, json!({}))).await;
    assert_eq!(ended(claire).await["update"]["failure"], Value::Null);
    let answer = search(claire, "12").await;
    assert_eq!(why(&answer), refusal(409, "-", "service_key_missing"));
    assert_eq!(site.calls(), 0);
    let shown = claire.ok("GET", &at(&made), Value::Null).await;
    assert_eq!(
        (&shown["has_key"], &shown["stopped"]),
        (&json!(false), &json!(false))
    );
    // Only an administrator gives it there.
    let path = format!("{}/key", at(&made));
    let given = json!({ "access_key": KEY });
    assert_eq!(hugo.status("PUT", &path, given.clone()).await, 403);
    claire.ok("PUT", &path, given).await;
    assert_eq!(search(claire, "12").await.0, 200);

    // Its name sends nothing more.
    open(&recette).await;
    let made = recette.ok("GET", &at(&made), Value::Null).await;
    let mut renamed = private.clone();
    renamed["labels"] = labels("Chercher une adresse");
    renamed["confirmed"] = json!(true);
    let made = recette.ok("PUT", &version(&made), renamed.clone()).await;
    let number = close(&recette, "Nom").await;
    let shown = claire.ok("GET", &update, Value::Null).await;
    assert_eq!((&shown["code"], &shown["keys"]), (&json!([]), &json!([])));
    put(claire, &copy, number).await;

    // Another script does ask again, and the one of before is there.
    open(&recette).await;
    let limited = json!({ "parameters": r#"{ "q": $.text + " France" }"# });
    let renamed = with(&renamed, limited);
    let made = recette.ok("PUT", &version(&made), renamed.clone()).await;
    let number = close(&recette, "Pays").await;
    let shown = claire.ok("GET", &update, Value::Null).await;
    let scripts = |of: &str| shown["code"][0][of]["scripts"]["parameters"].clone();
    assert_eq!(scripts("sends"), renamed["definition"]["parameters"]);
    assert_eq!(scripts("sent"), private["definition"]["parameters"]);
    deliver(claire, &copy, number, json!({})).await;

    // One more information does ask again, and tells what was sent before.
    open(&recette).await;
    let more = with(
        &renamed,
        json!({
        "inputs": [{ "key": "text", "labels": labels("Texte cherché et pays") }] }),
    );
    let made = recette.ok("PUT", &version(&made), more.clone()).await;
    close(&recette, "Pays").await;
    let shown = claire.ok("GET", &update, Value::Null).await;
    assert_eq!(
        shown["code"][0]["sent"]["what"],
        json!([{ "fr": "Texte cherché" }])
    );
    assert_eq!(shown["keys"], json!([]));

    // So does another site, that has no key yet.
    open(&recette).await;
    let other = site.url.replace("127.0.0.1", "localhost");
    site.contract(&recette, "postal", "Ailleurs", &other).await;
    let moved = with(&more, json!({ "contract": "m_postal:ailleurs" }));
    recette.ok("PUT", &version(&made), moved).await;
    let number = close(&recette, "Autre site").await;
    let shown = claire.ok("GET", &update, Value::Null).await;
    assert_eq!(shown["code"][0]["sends"]["site"], other);
    assert_eq!(shown["code"][0]["sent"]["site"], site.url);
    assert_eq!(shown["keys"][0]["site"], other);
    deliver(claire, &copy, number, json!({ id: KEY })).await;
    let calls = site.calls();
    assert_eq!(search(claire, "12").await.0, 200);
    assert_eq!(site.calls(), calls + 1);

    // Whatever writes in the database of the tenant sends nothing elsewhere.
    let own = inside(&pool, "Norélia").await;
    let mut tx = own.begin().await.unwrap();
    sqlx::raw_sql(
        "ALTER TABLE services.services DISABLE TRIGGER USER;
         UPDATE services.services SET definition =
             jsonb_set(definition, '{parameters}', '\"{}\"')",
    )
    .execute(&mut *tx)
    .await
    .unwrap();
    tx.commit().await.unwrap();
    let answer = search(claire, "12").await;
    assert_eq!(why(&answer), refusal(409, "-", "code_stopped"));
    let shown = claire.ok("GET", &at(&made), Value::Null).await;
    assert_eq!(shown["stopped"], true);
    assert_eq!(site.calls(), calls + 1);
}

#[sqlx::test(migrations = false)]
async fn a_key_is_nowhere_but_in_its_environment(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette, site) = ready(&pool, &db).await;
    let claire = &norelia.client;
    let private = find("/private");
    let made = recette.ok("POST", SERVICES, private).await;
    recette.ok("PUT", FILL, plugged()).await;
    let path = format!("{}/key", at(&made));
    let given = recette
        .send("PUT", &path, json!({ "access_key": KEY }))
        .await;
    assert_eq!(given.1, Value::Null);
    let number = close(&recette, "Adresses").await;
    let real = "the-key-of-the-production";
    let id = made["id"].as_str().unwrap();
    let bad = json!({ "version": number, "choices": {}, "keys": { id: real } });
    let answer = claire.send("POST", &update_of(&copy), bad).await;
    assert_eq!(answer.0, 409);
    assert!(!answer.1.to_string().contains(real));
    deliver(claire, &copy, number, json!({ id: real })).await;
    // The site refuses it: that is told, without it.
    let answer = search(claire, "12").await;
    assert_eq!(why(&answer), refusal(409, "-", "service_key_refused"));
    assert!(!answer.1.to_string().contains(real));
    assert!(site.last().2.contains(real));

    // Neither the settings, nor the history, nor the journal, wherever that is.
    for client in [claire, &recette] {
        // Of the system database, a tenant only sees what is its own.
        let id = client.tenant.as_ref().unwrap().parse().unwrap();
        let mut system = as_tenant(&pool, id).await;
        let name = if id == norelia.id {
            "Norélia"
        } else {
            "Recette"
        };
        let mut own = inside(&pool, name).await.acquire().await.unwrap();
        for key in [KEY, real] {
            for database in [&mut *system, &mut *own] {
                assert_eq!(everywhere(database, key).await, Vec::<String>::new());
            }
        }
        // It does look where they would be.
        let found = everywhere(&mut system, &site.url).await;
        assert!(
            found.contains(&"system.service_access".to_owned()),
            "{found:?}"
        );
        let found = everywhere(&mut own, "find_address").await;
        for table in ["services.services", "services.services_history"] {
            assert!(found.contains(&table.to_owned()), "{found:?}");
        }
    }
    // What is kept is encrypted, one for each environment, and the history that is
    // there says when it was given and by whom.
    for client in [claire, &recette] {
        assert_eq!(keys_of(&pool, client).await, 1);
    }
    let mut tx = as_tenant(&pool, norelia.id).await;
    let given: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM system.events WHERE kind = 'service_access.key_given'",
    )
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    assert_eq!(given, 1);
    drop(tx);

    // Nor the git repository, that has the service. The branch of the production
    // moves a little after it.
    let check = "/environments/repository/check";
    let checked = claire.ok("POST", check, Value::Null).await;
    assert_eq!(checked["problem"], Value::Null);
    let git = &norelia.git;
    let files = git
        .git("norelia", &["ls-tree", "-r", "--name-only", "crm"])
        .await;
    let mut seen = String::new();
    for file in files.lines().filter(|file| file.contains("/services.")) {
        // The categories are of the whole company.
        let is_category = file == "settings/services.categories.json";
        assert!(is_category || file.starts_with("modules/postal/"), "{file}");
        seen += &git.git("norelia", &["show", &format!("crm:{file}")]).await;
    }
    assert!(
        seen.contains("find_address") && seen.contains("accounts.addresses"),
        "{seen}"
    );
    let all = git.git("norelia", &["log", "-p", "--all"]).await;
    assert!(all.contains("find_address"));
    assert!(!all.contains(KEY) && !all.contains(real));

    // Nor what the API says.
    for client in [claire, &recette] {
        for path in [
            &at(&made),
            SERVICES,
            "/services/fills",
            "/events",
            "/environments",
        ] {
            let shown = client.ok("GET", path, Value::Null).await.to_string();
            assert!(!shown.contains(KEY) && !shown.contains(real), "{path}");
        }
    }
}

/// Texts of the services, for those who go and come back with their module.
#[sqlx::test(migrations = false)]
async fn services_go_and_come_back_with_their_module(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette, site) = ready(&pool, &db).await;
    let claire = &norelia.client;
    add(&recette, "postal", object("depot", "Dépôt", "Dépôts")).await;
    let private = find("/private");
    let made = recette.ok("POST", SERVICES, private).await;
    recette.ok("PUT", FILL, plugged()).await;
    let number = close(&recette, "Adresses").await;
    let id = made["id"].as_str().unwrap();
    deliver(claire, &copy, number, json!({ id: KEY })).await;
    assert_eq!(search(claire, "12").await.0, 200);
    let depot = json!({ "name": "Est" });
    claire.ok("POST", "/records/postal/depot", depot).await;

    // Archived in the production, because it has a record there.
    open(&recette).await;
    let path = format!("{MODULES}/postal");
    let shown = recette
        .ok("GET", &format!("{path}/removal"), Value::Null)
        .await;
    let told = lines(&shown);
    assert!(
        told.contains(&"removed Service extérieur Trouver une adresse".to_owned()),
        "{told:?}"
    );
    recette.ok("DELETE", &path, Value::Null).await;
    assert_eq!(
        recette.ok("GET", "/services/fills", Value::Null).await,
        json!([])
    );
    let number = close(&recette, "Retrait").await;
    let shown = claire.ok("GET", &update_of(&copy), Value::Null).await;
    let choices: serde_json::Map<_, _> = crate::updates::used(&shown)
        .into_iter()
        .map(|(_, _, id)| (id.as_str().unwrap().to_owned(), json!("keep")))
        .collect();
    let input = json!({ "version": number, "choices": choices });
    claire.ok("POST", &update_of(&copy), input).await;
    let shown = ended(claire).await;
    assert_eq!(shown["update"]["failure"], Value::Null, "{shown}");
    let calls = site.calls();
    for client in [claire, &recette] {
        assert_eq!(listed(client).await, json!([]));
        assert_eq!(
            client.ok("GET", "/services/fills", Value::Null).await,
            json!([])
        );
        assert_eq!(client.status("GET", &at(&made), Value::Null).await, 404);
        assert_eq!(search(client, "12").await.0, 404);
    }
    assert_eq!(site.calls(), calls);

    // Back with it, and with the key that the production still has.
    open(&recette).await;
    recette
        .ok("POST", &format!("{path}/restore"), Value::Null)
        .await;
    let number = close(&recette, "Retour").await;
    put(claire, &copy, number).await;
    let shown = claire.ok("GET", &at(&made), Value::Null).await;
    assert_eq!(shown["has_key"], true);
    assert_eq!(search(claire, "12").await.0, 200);

    // A backup brings back the settings, and what is accepted stays so.
    let backups = claire.ok("GET", BACKUPS, Value::Null).await;
    go_back(claire, backups.as_array().unwrap().last().unwrap()).await;
    assert_eq!(listed(claire).await, json!([]));
}

/// Once a production has a service no more, nor does it have its key.
#[sqlx::test(migrations = false)]
async fn the_key_goes_with_the_service(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette, _) = ready(&pool, &db).await;
    let claire = &norelia.client;
    let private = find("/private");
    let made = recette.ok("POST", SERVICES, private).await;
    let key = json!({ "access_key": KEY });
    recette.ok("PUT", &format!("{}/key", at(&made)), key).await;
    let id = made["id"].as_str().unwrap();
    let number = close(&recette, "Adresses").await;
    deliver(claire, &copy, number, json!({ id: KEY })).await;
    let kept = async || (keys_of(&pool, claire).await, keys_of(&pool, &recette).await);
    assert_eq!(kept().await, (1, 1));
    open(&recette).await;
    recette.ok("DELETE", &at(&made), Value::Null).await;
    assert_eq!(kept().await, (1, 0));
    let number = close(&recette, "Sans").await;
    put(claire, &copy, number).await;
    assert_eq!(kept().await, (0, 0));
}

const LOOKUP: &str = r#"import { text, widget } from "crm";

widget(async ({ call }) => {
  const found = await call("m_postal:find_address", { text: "12 quai" });
  text(String(found?.[0]?.city));
});
"#;

fn lookup() -> Value {
    json!({
        "module": "postal", "key": "lookup", "labels": labels("Recherche"),
        "places": [{ "key": "label", "labels": labels("Étiquette"), "type": "text",
                     "required": true }],
        "rights": ["open"], "services": [FIND], "files": { "lookup.ts": LOOKUP },
    })
}

#[sqlx::test(migrations = false)]
async fn a_form_calls_the_services_that_it_ticked(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette, site) = ready(&pool, &db).await;
    let claire = &norelia.client;
    let made = recette.ok("POST", SERVICES, find("/search")).await;
    let forms = "/widgets/forms";
    let mut unknown = lookup();
    unknown["services"] = json!(["m_postal:none"]);
    let answer = recette.send("POST", forms, unknown).await;
    assert_eq!(why(&answer), refusal(422, "services", "unknown_service"));
    let form = recette.ok("POST", forms, lookup()).await;
    assert_eq!(
        (&form["rights"], &form["services"]),
        (&json!(["open"]), &json!([FIND]))
    );
    // Only of a module that its own one needs.
    let other = module("claims", "Réclamations", &["base"]);
    recette.ok("POST", MODULES, other).await;
    let mut far = lookup();
    far["module"] = json!("claims");
    let answer = recette.send("POST", forms, far.clone()).await;
    assert_eq!(
        why(&answer),
        refusal(422, "services", "service_out_of_reach")
    );
    let path = format!("{MODULES}/claims");
    recette
        .ok("PUT", &path, change("Réclamations", &["base", "postal"]))
        .await;
    let far = recette.ok("POST", forms, far).await;
    let answer = recette
        .send("PUT", &path, change("Réclamations", &["base"]))
        .await;
    assert_eq!(why(&answer), refusal(409, "needs.postal", "module_in_use"));
    assert_eq!(answer.1["error"]["uses"][0]["form"]["fr"], "Recherche");
    let far = format!("{forms}/{}", far["id"].as_str().unwrap());
    recette.ok("DELETE", &far, Value::Null).await;

    let at_form = format!("{forms}/{}", form["id"].as_str().unwrap());
    let call = format!("{at_form}/call");
    let asked = json!({ "service": FIND, "inputs": { "text": "12 quai" } });
    // Nobody shows the form: nobody calls anything with it.
    assert_eq!(recette.status("POST", &call, asked.clone()).await, 404);
    let widget = json!({ "labels": labels("Recherche"), "component": "m_postal:lookup",
        "object": "account",
        "definition": { "places": { "label": [{ "type": "information", "key": "name" }] } } });
    recette.ok("POST", "/widgets", widget).await;
    let found = recette.ok("POST", &call, asked.clone()).await;
    assert_eq!(found[0]["city"], "Marseille");
    let wrong = json!({ "service": FIND, "inputs": { "url": "x" } });
    let answer = recette.send("POST", &call, wrong).await;
    assert_eq!(why(&answer), refusal(422, "inputs.url", "unknown_input"));
    let role = json!({ "name": "Rien", "permissions": ["contacts.read"] });
    let role = recette.ok("POST", "/roles", role).await;
    let ines = join_as(&recette, "ines", &role["id"]).await;
    let calls = site.calls();
    assert_eq!(ines.status("POST", &call, asked.clone()).await, 404);
    assert_eq!(site.calls(), calls);
    let answer = recette.send("DELETE", &at(&made), Value::Null).await;
    assert_eq!(why(&answer), refusal(409, "-", "setting_used"));
    assert_eq!(answer.1["error"]["used_by"][0]["object"], "form");

    // The administrator accepts both: the code with what it may call, and what leaves.
    let number = close(&recette, "Recherche").await;
    let shown = claire.ok("GET", &update_of(&copy), Value::Null).await;
    let code = shown["code"].as_array().unwrap().iter();
    let code = code
        .into_iter()
        .find(|one| one["id"] == form["id"])
        .unwrap();
    let rights: Vec<_> = code["rights"].as_array().unwrap().iter().collect();
    assert_eq!(rights.len(), 2);
    let service = rights
        .iter()
        .find(|one| one["key"] == format!("service:{FIND}"));
    assert_eq!(service.unwrap()["names"]["fr"], "Trouver une adresse");
    deliver(claire, &copy, number, json!({})).await;
    assert_eq!(claire.ok("POST", &call, asked.clone()).await, found);

    // Without the box, nothing: even for a code that asks for it.
    open(&recette).await;
    let form = recette.ok("GET", &at_form, Value::Null).await;
    let mut without = lookup();
    without["services"] = json!([]);
    let path = format!("{at_form}?version={}", form["version"].as_str().unwrap());
    recette.ok("PUT", &path, without).await;
    assert_eq!(recette.status("POST", &call, asked).await, 404);
    recette.ok("DELETE", &at(&made), Value::Null).await;
}

#[sqlx::test(migrations = false)]
async fn a_company_knows_nothing_of_the_services_of_another(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, _, recette, site) = ready(&pool, &db).await;
    let made = recette.ok("POST", SERVICES, find("/search")).await;
    recette.ok("PUT", FILL, plugged()).await;
    let key = json!({ "access_key": KEY });

    let profile = norelia
        .client
        .create_tenant(json!({ "name": "Autre" }))
        .await;
    let tenants = profile["tenants"].as_array().unwrap().iter();
    let other = tenants
        .into_iter()
        .find(|one| one["name"] == "Autre")
        .unwrap();
    let other = Client {
        app: recette.app.clone(),
        token: recette.token.clone(),
        tenant: Some(other["id"].as_str().unwrap().to_owned()),
    };
    assert_eq!(listed(&other).await, json!([]));
    // Only that of the CRM.
    let fills = other.ok("GET", "/services/fills", Value::Null).await;
    assert_eq!(fills.as_array().unwrap().len(), 1);
    assert_eq!(fills[0]["service"], "crm:find_address");
    let path = at(&made);
    assert_eq!(other.status("GET", &path, Value::Null).await, 404);
    assert_eq!(
        other
            .status("POST", &format!("{path}/try"), really(&json!({})))
            .await,
        404
    );
    assert_eq!(other.status("PUT", &format!("{path}/key"), key).await, 404);
    assert_eq!(search(&other, "12 quai").await.0, 409);
    assert_eq!(site.calls(), 0);
}

/// `m_postal:find_address` is proposed by its module, `crm:…` by nobody but the CRM.
async fn proposed(client: &Client, by: &str) -> Vec<(String, Value)> {
    let path = format!("{SERVICES}/offers{by}");
    let offers = client.ok("GET", &path, Value::Null);
    let offers = offers.await;
    let offers = offers.as_array().unwrap().iter();
    offers
        .map(|one| {
            (
                one["name"].as_str().unwrap().to_owned(),
                one["module"].clone(),
            )
        })
        .collect()
}

#[sqlx::test(migrations = false)]
async fn every_service_says_who_proposes_it(pool: PgPool) {
    let db = db(&pool).await;
    let (_norelia, _, recette, site) = ready(&pool, &db).await;
    recette.ok("POST", SERVICES, find("/search")).await;
    let other = module("claims", "Réclamations", &["base"]);
    recette.ok("POST", MODULES, other).await;
    let mut sms = sms();
    sms["module"] = json!("claims");
    sms["definition"]["contract"] = json!("m_claims:site");
    site.contract(&recette, "claims", "Site", &site.url).await;
    recette.ok("POST", SERVICES, sms).await;

    let crm = [
        "crm:create_record",
        "crm:fill_field",
        "crm:assign_owner",
        "crm:find_address",
        "crm:send_event",
        "crm:wait",
        "crm:start_automation",
    ];
    let with = |modules: &[(&str, &str)]| -> Vec<(String, Value)> {
        let native = crm.iter().map(|name| ((*name).to_owned(), Value::Null));
        let own = modules
            .iter()
            .map(|(name, by)| ((*name).to_owned(), json!(by)));
        native.chain(own).collect()
    };
    let (postal, claims) = ((FIND, "postal"), ("m_claims:send_sms", "claims"));
    assert_eq!(proposed(&recette, "").await, with(&[claims, postal]));
    // A module only sees those of the modules that it says that it needs.
    assert_eq!(proposed(&recette, "?module=postal").await, with(&[postal]));
    assert_eq!(proposed(&recette, "?module=claims").await, with(&[claims]));
    let needs = change("Réclamations", &["base", "postal"]);
    recette.ok("PUT", &format!("{MODULES}/claims"), needs).await;
    let all = with(&[claims, postal]);
    assert_eq!(proposed(&recette, "?module=claims").await, all);

    let offers = recette
        .ok("GET", &format!("{SERVICES}/offers"), Value::Null)
        .await;
    let told = |name: &str| {
        let mut all = offers.as_array().unwrap().iter();
        all.find(|one| one["name"] == name).unwrap().clone()
    };
    let native = told("crm:create_record");
    assert_eq!(native["labels"]["fr"], "Créer une fiche");
    assert_eq!(
        (&native["context"], &native["undoable"]),
        (&json!(["object"]), &json!(true))
    );
    let outside = told(FIND);
    assert_eq!(
        (&outside["context"], &outside["undoable"]),
        (&json!([]), &json!(false))
    );
    // The base, and nothing of where it goes.
    assert!(!offers.to_string().contains(&site.url));
    let role = json!({ "name": "Vente", "permissions": ["accounts.write"] });
    let role = recette.ok("POST", "/roles", role).await;
    let hugo = join_as(&recette, "hugo", &role["id"]).await;
    assert_eq!(hugo.get(&format!("{SERVICES}/offers")).await.0, 403);
}

#[sqlx::test(migrations = false)]
async fn what_a_service_is_given_has_a_type_and_a_norm(pool: PgPool) {
    let (db, app) = calling(&pool).await;
    let (norelia, copy, mut recette, site) = ready_in(&pool, norelia(&db).await).await;
    recette.app = app.clone();
    let norm = json!({ "labels": labels("Téléphone"), "key": "phone", "pattern": "0[0-9]{9}",
                       "example": "0600000000", "messages": labels("10 chiffres.") });
    recette.ok("POST", "/schemas/norms", norm).await;

    // One of before: only a key and a name.
    let old = recette.ok("POST", SERVICES, find("/search")).await;
    let inputs = &old["definition"]["inputs"];
    let same = json!([{ "key": "text", "labels": labels("Texte cherché") }]);
    assert_eq!(inputs, &same);
    let none = json!({});
    let answer = ask(&recette, FIND, none.clone(), json!({ "text": "12 quai" })).await;
    assert_eq!(answer.1[0]["city"], "Marseille", "{}", answer.1);
    let answer = ask(&recette, FIND, none.clone(), json!({})).await;
    assert_eq!(answer.0, 200, "{}", answer.1);
    assert_eq!(site.last().1, "/search");

    let input = |key: &str, more: Value| {
        let mut input = json!({ "key": key, "labels": labels(key) });
        for (key, value) in more.as_object().unwrap() {
            input[key] = value.clone();
        }
        input
    };
    let typed = |phone: Value| {
        let changes = json!({
            "method": "POST /typed",
            "inputs": [
                input("phone", phone),
                input("count", json!({ "type": "number" })),
                input("day", json!({ "type": "date" })),
            ],
            "parameters": "",
            "body": r#"{ "phone": $.phone, "count": $.count, "day": $.day }"#,
        });
        let mut service = with(&find("/search"), changes);
        service["key"] = json!("typed");
        service
    };
    for (phone, reason) in [
        (json!({ "norm": "none" }), "unknown_norm"),
        (
            json!({ "norm": "phone", "type": "number" }),
            "rule_mismatch",
        ),
    ] {
        let answer = recette.send("POST", SERVICES, typed(phone)).await;
        let at = "definition.inputs[0].norm";
        assert_eq!(why(&answer), refusal(422, at, reason));
    }
    let made = typed(json!({ "norm": "phone", "required": true }));
    let made = recette.ok("POST", SERVICES, made).await;
    let name = "m_postal:typed";
    let path = format!("{SERVICES}/offers/{name}/fields");
    let fields = recette.ok("GET", &path, Value::Null).await;
    let phone = &fields[0];
    assert_eq!(
        (&phone["type"], &phone["required"], &phone["norm"]),
        (&json!("text"), &json!(true), &json!("phone"))
    );
    assert_eq!(fields[1]["type"], "number");

    // Refused before the site is called, whoever calls.
    let calls = site.calls();
    for (values, field, reason) in [
        (json!({}), "inputs.phone", "required"),
        (json!({ "phone": "12" }), "inputs.phone", "off_norm"),
        (
            json!({ "phone": "0612345678", "count": "x" }),
            "inputs.count",
            "number_expected",
        ),
        (
            json!({ "phone": "0612345678", "day": "x" }),
            "inputs.day",
            "date_expected",
        ),
    ] {
        let answer = ask(&recette, name, none.clone(), values.clone()).await;
        assert_eq!(why(&answer), refusal(422, field, reason));
        let answer = recette
            .send("POST", &format!("{}/try", at(&made)), really(&values))
            .await;
        assert_eq!(why(&answer), refusal(422, field, reason));
        let draft = draft(&made, json!({ "asked": really(&values) }));
        let answer = recette
            .send("POST", &format!("{SERVICES}/try"), draft)
            .await;
        assert_eq!(why(&answer), refusal(422, field, reason));
    }
    assert_eq!(site.calls(), calls);
    let values = json!({ "phone": "0612345678", "count": 3 });
    let answer = ask(&recette, name, none, values).await;
    assert_eq!(answer.0, 200, "{}", answer.1);
    let body: Value = serde_json::from_str(&site.last().3).unwrap();
    assert_eq!(
        body,
        json!({ "phone": "0612345678", "count": 3, "day": null })
    );
    assert_eq!(*site.waiting.lock().unwrap(), 0);

    // The norm stays as long as the service asks for it.
    let answer = recette
        .send("DELETE", "/schemas/norms/phone", Value::Null)
        .await;
    assert_eq!(why(&answer), refusal(409, "-", "setting_used"));
    assert_eq!(answer.1["error"]["used_by"][0]["object"], "service");

    // In production, asking more of a value sends nothing more: nobody accepts it again.
    let claire = &norelia.client;
    let first = close(&recette, "Services").await;
    deliver(claire, &copy, first, json!({})).await;
    open(&recette).await;
    let accepted = |shown: &Value| shown["code"].clone();
    let mut now = typed(json!({ "norm": "phone" }));
    now["confirmed"] = json!(true);
    let made = recette.ok("PUT", &version(&made), now.clone()).await;
    close(&recette, "Moins").await;
    let shown = claire.ok("GET", &update_of(&copy), Value::Null).await;
    assert_eq!(accepted(&shown), json!([]), "{shown}");
    // Another type does.
    open(&recette).await;
    now["definition"]["inputs"][1]["type"] = json!("text");
    recette.ok("PUT", &version(&made), now).await;
    close(&recette, "Autre type").await;
    let shown = claire.ok("GET", &update_of(&copy), Value::Null).await;
    assert_eq!(accepted(&shown).as_array().unwrap().len(), 1, "{shown}");
}

/// It starts from a record, and asks for the ones that it is linked to.
#[sqlx::test(migrations = false)]
async fn a_service_works_on_a_record(pool: PgPool) {
    let (db, app) = calling(&pool).await;
    let (_, _, mut recette, site) = ready_in(&pool, norelia(&db).await).await;
    recette.app = app;
    let mut service = sms();
    service["definition"]["object"] = json!("account");
    service["definition"]["inputs"] = json!([{ "key": "greeting", "labels": labels("Mot") }]);
    service["definition"]["body"] = json!(
        r#"{ "above:": record("account", $.parent_id),
            "to": $.name, "text": $.greeting + " " + (above:$.name ?? "personne") }"#
    );
    let made = recette.ok("POST", SERVICES, service.clone()).await;
    assert_eq!(made["definition"]["reads"], json!(["account"]));
    assert_eq!(made["definition"]["gives"], json!(["id"]));
    let key = json!({ "access_key": KEY });
    recette.ok("PUT", &format!("{}/key", at(&made)), key).await;
    let live = json!({ "live": true });
    recette
        .ok("PUT", &format!("{}/live", at(&made)), live)
        .await;
    let path = format!("{SERVICES}/offers/m_postal:send_sms/fields");
    let fields = recette.ok("GET", &path, Value::Null).await;
    assert_eq!(
        (
            &fields[0]["key"],
            &fields[0]["object"],
            &fields[0]["required"]
        ),
        (&json!("record"), &json!("account"), &json!(true))
    );
    // It does not fill a table: what someone types has no record yet.
    let answer = recette
        .send(
            "PUT",
            FILL,
            json!({ "service": "m_postal:send_sms", "fields": [
            { "output": "id", "field": "line1" }] }),
        )
        .await;
    assert_eq!(why(&answer), refusal(422, "service", "service_unsuited"));
    close(&recette, "SMS").await;

    let group = json!({ "name": "Groupe", "status": "customer" });
    let group = recette.ok("POST", "/accounts", group).await;
    let acme = json!({ "name": "ACME", "status": "customer", "parent_id": group["id"] });
    let acme = recette.ok("POST", "/accounts", acme).await;
    let values = json!({ "record": acme["id"], "greeting": "Bonjour" });
    let sent = json!({ "to": "ACME", "text": "Bonjour Groupe" });
    let path = format!("{}/try", at(&made));
    let look = json!({ "inputs": values, "call": false });
    let trial = recette.ok("POST", &path, look).await;
    assert_eq!(trial["request"]["body"], sent, "{trial}");
    assert_eq!(site.calls(), 0);
    let answer = ask(&recette, "m_postal:send_sms", json!({}), values).await;
    assert_eq!(answer.1, json!([{ "id": "sent-1" }]));
    let body: Value = serde_json::from_str(&site.last().3).unwrap();
    assert_eq!(body, sent);
    let none = json!({ "record": made["id"], "greeting": "Bonjour" });
    let answer = ask(&recette, "m_postal:send_sms", json!({}), none).await;
    assert_eq!(
        why(&answer),
        refusal(422, "inputs.record", "unknown_record")
    );
    assert_eq!(site.calls(), 1);
    assert_eq!(*site.waiting.lock().unwrap(), 0);
}

/// What a service calls stays there, and a contract that changes tells whom it touches.
#[sqlx::test(migrations = false)]
async fn what_a_service_relies_on_stays(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette, site) = ready(&pool, &db).await;
    let other = module("claims", "Réclamations", &["base", "postal"]);
    recette.ok("POST", MODULES, other).await;
    let mut far = find("/search");
    far["module"] = json!("claims");
    let made = recette.ok("POST", SERVICES, far).await;
    let path = format!("{MODULES}/claims");
    let answer = recette
        .send("PUT", &path, change("Réclamations", &["base"]))
        .await;
    assert_eq!(why(&answer), refusal(409, "needs.postal", "module_in_use"));
    let uses = &answer.1["error"]["uses"];
    assert_eq!(uses[0]["service"]["fr"], "Trouver une adresse", "{uses}");

    let contracts = recette.ok("GET", "/services/contracts", Value::Null).await;
    let contract = contracts["contracts"][0]["id"].as_str().unwrap();
    let path = format!("{SERVICES}/contracts/{contract}");
    let answer = recette.send("DELETE", &path, Value::Null).await;
    assert_eq!(why(&answer), refusal(409, "-", "setting_used"));
    assert_eq!(answer.1["error"]["used_by"][0]["id"], made["id"]);
    recette.ok("DELETE", &at(&made), Value::Null).await;
    recette.ok("DELETE", &path, Value::Null).await;
    assert_eq!(site.calls(), 0);
}
