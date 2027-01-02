//! What other programs send to the tenant: who is let in, what is kept of a message, and
//! what everyone else is told.

use std::time::{Duration, Instant};

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{HeaderMap, Request, StatusCode};
use chrono::Utc;
use hmac::{Hmac, KeyInit, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

use crate::batches::{norelia, open};
use crate::common::{Client, as_tenant, db, inside};
use crate::copies::Company;
use crate::modules::{hugo, refusal, why};
use crate::objects::id;
use crate::removal::ended_batch;
use crate::services::everywhere;
use crate::updates::{ended, update_of};
use crate::users::tenant;
use crate::webhooks::SHOP;

pub const SERVICES: &str = "/webhooks/services";
pub const SECRET: &str = "the secret that the shop has";

fn hmac_proof(changes: Value) -> Value {
    let mut proof = json!({ "kind": "hmac", "algorithm": "sha256", "signed": "body",
        "separator": ".", "encoding": "hex", "header": "X-Signature", "prefix": "sha256=",
        "timestamp_header": "X-Timestamp" });
    for (key, value) in changes.as_object().unwrap() {
        proof[key] = value.clone();
    }
    proof
}

fn reception(proof: &Value) -> Value {
    json!({ "method_source": "field", "method_name": "_type", "proof": proof })
}

/// A service whose contract is a file of the space, of this name.
pub async fn service(client: &Client, name: &str, changes: Value) -> Value {
    let file = json!({ "name": format!("{name}.yaml"), "text": SHOP });
    let put = client.ok("POST", "/webhooks/contracts", file).await;
    let mut input = json!({ "name": name, "personal": {},
        "exposed": ["commande.creee", "client.modifie"],
        "source": { "from": "space", "contract_id": put["id"] },
        "reception": reception(&hmac_proof(json!({}))) });
    for (key, value) in changes.as_object().unwrap() {
        input[key] = value.clone();
    }
    client.ok("POST", SERVICES, input).await
}

/// What to send to save a service with these changes.
pub fn with(service: &Value, changes: Value) -> Value {
    let mut input = json!({ "name": service["name"], "exposed": service["exposed"],
        "personal": service["personal"], "version": service["version"],
        "source": { "from": "space", "contract_id": service["contract_id"] } });
    for (key, value) in changes.as_object().unwrap() {
        input[key] = value.clone();
    }
    input
}

pub fn at(service: &Value, what: &str) -> String {
    format!("{SERVICES}/{}{what}", id(service))
}

async fn receiver(client: &Client, service: &Value) -> Value {
    client
        .ok("GET", &at(service, "/receiver"), Value::Null)
        .await
}

pub async fn give(client: &Client, service: &Value, secret: &str) {
    let input = json!({ "secret": secret });
    client.ok("PUT", &at(service, "/secret"), input).await;
}

/// Another program, that knows an address and a secret.
#[derive(Clone)]
pub struct Shop {
    app: Router,
    token: String,
    secret: String,
}

pub struct Answer {
    pub status: u16,
    pub headers: HeaderMap,
    pub body: Value,
}

impl Shop {
    pub async fn of(client: &Client, service: &Value, secret: &str) -> Self {
        let token = receiver(client, service).await["token"].clone();
        Self {
            app: client.app.clone(),
            token: token.as_str().unwrap().to_owned(),
            secret: secret.to_owned(),
        }
    }

    async fn post(&self, body: impl Into<Body>, headers: &[(&str, &str)]) -> Answer {
        let uri = format!("/api/incoming/webhooks/{}", self.token);
        let mut request = Request::post(uri);
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let request = request.body(body.into()).unwrap();
        let response = self.app.clone().oneshot(request).await.unwrap();
        let (status, headers) = (response.status().as_u16(), response.headers().clone());
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        Answer {
            status,
            headers,
            body,
        }
    }

    fn sign(&self, parts: &[&[u8]]) -> String {
        let mut code = <Hmac<Sha256> as KeyInit>::new_from_slice(self.secret.as_bytes()).unwrap();
        parts.iter().for_each(|part| code.update(part));
        format!("sha256={}", hex::encode(code.finalize().into_bytes()))
    }

    /// Signed as the service asks.
    pub async fn send(&self, body: &str) -> Answer {
        let signature = self.sign(&[body.as_bytes()]);
        self.post(body.to_owned(), &[("x-signature", &signature)])
            .await
    }

    pub async fn kept(&self, body: &str) -> String {
        let answer = self.send(body).await;
        assert_eq!(answer.status, 200, "{}", answer.body);
        answer.body["event_id"].as_str().unwrap().to_owned()
    }
}

pub const ORDER: &str = r#"{ "_type": "commande.creee", "numero": "C-2026-118",
    "client": { "email": "claire.morvan@example.com", "nom": "Claire Morvan" },
    "lignes": [{ "quantite": 12 }], "total": 1234567890123456789.120, "note": null }"#;

pub async fn event(client: &Client, id: &str) -> Value {
    client
        .ok("GET", &format!("/events/{id}"), Value::Null)
        .await
}

pub async fn received(client: &Client, filter: &str) -> Vec<Value> {
    let path = format!("/events?object=incoming{filter}");
    let all = client.ok("GET", &path, Value::Null).await;
    all.as_array().unwrap().clone()
}

/// Norelia, and a copy of it where the settings are being changed.
pub async fn ready(pool: &PgPool) -> (Company, Value, Client) {
    let db = db(pool).await;
    let norelia = norelia(&db).await;
    let copy = norelia.copy(norelia.input("Recette")).await;
    let recette = norelia.within(&copy);
    open(&recette).await;
    (norelia, copy, recette)
}

#[sqlx::test(migrations = false)]
async fn a_message_becomes_an_event(pool: PgPool) {
    let (_, _, recette) = ready(&pool).await;
    let made = service(&recette, "Boutique Paris", json!({})).await;
    assert_eq!(made["sender"], "boutique-paris");
    assert_eq!(made["contract_key"], "boutique-paris");
    give(&recette, &made, SECRET).await;
    let shop = Shop::of(&recette, &made, SECRET).await;

    let body = ORDER.replace(
        "\"note\": null",
        r#""_method": "mine", "_sender": "me", "_external_id": "x""#,
    );
    let kept = shop.kept(&body).await;
    let shown = event(&recette, &kept).await;
    assert_eq!(shown["event"], "incoming.boutique-paris/v1/commande.creee");
    assert_eq!(shown["actor"], "sender:boutique-paris");
    assert_eq!(shown["object_id"], Value::Null);
    let told = json!({ "service_id": made["id"], "sender": "boutique-paris",
        "contract_id": "boutique-paris", "contract_version": "v1",
        "version_from": null, "method": "commande.creee", "error": null,
        "identifying": false, "identifier_personal": false,
        // No transaction does anything with it.
        "processing": false, "processed": false, "abandoned": false, "warned": false });
    let about = |shown: &Value| {
        let mut incoming = shown["incoming"].clone();
        let retention = incoming.as_object_mut().unwrap().remove("retention");
        (incoming, retention.unwrap())
    };
    // The contract does not describe all of it.
    let (incoming, retention) = about(&shown);
    assert_eq!(incoming, told);
    assert_eq!(retention["action"], "anonymise");

    // All that came, and what the CRM adds instead of what the sender wrote there.
    let held = &shown["received"];
    assert_eq!(held["_event_id"], kept);
    assert_eq!(held["_sender"], "boutique-paris");
    assert_eq!(held["_contract_id"], "boutique-paris");
    assert_eq!(held["_contract_version"], "v1");
    assert_eq!(held["_method"], "commande.creee");
    assert_eq!(held["_source"], "boutique-paris/v1/commande.creee");
    assert_eq!(held["_type"], "commande.creee");
    assert_eq!(held["numero"], "C-2026-118");
    assert_eq!(held["client"]["nom"], "Claire Morvan");
    assert_eq!(held.as_object().unwrap().len(), 12, "{held}");
    let when = held["_integrated_at"].as_str().unwrap();
    assert_eq!(when.len(), "2026-12-30T11:00:00.000Z".len());
    let when: chrono::DateTime<Utc> = when.parse().unwrap();
    assert!((Utc::now() - when).num_seconds().abs() < 60);
    // Each number as it was written.
    let own = inside(&pool, "Recette").await;
    let total: String = sqlx::query_scalar("SELECT content ->> 'total' FROM kernel.incoming")
        .fetch_one(&own)
        .await
        .unwrap();
    assert_eq!(total, "1234567890123456789.120");

    // The same one again is another event. What reacts to the CRM has none of them.
    let again = shop.kept(ORDER).await;
    assert_ne!(again, kept);
    assert_eq!(received(&recette, "").await.len(), 2);
    let waiting: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM kernel.deliveries d
         JOIN kernel.events e ON e.id = d.event_id WHERE e.object_type = 'incoming'",
    )
    .fetch_one(&own)
    .await
    .unwrap();
    assert_eq!(waiting, 0);

    // The catalogue shows the last one.
    let example = recette
        .ok(
            "GET",
            "/events/catalogue/incoming.boutique-paris%2Fv1%2Fcommande.creee",
            Value::Null,
        )
        .await;
    assert_eq!(example["id"], again);
    assert_eq!(example["content"]["numero"], "C-2026-118");
    let counts = recette.ok("GET", "/events/counts", Value::Null).await;
    assert_eq!(counts["incoming.boutique-paris/v1/commande.creee"], 2);

    // It can be erased: the line of the journal stays.
    sqlx::query("UPDATE kernel.incoming SET content = NULL WHERE event_id = $1::uuid")
        .bind(&kept)
        .execute(&own)
        .await
        .unwrap();
    let shown = event(&recette, &kept).await;
    assert_eq!(shown["received"], Value::Null);
    assert_eq!(about(&shown), (told, retention));
}

/// Whatever listens, by its kinds or by choosing.
#[sqlx::test(migrations = false)]
async fn nothing_that_reacts_to_the_crm_is_told(pool: PgPool) {
    let (_, _, recette) = ready(&pool).await;
    let made = service(&recette, "Boutique", json!({})).await;
    give(&recette, &made, SECRET).await;
    let shop = Shop::of(&recette, &made, SECRET).await;
    let own = inside(&pool, "Recette").await;
    sqlx::raw_sql(
        "CREATE FUNCTION public.everything(text) RETURNS boolean LANGUAGE sql AS 'SELECT true';
         INSERT INTO kernel.listeners (name, kinds, chosen_by) VALUES
             ('test.all', '{}', 'public.everything'::regproc::text),
             ('test.one', '{incoming.boutique/v1/commande.creee}', NULL)",
    )
    .execute(&own)
    .await
    .unwrap();
    shop.kept(ORDER).await;
    let waiting: i64 =
        sqlx::query_scalar("SELECT count(*) FROM kernel.deliveries WHERE listener LIKE 'test.%'")
            .fetch_one(&own)
            .await
            .unwrap();
    assert_eq!(waiting, 0);
}

#[sqlx::test(migrations = false)]
async fn whoever_proves_nothing_is_told_nothing(pool: PgPool) {
    let (_, _, recette) = ready(&pool).await;
    let made = service(&recette, "Boutique", json!({})).await;
    let shop = Shop::of(&recette, &made, SECRET).await;
    let refused = async |shop: &Shop, signature: Option<&str>| {
        let start = Instant::now();
        let headers: Vec<_> = signature
            .map(|one| ("x-signature", one))
            .into_iter()
            .collect();
        let answer = shop.post(ORDER, &headers).await;
        assert!(start.elapsed() >= Duration::from_millis(250));
        assert_eq!(answer.status, 401);
        assert_eq!(answer.body, json!({ "error": { "code": "unauthorized" } }));
        let mut names: Vec<_> = answer.headers.keys().map(|name| name.to_string()).collect();
        names.sort();
        names
    };
    let good = shop.sign(&[ORDER.as_bytes()]);
    // Nobody gave it a secret yet.
    let first = refused(&shop, Some(&good)).await;
    let state = receiver(&recette, &made).await;
    assert_eq!(state["given_at"], Value::Null);
    assert_eq!(state["refused"]["last_reason"], "no_secret");

    give(&recette, &made, SECRET).await;
    let wrong = good.replace(&good[10..11], if &good[10..11] == "0" { "1" } else { "0" });
    for signature in [
        None,
        Some(wrong.as_str()),
        Some("sha256="),
        Some(&good[7..]),
    ] {
        assert_eq!(refused(&shop, signature).await, first);
    }
    // An address that leads nowhere.
    let lost = Shop {
        token: format!("whk_{}", "0".repeat(64)),
        ..shop.clone()
    };
    assert_eq!(refused(&lost, Some(&good)).await, first);

    // Nothing of it in the events, and only a number for the administrator.
    assert!(received(&recette, "").await.is_empty());
    let state = receiver(&recette, &made).await;
    assert_eq!(state["refused"]["today"], 5);
    assert_eq!(state["refused"]["last_reason"], "proof");
    assert!(state["refused"]["last_at"].is_string());

    // On the bytes as they came: even what changes nothing to what it says.
    let changed = ORDER.replace("C-2026-118", "C-2026-119");
    let spaced = format!("{ORDER} ");
    for body in [changed, spaced] {
        let answer = shop.post(body, &[("x-signature", &good)]).await;
        assert_eq!(answer.status, 401);
    }
    shop.kept(ORDER).await;

    // Too many in a row: a while to wait, for this one only.
    for _ in 0..10 {
        refused(&shop, None).await;
    }
    let answer = shop.post(ORDER, &[("x-signature", &good)]).await;
    assert_eq!(answer.status, 429);
    assert_eq!(answer.headers["retry-after"], "1");
    let other = service(&recette, "Atelier", json!({})).await;
    give(&recette, &other, SECRET).await;
    Shop::of(&recette, &other, SECRET).await.kept(ORDER).await;
    tokio::time::sleep(Duration::from_millis(1100)).await;
    shop.kept(ORDER).await;
}

#[sqlx::test(migrations = false)]
async fn a_secret_is_given_and_never_shown(pool: PgPool) {
    let (norelia, _, recette) = ready(&pool).await;
    let made = service(&recette, "Boutique", json!({})).await;
    let path = at(&made, "/secret");
    for (secret, reason) in [
        ("", "required"),
        ("short", "secret_too_short"),
        ("with\na line that is long", "forbidden_character"),
    ] {
        let answer = recette
            .send("PUT", &path, json!({ "secret": secret }))
            .await;
        assert_eq!(why(&answer), refusal(422, "secret", reason), "{secret}");
    }
    give(&recette, &made, SECRET).await;
    let shop = Shop::of(&recette, &made, SECRET).await;
    shop.kept(ORDER).await;
    let state = receiver(&recette, &made).await;
    assert_eq!(state["proof_kind"], "hmac");
    assert_eq!(state["copy"], true);
    assert!(state["given_at"].is_string());

    // Another one: the same sender, and the former no longer opens.
    let other = "another secret for the shop";
    give(&recette, &made, other).await;
    assert_eq!(shop.send(ORDER).await.status, 401);
    let shop = Shop {
        secret: other.to_owned(),
        ..shop
    };
    let kept = shop.kept(ORDER).await;
    assert_eq!(
        event(&recette, &kept).await["received"]["_sender"],
        "boutique"
    );

    // A secret to sign with never goes into a header.
    let key = json!({ "kind": "api_key", "header": "Authorization", "prefix": "Bearer" });
    let input = with(&made, json!({ "reception": reception(&key) }));
    let saved = recette.ok("PUT", &at(&made, ""), input).await;
    assert_eq!(saved["proof"], key);
    let shown = [("authorization", format!("Bearer {other}"))];
    let shown = [(shown[0].0, shown[0].1.as_str())];
    assert_eq!(shop.post(ORDER, &shown).await.status, 401);
    assert_eq!(
        receiver(&recette, &made).await["refused"]["last_reason"],
        "no_secret"
    );
    give(&recette, &made, other).await;
    assert_eq!(shop.post(ORDER, &shown).await.status, 200);
    let wrong = [("authorization", "Bearer another secret for the shoq")];
    assert_eq!(shop.post(ORDER, &wrong).await.status, 401);

    // Neither the settings, nor the history, nor the journal, nor what the API says.
    let id: Uuid = recette.tenant.as_ref().unwrap().parse().unwrap();
    let mut system = as_tenant(&pool, id).await;
    let mut own = inside(&pool, "Recette").await.acquire().await.unwrap();
    for hidden in [SECRET, other, "sha256=", "Bearer another"] {
        for database in [&mut *system, &mut *own] {
            let found = everywhere(database, hidden).await;
            let setting = |table: &String| table.starts_with("webhooks.services");
            let found: Vec<_> = found.iter().filter(|table| !setting(table)).collect();
            assert!(found.is_empty(), "{hidden} {found:?}");
        }
    }
    let token = everywhere(&mut system, &shop.token).await;
    assert_eq!(token, ["system.receiver_keys"]);
    drop(system);
    for path in [
        "/events",
        "/webhooks",
        &at(&made, ""),
        &at(&made, "/receiver"),
    ] {
        let told = recette.ok("GET", path, Value::Null).await.to_string();
        assert!(!told.contains(other) && !told.contains(SECRET), "{path}");
    }
    let events = recette
        .ok("GET", "/events?object=receiver", Value::Null)
        .await;
    let kinds: Vec<_> = (events.as_array().unwrap().iter())
        .map(|one| one["event"].as_str().unwrap())
        .collect();
    let given = "receiver.secret_given";
    assert_eq!(kinds, [given, given, given, "receiver.created"]);

    // Nobody but an administrator, nor from another tenant.
    let (hugo, _) = hugo(&recette, json!(["schemas.create_modules"])).await;
    let receiver = at(&made, "/receiver");
    assert_eq!(hugo.status("GET", &receiver, Value::Null).await, 403);
    let input = json!({ "secret": SECRET });
    assert_eq!(hugo.status("PUT", &path, input.clone()).await, 403);
    let claire = &norelia.client;
    assert_eq!(claire.status("GET", &receiver, Value::Null).await, 404);
    assert_eq!(claire.status("PUT", &path, input).await, 404);
}

#[sqlx::test(migrations = false)]
async fn a_signed_time_is_recent(pool: PgPool) {
    let (_, _, recette) = ready(&pool).await;
    let proof = hmac_proof(json!({ "signed": "timestamp_body" }));
    let made = service(
        &recette,
        "Boutique",
        json!({ "reception": reception(&proof) }),
    )
    .await;
    give(&recette, &made, SECRET).await;
    let shop = Shop::of(&recette, &made, SECRET).await;
    let now = Utc::now().timestamp();
    for (time, status) in [(now, 200), (now - 400, 401), (now + 400, 401)] {
        let time = time.to_string();
        let signature = shop.sign(&[time.as_bytes(), b".", ORDER.as_bytes()]);
        let headers = [("x-signature", signature.as_str()), ("x-timestamp", &time)];
        assert_eq!(shop.post(ORDER, &headers).await.status, status);
    }
    let state = receiver(&recette, &made).await;
    assert_eq!(state["refused"]["last_reason"], "time");
    assert_eq!(state["refused"]["today"], 2);
    assert_eq!(received(&recette, "").await.len(), 1);
}

#[sqlx::test(migrations = false)]
async fn a_message_says_which_method_it_is(pool: PgPool) {
    let (_, _, recette) = ready(&pool).await;
    let made = service(&recette, "Boutique", json!({})).await;
    give(&recette, &made, SECRET).await;
    let shop = Shop::of(&recette, &made, SECRET).await;
    let error = async |kept: &str| event(&recette, kept).await;

    // Nobody knows which one: kept, in error, with what is known.
    let long = format!(r#"{{ "_type": "{}" }}"#, "x".repeat(300));
    for (body, expected) in [
        (
            r#"{ "numero": "1" }"#,
            json!({ "reason": "method_missing" }),
        ),
        (r#"{ "_type": 3 }"#, json!({ "reason": "method_missing" })),
        (
            r#"{ "_type": "commande.perdue" }"#,
            json!({ "reason": "method_unknown", "method": "commande.perdue" }),
        ),
        (
            &long,
            json!({ "reason": "method_unknown", "method": "x".repeat(200) }),
        ),
    ] {
        let kept = shop.kept(body).await;
        let shown = error(&kept).await;
        assert_eq!(shown["event"], "incoming.unknown");
        assert_eq!(shown["incoming"]["error"], expected);
        let held = &shown["received"];
        assert_eq!(held["_event_id"], kept);
        assert_eq!(held["_sender"], "boutique");
        assert_eq!(held["_contract_id"], "boutique");
        assert!(held["_integrated_at"].is_string());
        for empty in ["_contract_version", "_method", "_source"] {
            assert_eq!(held[empty], Value::Null);
            assert!(held.as_object().unwrap().contains_key(empty));
        }
    }

    // Known, and not exposed: refused, and the sender knows why.
    let answer = shop.send(r#"{ "_type": "commande.annulee" }"#).await;
    assert_eq!(answer.status, 422);
    assert_eq!(answer.body["error"]["reason"], "method_not_exposed");
    assert_eq!(received(&recette, "").await.len(), 4);
    let state = receiver(&recette, &made).await;
    assert_eq!(state["refused"]["last_reason"], "not_exposed");

    // In another field, then in a header.
    let mut asked = reception(&hmac_proof(json!({})));
    asked["method_name"] = json!("topic");
    let input = with(&made, json!({ "reception": asked }));
    let saved = recette.ok("PUT", &at(&made, ""), input).await;
    let body = r#"{ "topic": "client.modifie", "email": "a@example.com" }"#;
    let shown = error(&shop.kept(body).await).await;
    assert_eq!(shown["incoming"]["method"], "client.modifie");
    assert_eq!(shown["incoming"]["error"], Value::Null);
    asked["method_source"] = json!("header");
    asked["method_name"] = json!("X Topic");
    let input = with(&saved, json!({ "reception": asked }));
    let answer = recette.send("PUT", &at(&made, ""), input).await;
    assert_eq!(why(&answer), refusal(422, "method_name", "header_format"));
    asked["method_name"] = json!("X-Topic");
    let input = with(&saved, json!({ "reception": asked }));
    recette.ok("PUT", &at(&made, ""), input).await;
    let body = r#"{ "email": "a@example.com" }"#;
    let signature = shop.sign(&[body.as_bytes()]);
    let headers = [
        ("x-signature", signature.as_str()),
        ("x-topic", "client.modifie"),
    ];
    let answer = shop.post(body, &headers).await;
    let shown = error(answer.body["event_id"].as_str().unwrap()).await;
    assert_eq!(shown["received"]["_method"], "client.modifie");
    let shown = error(&shop.kept(body).await).await;
    assert_eq!(shown["incoming"]["error"]["reason"], "method_missing");
}

#[sqlx::test(migrations = false)]
async fn what_is_not_as_the_contract_says_is_kept_in_error(pool: PgPool) {
    let (_, _, recette) = ready(&pool).await;
    let made = service(&recette, "Boutique", json!({})).await;
    give(&recette, &made, SECRET).await;
    let shop = Shop::of(&recette, &made, SECRET).await;
    let body = r#"{ "_type": "commande.creee", "client": { "nom": 3 },
                    "lignes": [{ "quantite": 1 }, { "quantite": "deux" }] }"#;
    let kept = shop.kept(body).await;
    let shown = event(&recette, &kept).await;
    assert_eq!(shown["event"], "incoming.boutique/v1/commande.creee");
    let faults = json!([
        { "field": "numero", "wrong": "missing" },
        { "field": "client.email", "wrong": "missing" },
        { "field": "client.nom", "wrong": "type" },
        { "field": "lignes[1].quantite", "wrong": "type" },
    ]);
    let error = json!({ "reason": "off_contract", "faults": faults });
    assert_eq!(shown["incoming"]["error"], error);
    assert_eq!(shown["received"]["lignes"][1]["quantite"], "deux");
    assert_eq!(shown["received"]["_method"], "commande.creee");
    // It is no example of what the event holds.
    let path = "/events/catalogue/incoming.boutique%2Fv1%2Fcommande.creee";
    assert_eq!(recette.ok("GET", path, Value::Null).await, Value::Null);
}

#[sqlx::test(migrations = false)]
async fn what_is_no_message_is_refused(pool: PgPool) {
    let (_, _, recette) = ready(&pool).await;
    let made = service(&recette, "Boutique", json!({})).await;
    give(&recette, &made, SECRET).await;
    let shop = Shop::of(&recette, &made, SECRET).await;
    let deep = format!("{{\"a\":{}{}}}", "[".repeat(100), "]".repeat(100));
    for body in [
        "",
        "commande",
        "[]",
        "3",
        "{\"a\": 1,}",
        "{\"a\": 1, \"a\": 2}",
        "{\"a\": \"\\u0000\"}",
        "{\"a\": \"\\ud800\"}",
        "{\"a\": 1e-20000}",
        &deep,
    ] {
        let answer = shop.send(body).await;
        assert_eq!(answer.status, 400, "{body} {}", answer.body);
        assert_eq!(answer.body["error"]["reason"], "message_unreadable");
    }
    let state = receiver(&recette, &made).await;
    assert_eq!(state["refused"]["last_reason"], "unreadable");

    // Too large: said before anything is looked at, to anyone.
    let large = format!("{{\"a\": \"{}\"}}", "x".repeat(1024 * 1024));
    let chunks = || {
        let chunks = large.as_bytes().chunks(64 * 1024).map(<[u8]>::to_vec);
        let chunks: Vec<std::io::Result<Vec<u8>>> = chunks.map(Ok).collect();
        Body::from_stream(futures_util::stream::iter(chunks))
    };
    let lost = Shop {
        token: "whk_0".to_owned(),
        ..shop.clone()
    };
    for shop in [&shop, &lost] {
        for body in [Body::from(large.clone()), chunks()] {
            let answer = shop.post(body, &[]).await;
            assert_eq!(answer.status, 413);
            assert_eq!(answer.body["error"]["reason"], "message_too_large");
        }
    }
    let announced = [("content-length", "9999999999")];
    assert_eq!(shop.post(Body::empty(), &announced).await.status, 413);
    let state = receiver(&recette, &made).await;
    assert_eq!(state["refused"]["last_reason"], "too_large");
    assert!(received(&recette, "").await.is_empty());
    // Just what there can be.
    let most = format!("{{\"a\":\"{}\"}}", "x".repeat(1024 * 1024 - 8));
    shop.kept(&most).await;
}

#[sqlx::test(migrations = false)]
async fn two_services_have_the_same_contract(pool: PgPool) {
    let (_, _, recette) = ready(&pool).await;
    let paris = service(&recette, "Boutique Paris", json!({ "sender": "paris" })).await;
    let source = json!({ "from": "space", "contract_id": paris["contract_id"] });
    let lyon = json!({ "name": "Boutique Lyon", "exposed": ["commande.creee"], "personal": {},
        "source": source, "sender": "paris", "reception": reception(&hmac_proof(json!({}))) });
    let answer = recette.send("POST", SERVICES, lyon.clone()).await;
    assert_eq!(why(&answer), refusal(409, "sender", "sender_taken"));
    for wrong in ["", "Lyon", "a b"] {
        let mut input = lyon.clone();
        input["sender"] = json!(wrong);
        let answer = recette.send("POST", SERVICES, input).await;
        assert_eq!(why(&answer), refusal(422, "sender", "sender_format"));
    }
    let mut input = lyon.clone();
    input["sender"] = json!("lyon");
    let lyon = recette.ok("POST", SERVICES, input).await;
    give(&recette, &paris, SECRET).await;
    give(&recette, &lyon, "the one that Lyon has").await;
    let at_paris = Shop::of(&recette, &paris, SECRET).await;
    let at_lyon = Shop::of(&recette, &lyon, "the one that Lyon has").await;
    assert_ne!(at_paris.token, at_lyon.token);
    at_paris.kept(ORDER).await;
    at_lyon.kept(ORDER).await;
    // The secret of one does not open the address of the other.
    let crossed = Shop {
        token: at_lyon.token.clone(),
        ..at_paris.clone()
    };
    assert_eq!(crossed.send(ORDER).await.status, 401);

    let sources = recette.ok("GET", "/events/incoming", Value::Null).await;
    let source = |sender: &str, contract: &str| {
        json!({ "sender": sender, "contract_id": contract, "contract_version": "v1",
                "method": "commande.creee" })
    };
    let expected = json!([
        source("lyon", "boutique-lyon"),
        source("paris", "boutique-paris")
    ]);
    assert_eq!(sources, expected);
    for (filter, count) in [
        ("&sender=paris", 1),
        ("&contract=boutique-lyon", 1),
        ("&version=v1", 2),
        ("&method=commande.creee", 2),
        ("&method=commande.creee&sender=lyon", 1),
        ("&method=client.modifie", 0),
        ("&sender=paris&contract=boutique-lyon", 0),
    ] {
        assert_eq!(received(&recette, filter).await.len(), count, "{filter}");
    }
    // Without the object too, and nothing of the rest of the journal.
    let all = recette.ok("GET", "/events?sender=paris", Value::Null).await;
    assert_eq!(all.as_array().unwrap().len(), 1);

    // What changes for one changes nothing for the other, nor its name what it says.
    let changes = json!({ "name": "Boutique de la Seine", "exposed": [] });
    let saved = recette
        .ok("PUT", &at(&paris, ""), with(&paris, changes))
        .await;
    assert_eq!(saved["sender"], "paris");
    assert_eq!(saved["contract_key"], "boutique-paris");
    assert_eq!(saved["proof"], paris["proof"]);
    assert_eq!(at_paris.send(ORDER).await.status, 422);
    at_lyon.kept(ORDER).await;

    // Its keys are never given to another one, even once it has others, or is gone.
    let input = with(&saved, json!({ "sender": "seine" }));
    let saved = recette.ok("PUT", &at(&paris, ""), input).await;
    let input = with(&lyon, json!({ "sender": "paris" }));
    let answer = recette.send("PUT", &at(&lyon, ""), input).await;
    assert_eq!(why(&answer), refusal(409, "sender", "sender_taken"));
    let input = with(&saved, json!({ "sender": "paris" }));
    recette.ok("PUT", &at(&paris, ""), input).await;
    recette.ok("DELETE", &at(&paris, ""), Value::Null).await;
    assert_eq!(at_paris.send(ORDER).await.status, 401);
    let input = with(&lyon, json!({ "sender": "paris" }));
    let answer = recette.send("PUT", &at(&lyon, ""), input).await;
    assert_eq!(why(&answer), refusal(409, "sender", "sender_taken"));
    let again = json!({ "name": "Boutique Paris", "exposed": [], "personal": {},
        "source": { "from": "space", "contract_id": lyon["contract_id"] } });
    let again = recette.ok("POST", SERVICES, again).await;
    assert_eq!(again["contract_key"], "boutique-paris-2");
    assert_eq!(again["sender"], "boutique-paris");
    // What was received stays.
    assert_eq!(received(&recette, "&sender=paris").await.len(), 1);
}

#[sqlx::test(migrations = false)]
async fn each_environment_has_its_own_address(pool: PgPool) {
    let (norelia, copy, recette) = ready(&pool).await;
    let made = service(&recette, "Boutique", json!({})).await;
    give(&recette, &made, SECRET).await;
    let test = Shop::of(&recette, &made, SECRET).await;
    test.kept(ORDER).await;
    let version = ended_batch(&recette).await;
    // Still received once the settings are locked.
    test.kept(ORDER).await;
    let claire = &norelia.client;
    let input = json!({ "version": version, "choices": {} });
    claire.ok("POST", &update_of(&copy), input).await;
    let shown = ended(claire).await;
    assert_eq!(shown["update"]["failure"], Value::Null, "{shown}");

    // The production has the service, and neither the address, nor the secret, nor what
    // came to the copy.
    let state = receiver(claire, &made).await;
    assert_eq!(state["copy"], false);
    assert_eq!(state["given_at"], Value::Null);
    assert_ne!(state["token"], test.token);
    assert!(received(claire, "").await.is_empty());
    // Its settings are locked: its secret is given all the same.
    let input = with(&made, json!({ "name": "Autre" }));
    assert_eq!(claire.status("PUT", &at(&made, ""), input).await, 409);
    give(claire, &made, "the one of the production").await;
    let real = Shop::of(claire, &made, "the one of the production").await;
    let kept = real.kept(ORDER).await;
    assert_eq!(received(&recette, "").await.len(), 2);
    assert_eq!(received(claire, "").await.len(), 1);
    assert_eq!(
        recette
            .status("GET", &format!("/events/{kept}"), Value::Null)
            .await,
        404
    );

    // A new copy takes none of it.
    let other = norelia.copy(norelia.input("Essai")).await;
    let essai = norelia.within(&other);
    assert!(received(&essai, "").await.is_empty());
    let state = receiver(&essai, &made).await;
    assert_eq!(state["given_at"], Value::Null);
    assert!(![&test.token, &real.token].contains(&&state["token"].as_str().unwrap().to_owned()));

    // Nothing of it in git.
    let git = &norelia.git;
    let all = git.git("norelia", &["log", "-p", "--all"]).await;
    assert!(all.contains("X-Signature"));
    for hidden in [
        SECRET,
        "the one of the production",
        &test.token,
        &real.token,
        "Morvan",
    ] {
        assert!(!all.contains(hidden), "{hidden}");
    }

    // Once the service is gone with a version, so is its address.
    open(&recette).await;
    recette.ok("DELETE", &at(&made, ""), Value::Null).await;
    let version = ended_batch(&recette).await;
    let input = json!({ "version": version, "choices": {} });
    claire.ok("POST", &update_of(&copy), input).await;
    let shown = ended(claire).await;
    assert_eq!(shown["update"]["failure"], Value::Null, "{shown}");
    assert_eq!(real.send(ORDER).await.status, 401);
    let mut system = as_tenant(&pool, norelia.id).await;
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM system.receivers")
        .fetch_one(&mut *system)
        .await
        .unwrap();
    assert_eq!(left, 0);
}

#[sqlx::test(migrations = false)]
async fn nothing_is_kept_while_a_version_is_put_there(pool: PgPool) {
    let (_, _, recette) = ready(&pool).await;
    let made = service(&recette, "Boutique", json!({})).await;
    give(&recette, &made, SECRET).await;
    let shop = Shop::of(&recette, &made, SECRET).await;
    let own = inside(&pool, "Recette").await;
    let waits = "UPDATE kernel.settings_lock SET update_id = gen_random_uuid()";
    sqlx::query(waits).execute(&own).await.unwrap();
    let answer = shop.send(ORDER).await;
    assert_eq!(answer.status, 503);
    assert_eq!(answer.headers["retry-after"], "30");
    let goes_on = "UPDATE kernel.settings_lock SET update_id = NULL";
    sqlx::query(goes_on).execute(&own).await.unwrap();
    shop.kept(ORDER).await;
    assert_eq!(received(&recette, "").await.len(), 1);
}

#[sqlx::test(migrations = false)]
async fn a_lot_at_once_does_not_stop_the_others(pool: PgPool) {
    let (_, _, recette) = ready(&pool).await;
    let made = service(&recette, "Boutique", json!({})).await;
    give(&recette, &made, SECRET).await;
    let shop = Shop::of(&recette, &made, SECRET).await;
    let mut sent = tokio::task::JoinSet::new();
    for _ in 0..60 {
        let shop = shop.clone();
        sent.spawn(async move { shop.send(ORDER).await.status });
    }
    // Someone works meanwhile.
    for _ in 0..5 {
        let start = Instant::now();
        recette.ok("GET", "/webhooks", Value::Null).await;
        assert!(
            start.elapsed() < Duration::from_secs(2),
            "{:?}",
            start.elapsed()
        );
    }
    let statuses = sent.join_all().await;
    let kept = statuses.iter().filter(|status| **status == 200).count();
    // The others are told to try again, and nothing is lost in silence.
    assert!(statuses.iter().all(|status| [200, 503].contains(status)));
    assert!(kept > 0);
    let own = inside(&pool, "Recette").await;
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM kernel.incoming")
        .fetch_one(&own)
        .await
        .unwrap();
    assert_eq!(count, i64::try_from(kept).unwrap());
}

#[sqlx::test(migrations = false)]
async fn only_what_is_sent_is_listened_to(pool: PgPool) {
    let (_, _, recette) = ready(&pool).await;
    let made = service(&recette, "Boutique", json!({})).await;
    let token = receiver(&recette, &made).await["token"].clone();
    let path = format!("/incoming/webhooks/{}", token.as_str().unwrap());
    let answer = recette.send("GET", &path, Value::Null).await;
    assert_eq!(answer.0, StatusCode::METHOD_NOT_ALLOWED);
}

#[sqlx::test(migrations = false)]
async fn two_companies_never_receive_the_same_message(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = norelia(&db).await.client;
    let (_, kerlann) = tenant(&db, &norelia.app, "Kerlann", "ada@kerlann.example").await;
    let (mut shops, mut services) = (Vec::new(), Vec::new());
    // Alike in everything, but for their secrets.
    for (client, secret) in [
        (&norelia, SECRET),
        (&kerlann, "the secret of the other shop"),
    ] {
        let made = service(client, "Boutique Paris", json!({})).await;
        give(client, &made, secret).await;
        shops.push(Shop::of(client, &made, secret).await);
        services.push(made);
    }
    let kept = shops[0].kept(ORDER).await;
    assert_eq!(received(&norelia, "").await.len(), 1);
    assert_eq!(received(&kerlann, "").await.len(), 0);
    let path = format!("/events/{kept}");
    let (status, _) = kerlann.send("GET", &path, Value::Null).await;
    assert_eq!(status, 404);

    // The secret of one proves nothing at the address of the other, that counts it alone.
    let wrong = Shop {
        secret: SECRET.to_owned(),
        ..shops[1].clone()
    };
    assert_eq!(wrong.send(ORDER).await.status, 401);
    assert_eq!(received(&kerlann, "").await.len(), 0);
    for (client, service, refused) in [(&norelia, 0, 0), (&kerlann, 1, 1)] {
        let receiver = receiver(client, &services[service]).await;
        assert_eq!(receiver["refused"]["today"], refused);
    }
    shops[1].kept(ORDER).await;
    assert_eq!(received(&norelia, "").await.len(), 1);
    assert_eq!(received(&kerlann, "").await.len(), 1);
}
