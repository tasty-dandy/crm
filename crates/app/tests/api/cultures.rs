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
    let role = json!({ "name": "Lecture", "permissions": ["accounts.read"] });
    let role = admin.ok("POST", "/roles", role).await;
    let bob = json!({ "email": "bob@example.com", "role_id": role["id"] });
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
        json!(["labels.fr", "type_exists"])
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
    let duplicate = json!([
        { "value": "s", "labels": { "en": "Small", "fr": "Petite" } },
        { "value": "m", "labels": { "en": "Medium", "fr": "Petite" } },
    ]);
    let size = json!({ "key": "size", "type": "choice", "labels": { "en": "Size" }, "options": duplicate });
    assert_eq!(
        refused(&fields, size).await,
        json!(["options[1]", "duplicate_option"])
    );

    // A choice changes its name, not its value.
    let named = |name: &str| json!([{ "value": "s", "labels": { "en": name } }]);
    let size = json!({ "key": "size", "type": "choice", "labels": { "en": "Size" }, "options": named("Small") });
    let size = ada.ok("POST", &fields, size).await;
    let account = |value: &str| json!({ "name": "ACME", "status": "prospect", "extended": { "size": value } });
    let created = ada.ok("POST", "/accounts", account("s")).await;
    assert_eq!(ada.status("POST", "/accounts", account("Small")).await, 422);
    let renamed = json!({ "labels": { "en": "Size" }, "multiple": false, "required": false, "position": 0, "options": named("Tiny") });
    let path = format!("{fields}/{}", size["id"].as_str().unwrap());
    let renamed = ada.ok("PUT", &path, renamed).await;
    assert_eq!(renamed["options"], named("Tiny"));
    let path = format!("/accounts/{}", created["id"].as_str().unwrap());
    let read = ada.ok("GET", &path, Value::Null).await;
    assert_eq!(read["extended"]["size"], "s");
}
