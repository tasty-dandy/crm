//! Languages opened by a tenant, chosen by its members, and used for names.

use axum::Router;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::common::{Client, app, db};

const CULTURES: &str = "/tenant/cultures";
const PASSWORD: &str = "a long enough password";

async fn sign_in(app: &Router, path: &str, body: Value) -> Client {
    let mut client = Client {
        app: app.clone(),
        token: String::new(),
        tenant: None,
    };
    let session = client.ok("POST", path, body).await;
    client.token = session["token"].as_str().unwrap().to_owned();
    client.tenant = session["tenants"][0]["id"].as_str().map(str::to_owned);
    client
}

/// Ada administers a tenant created in the given culture.
async fn administrator(app: &Router, culture: Value) -> Client {
    let ada = json!({ "name": "Ada", "email": "ada@example.com", "password": PASSWORD });
    let mut ada = sign_in(app, "/auth/setup", ada).await;
    let tenant = json!({ "name": "Norélia", "culture": culture });
    let profile = ada.create_tenant(tenant).await;
    ada.tenant = profile["tenants"][0]["id"].as_str().map(str::to_owned);
    ada
}

async fn member(app: &Router, admin: &Client) -> Client {
    let profile = admin.profile("Lecture", &["accounts.read"]).await;
    let bob = json!({ "email": "bob@example.com", "profile_id": profile["id"] });
    let invitation = admin.ok("POST", "/users/invitations", bob).await;
    let body = json!({ "token": invitation["token"], "name": "Bob", "password": PASSWORD });
    sign_in(app, "/auth/invitation", body).await
}

async fn access(client: &Client) -> Value {
    let path = format!("/auth/access/{}", client.tenant.as_ref().unwrap());
    client.ok("GET", &path, Value::Null).await
}

async fn choose(client: &Client, culture: Value) -> (u16, Value) {
    let body = json!({ "tenant_id": client.tenant, "culture": culture });
    let (status, body) = client.send("PUT", "/auth/culture", body).await;
    (status.as_u16(), body)
}

#[sqlx::test(migrations = false)]
async fn members_choose_among_those_of_their_tenant(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let ada = administrator(&app, Value::Null).await;
    let bob = member(&app, &ada).await;
    let first = access(&ada).await;
    assert_eq!(first["cultures"], json!(["fr-FR"]));
    assert_eq!(first["culture"], "fr-FR");
    assert_eq!(first["own_culture"], Value::Null);

    let open = json!({ "cultures": ["de-CH", "fr-CH", "fr-CH"], "culture": "fr-CH" });
    assert_eq!(bob.status("PUT", CULTURES, open.clone()).await, 403);
    let saved = ada.ok("PUT", CULTURES, open).await;
    let expected = json!({ "cultures": ["fr-CH", "de-CH"], "culture": "fr-CH" });
    assert_eq!(saved, expected);
    for (cultures, reference, field) in [
        (json!([]), "fr-CH", "cultures"),
        (json!(["de-CH"]), "fr-CH", "culture"),
    ] {
        let body = json!({ "cultures": cultures, "culture": reference });
        let (status, body) = ada.send("PUT", CULTURES, body).await;
        assert_eq!(status, 422);
        assert_eq!(body["error"]["field"], field);
    }
    let unknown = json!({ "cultures": ["xx-XX"], "culture": "xx-XX" });
    assert_eq!(ada.status("PUT", CULTURES, unknown).await, 422);

    let (status, chosen) = choose(&bob, json!("de-CH")).await;
    assert_eq!(status, 200);
    assert_eq!(chosen["own_culture"], "de-CH");
    assert_eq!(access(&ada).await["own_culture"], Value::Null);
    let (status, refused) = choose(&bob, json!("it-IT")).await;
    assert_eq!(status, 422);
    assert_eq!(refused["error"]["reason"], "closed_culture");

    // Closed, the choice is kept for the day it opens again.
    let french = json!({ "cultures": ["fr-CH"], "culture": "fr-CH" });
    ada.ok("PUT", CULTURES, french).await;
    let kept = access(&bob).await;
    assert_eq!(kept["cultures"], json!(["fr-CH"]));
    assert_eq!(kept["own_culture"], "de-CH");
    assert_eq!(choose(&bob, Value::Null).await.0, 200);
    assert_eq!(access(&bob).await["own_culture"], Value::Null);

    // Nobody chooses for a tenant that is not theirs.
    let elsewhere = json!({ "tenant_id": uuid::Uuid::now_v7(), "culture": "fr-CH" });
    assert_eq!(bob.status("PUT", "/auth/culture", elsewhere).await, 403);
}

#[sqlx::test(migrations = false)]
async fn the_country_is_that_of_the_language_until_one_is_chosen(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let ada = administrator(&app, json!("fr-CH")).await;
    let bob = member(&app, &ada).await;
    assert_eq!(access(&bob).await["country"], "CH");
    let belgian = json!({ "cultures": ["fr-BE"], "culture": "fr-BE" });
    ada.ok("PUT", CULTURES, belgian).await;
    assert_eq!(access(&bob).await["country"], "BE");

    let settings =
        |country: Value| json!({ "name": "Norélia", "slug": "norelia", "country": country });
    let chosen = settings(json!(" lu "));
    assert_eq!(bob.status("PUT", "/tenant", chosen.clone()).await, 403);
    let (status, refused) = ada.send("PUT", "/tenant", settings(json!("ZZ"))).await;
    assert_eq!(status, 422);
    assert_eq!(refused["error"]["field"], "country");
    assert_eq!(refused["error"]["reason"], "unknown_country");
    assert_eq!(ada.ok("PUT", "/tenant", chosen).await["country"], "LU");
    // Not given, it stays, whatever the language becomes.
    ada.ok("PUT", "/tenant", settings(Value::Null)).await;
    let swiss = json!({ "cultures": ["fr-CH"], "culture": "fr-CH" });
    ada.ok("PUT", CULTURES, swiss).await;
    assert_eq!(access(&bob).await["country"], "LU");

    let events = "/events?event=tenant.country_changed";
    let events = ada.ok("GET", events, Value::Null).await;
    assert_eq!(events.as_array().unwrap().len(), 1);
    let path = format!("/events/{}", events[0]["id"].as_str().unwrap());
    let change = &ada.ok("GET", &path, Value::Null).await["changes"][0];
    assert_eq!(change["key"], "country");
    assert_eq!(change["after"], "LU");
}

#[sqlx::test(migrations = false)]
async fn names_exist_in_the_reference_language_at_least(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let ada = administrator(&app, json!("en-GB")).await;
    assert_eq!(access(&ada).await["cultures"], json!(["en-GB"]));
    let types = "/accounts/address-types";
    let first = ada.ok("GET", types, Value::Null).await;
    assert_eq!(first[1]["labels"]["en"], "Delivery");
    assert_eq!(first[1]["labels"]["de"], "Lieferung");

    let refused = async |path: &str, body: Value| {
        let (status, body) = ada.send("POST", path, body).await;
        assert!(status.is_client_error(), "{body}");
        let error = &body["error"];
        json!([error["field"], error["reason"]])
    };
    let french = json!({ "labels": { "fr": "Siège", "en": " " } });
    assert_eq!(
        refused(types, french).await,
        json!(["labels.en", "required"])
    );
    let head = json!({ "labels": { "fr": "Siège", "en": "Head office" } });
    let list = ada.ok("POST", types, head).await;
    assert_eq!(list[3]["key"], "head_office");
    // The same name in the same language, whichever it is.
    let taken = json!({ "labels": { "en": "Registered office", "fr": "siege" } });
    assert_eq!(
        refused(types, taken).await,
        json!(["labels.fr", "value_exists"])
    );
    let elsewhere = json!({ "labels": { "en": "Siège" } });
    ada.ok("POST", types, elsewhere).await;

    let schema = ada.ok("PUT", "/schemas/tables/accounts", Value::Null).await;
    assert_eq!(schema["name"], "Accounts");
    let fields = format!("/schemas/{}/fields", schema["id"].as_str().unwrap());
    let field = |labels: Value| json!({ "key": "a", "type": "text", "labels": labels });
    let column = field(json!({ "en": "State", "fr": "Statut" }));
    assert_eq!(
        refused(&fields, column).await,
        json!(["labels.fr", "column_exists"])
    );
    // Nor two values of a list, whatever the language.
    let size = json!({ "key": "size", "type": "list", "labels": { "en": "Size" },
                       "new_list": { "labels": { "en": "Sizes", "fr": "Tailles" } } });
    ada.ok("POST", &fields, size).await;
    let values = "/schemas/lists/sizes/values";
    let small = json!({ "labels": { "en": "Small", "fr": "Petite" } });
    let small = ada.ok("POST", values, small).await;
    assert_eq!(small[0]["key"], "small");
    let medium = json!({ "labels": { "en": "Medium", "fr": "petite" } });
    assert_eq!(
        refused(values, medium).await,
        json!(["labels.fr", "value_exists"])
    );
    let again = json!({ "key": "other", "type": "list", "labels": { "en": "Other" },
                        "new_list": { "labels": { "en": "Dimensions", "fr": "tailles" } } });
    assert_eq!(
        refused(&fields, again).await,
        json!(["new_list.labels.fr", "list_exists"])
    );

    // A value changes its name, not its key.
    let account = |value: &str| json!({ "name": "ACME", "status": "prospect", "extended": { "size": value } });
    let created = ada.ok("POST", "/accounts", account("small")).await;
    assert_eq!(ada.status("POST", "/accounts", account("Small")).await, 422);
    let path = format!("{values}/{}", small[0]["id"].as_str().unwrap());
    let renamed = json!({ "labels": { "en": "Tiny" } });
    let renamed = ada.ok("PUT", &path, renamed).await;
    assert_eq!(renamed[0]["labels"], json!({ "en": "Tiny" }));
    assert_eq!(renamed[0]["key"], "small");
    let path = format!("/accounts/{}", created["id"].as_str().unwrap());
    let read = ada.ok("GET", &path, Value::Null).await;
    assert_eq!(read["extended"]["size"], "small");
}

/// Their codes, that of reference, and the one proposed.
fn currencies(answer: &Value) -> Value {
    let all = answer["currencies"].as_array().unwrap();
    let codes: Vec<_> = all.iter().map(|one| one["code"].clone()).collect();
    let references: Vec<_> = all
        .iter()
        .filter(|one| one["is_reference"] == true)
        .collect();
    assert_eq!(references.len(), 1, "{answer}");
    json!([codes, references[0]["code"], answer["proposed"]["code"]])
}

const CURRENCIES: &str = "/tenant/currencies";

fn located(country: &str) -> Value {
    json!({ "name": "Norélia", "slug": "norelia", "country": country })
}

#[sqlx::test(migrations = false)]
async fn a_company_accepts_currencies_one_being_its_reference(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let ada = administrator(&app, json!("fr-FR")).await;
    let bob = member(&app, &ada).await;
    let now = async || currencies(&ada.ok("GET", CURRENCIES, Value::Null).await);
    let refused = async |client: &Client, method: &str, path: &str, body: Value| {
        let (status, body) = client.send(method, path, body).await;
        (status.as_u16(), body["error"]["reason"].clone())
    };

    // Nothing is set yet.
    assert_eq!(now().await, json!([["EUR"], "EUR", null]));

    let franc = json!({ "code": " chf " });
    let swiss = ada.ok("POST", CURRENCIES, franc.clone()).await;
    assert_eq!(currencies(&swiss), json!([["EUR", "CHF"], "EUR", null]));
    assert_eq!(swiss["currencies"][0]["actions"], json!([]));
    let actions = swiss["currencies"][1]["actions"].as_array().unwrap();
    let keys: Vec<_> = actions.iter().map(|one| &one["key"]).collect();
    assert_eq!(keys, ["set_reference", "remove"]);
    assert_eq!(actions[0]["off"], Value::Null);
    // Twice is once.
    ada.ok("POST", CURRENCIES, franc.clone()).await;
    assert_eq!(now().await, json!([["EUR", "CHF"], "EUR", null]));
    for unknown in ["", "ZZZ", "€"] {
        let answer = refused(&ada, "POST", CURRENCIES, json!({ "code": unknown })).await;
        assert_eq!(answer, (422, json!("unknown_currency")), "{unknown}");
    }

    let of = |code: &str| format!("{CURRENCIES}/{code}");
    let reference = |code: &str| format!("{CURRENCIES}/{code}/reference");
    let answer = refused(&ada, "PUT", &reference("USD"), Value::Null).await;
    assert_eq!(answer, (404, json!("currency_not_accepted")));
    let answer = refused(&ada, "DELETE", &of("USD"), Value::Null).await;
    assert_eq!(answer, (404, json!("currency_not_accepted")));
    let answer = refused(&ada, "DELETE", &of("EUR"), Value::Null).await;
    assert_eq!(answer, (409, json!("reference_currency")));
    ada.ok("PUT", &reference("CHF"), Value::Null).await;
    assert_eq!(now().await, json!([["EUR", "CHF"], "CHF", null]));
    // That of the country is proposed again.
    ada.ok("DELETE", &of("EUR"), Value::Null).await;
    assert_eq!(now().await, json!([["CHF"], "CHF", "EUR"]));

    // The others read them, and are told why they change nothing.
    let read = bob.ok("GET", CURRENCIES, Value::Null).await;
    assert_eq!(currencies(&read), json!([["CHF"], "CHF", "EUR"]));
    assert_eq!(read["accept"]["off"]["reason"], "missing_permission");
    for (method, path, body) in [
        ("POST", CURRENCIES.to_owned(), franc),
        ("PUT", reference("CHF"), Value::Null),
        ("DELETE", of("CHF"), Value::Null),
    ] {
        let (status, _) = refused(&bob, method, &path, body).await;
        assert_eq!(status, 403, "{method} {path}");
    }

    let events = "/events?event=settings.currencies_changed";
    let events = ada.ok("GET", events, Value::Null).await;
    assert_eq!(events.as_array().unwrap().len(), 3);
    let path = format!("/events/{}", events[0]["id"].as_str().unwrap());
    let change = &ada.ok("GET", &path, Value::Null).await["changes"][0];
    assert_eq!(change["key"], "currencies");
    assert_eq!(change["before"], json!(["EUR", "CHF"]));
    assert_eq!(change["after"], json!(["CHF"]));
}

#[sqlx::test(migrations = false)]
async fn currencies_stay_when_the_country_changes(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let ada = administrator(&app, json!("fr-FR")).await;
    let now = async || currencies(&ada.ok("GET", CURRENCIES, Value::Null).await);
    // Nobody chose any: that of the first country stays, whatever comes after.
    ada.ok("PUT", "/tenant", located("CH")).await;
    assert_eq!(now().await, json!([["EUR"], "EUR", "CHF"]));
    ada.ok("PUT", "/tenant", located("JP")).await;
    assert_eq!(now().await, json!([["EUR"], "EUR", "JPY"]));
    // Antarctica has none to propose.
    ada.ok("PUT", "/tenant", located("AQ")).await;
    assert_eq!(now().await, json!([["EUR"], "EUR", null]));
    ada.ok("POST", CURRENCIES, json!({ "code": "JPY" })).await;
    ada.ok("PUT", "/tenant", located("JP")).await;
    assert_eq!(now().await, json!([["EUR", "JPY"], "EUR", null]));
}

#[sqlx::test(migrations = false)]
async fn currencies_stay_when_the_language_moves_the_country(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let ada = administrator(&app, json!("fr-FR")).await;
    let now = async || currencies(&ada.ok("GET", CURRENCIES, Value::Null).await);
    let speak = async |culture: &str| {
        let body = json!({ "cultures": [culture], "culture": culture });
        ada.ok("PUT", CULTURES, body).await
    };
    speak("fr-BE").await;
    assert_eq!(now().await, json!([["EUR"], "EUR", null]));
    speak("fr-CH").await;
    assert_eq!(access(&ada).await["country"], "CH");
    assert_eq!(now().await, json!([["EUR"], "EUR", "CHF"]));
}
