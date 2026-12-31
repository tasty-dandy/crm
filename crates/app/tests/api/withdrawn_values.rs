//! The values withdrawn from the lists: never erased, no longer given, kept by
//! the records that have them, and put back.

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::batches::{add_field, schema};
use crate::common::{Client, app, client, db, fill, inside};

const ORIGINS: &str = "/schemas/lists/origines/values";
const INDUSTRIES: &str = "/accounts/industries";

/// A property of the accounts with a list called « Origines », that has these.
async fn origins(client: &Client, multiple: bool, required: bool) {
    let path = format!("/schemas/{}/fields", schema(client).await.as_str().unwrap());
    let field = json!({ "key": "origin", "labels": { "fr": "Origine" }, "type": "list",
                        "multiple": multiple, "required": required,
                        "new_list": { "labels": { "fr": "Origines" } } });
    client.ok("POST", &path, field).await;
    fill(client, "origines", &["Salon", "Annuaire", "Recommandation"]).await;
}

fn account(name: &str, origin: Value) -> Value {
    json!({ "name": name, "status": "customer", "extended": { "origin": origin } })
}

async fn create(client: &Client, name: &str, origin: Value) -> String {
    let made = client.ok("POST", "/accounts", account(name, origin)).await;
    format!("/accounts/{}", made["id"].as_str().unwrap())
}

async fn save(client: &Client, path: &str, account: Value) -> (StatusCode, Value) {
    let version = client.ok("GET", path, Value::Null).await["version"].clone();
    let change = json!({ "version": version, "account": account });
    client.send("PUT", path, change).await
}

/// Field and reason of an error.
fn why((status, body): &(StatusCode, Value)) -> (u16, &str, &str) {
    let text = |key: &str| body["error"][key].as_str().unwrap_or("-");
    (status.as_u16(), text("field"), text("reason"))
}

async fn value(client: &Client, list: &str, key: &str) -> Value {
    let values = client.ok("GET", list, Value::Null).await;
    let mut values = values.as_array().unwrap().iter();
    values.find(|value| value["key"] == key).unwrap().clone()
}

/// Withdraws a value, or puts it back.
async fn act(client: &Client, list: &str, key: &str, action: &str) {
    let id = value(client, list, key).await["id"].clone();
    let path = format!("{list}/{}/{action}", id.as_str().unwrap());
    client.ok("POST", &path, Value::Null).await;
}

/// How many accounts have it, then with those that have a part of it.
async fn uses(client: &Client, list: &str, key: &str) -> (i64, i64) {
    let id = value(client, list, key).await["id"].clone();
    let uses = client.ok("GET", &format!("{list}/uses"), Value::Null).await;
    let Some(of) = uses.get(id.as_str().unwrap()) else {
        return (0, 0);
    };
    assert_eq!(of.as_array().unwrap().len(), 1, "{of}");
    assert_eq!(of[0]["table"], "accounts.accounts");
    let count = |key: &str| of[0][key].as_i64().unwrap();
    (count("count"), count("with_parts"))
}

#[sqlx::test(migrations = false)]
async fn the_records_keep_a_withdrawn_value(pool: PgPool) {
    let db = db(&pool).await;
    let ada = client(&db, &app(&db), "Tenant").await;
    origins(&ada, false, false).await;
    let mut accounts = Vec::new();
    for i in 0..12 {
        accounts.push(create(&ada, &format!("A{i}"), json!("annuaire")).await);
    }
    let other = create(&ada, "Autre", json!("salon")).await;
    assert_eq!(uses(&ada, ORIGINS, "annuaire").await, (12, 12));

    act(&ada, ORIGINS, "annuaire", "archive").await;
    assert_eq!(uses(&ada, ORIGINS, "annuaire").await, (12, 12));
    for path in &accounts {
        let read = ada.ok("GET", path, Value::Null).await;
        assert_eq!(read["extended"]["origin"], "annuaire");
        assert_eq!(read["version"], 1);
    }
    let withdrawn = value(&ada, ORIGINS, "annuaire").await;
    assert_ne!(withdrawn["archived_at"], Value::Null);
    // With an access key: nobody to name.
    assert_eq!(withdrawn["archived_by"], Value::Null);

    // Neither a new record nor another one gets it.
    let archived = (422, "extended.origin", "value_archived");
    let new = account("B", json!("annuaire"));
    let answer = ada.send("POST", "/accounts", new.clone()).await;
    assert_eq!(why(&answer), archived);
    assert_eq!(why(&save(&ada, &other, new).await), archived);

    // Those that have it change, with another value or not.
    let renamed = save(&ada, &accounts[0], account("Renommé", json!("annuaire"))).await;
    assert_eq!(renamed.0, 200, "{}", renamed.1);
    assert_eq!(renamed.1["extended"]["origin"], "annuaire");
    let chosen = save(&ada, &accounts[1], account("A1", json!("salon"))).await;
    assert_eq!(chosen.1["extended"]["origin"], "salon");
    let back = save(&ada, &accounts[1], account("A1", json!("annuaire"))).await;
    assert_eq!(why(&back), archived);
    assert_eq!(uses(&ada, ORIGINS, "annuaire").await, (11, 11));

    // Put back, it is given again, and nobody knows of the withdrawal but the history.
    act(&ada, ORIGINS, "annuaire", "restore").await;
    let restored = value(&ada, ORIGINS, "annuaire").await;
    assert_eq!(restored["archived_at"], Value::Null);
    assert_eq!(restored["archived_by"], Value::Null);
    assert_eq!(restored["id"], withdrawn["id"]);
    create(&ada, "B", json!("annuaire")).await;
    let events = ada.ok("GET", "/events", Value::Null).await.to_string();
    for told in ["list_value.archived", "Retrait", "Remise en place"] {
        assert!(events.contains(told), "{told}: {events}");
    }
}

#[sqlx::test(migrations = false)]
async fn a_value_is_never_erased(pool: PgPool) {
    let db = db(&pool).await;
    let ada = client(&db, &app(&db), "Tenant").await;
    origins(&ada, false, false).await;
    ada.ok("POST", INDUSTRIES, json!({ "labels": { "fr": "Bois" } }))
        .await;
    for (list, key) in [
        (ORIGINS, "salon"),
        (INDUSTRIES, "bois"),
        ("/accounts/address-types", "other"),
        ("/contacts/email-types", "other"),
        ("/contacts/phone-types", "other"),
    ] {
        // Nothing has it, before nor after.
        assert_eq!(
            ada.ok("GET", &format!("{list}/uses"), Value::Null).await,
            json!({})
        );
        let before = value(&ada, list, key).await;
        let path = format!("{list}/{}", before["id"].as_str().unwrap());
        assert_eq!(
            ada.status("DELETE", &path, Value::Null).await,
            405,
            "{path}"
        );
        act(&ada, list, key, "archive").await;
        assert_eq!(
            ada.status("DELETE", &path, Value::Null).await,
            405,
            "{path}"
        );
        let after = value(&ada, list, key).await;
        assert_eq!(
            (&after["id"], &after["key"]),
            (&before["id"], &before["key"])
        );
        assert_ne!(after["archived_at"], Value::Null);
    }
    let kept: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM schemas.list_values WHERE archived_at IS NOT NULL",
    )
    .fetch_one(&inside(&pool, "Tenant").await)
    .await
    .unwrap();
    assert_eq!(kept, 5);
}

/// The field asks for a value: the one that is withdrawn is one.
#[sqlx::test(migrations = false)]
async fn a_required_field_blocks_nothing(pool: PgPool) {
    let db = db(&pool).await;
    let ada = client(&db, &app(&db), "Tenant").await;
    origins(&ada, false, true).await;
    let acme = create(&ada, "ACME", json!("annuaire")).await;
    act(&ada, ORIGINS, "annuaire", "archive").await;
    let mut other = account("ACME 2", json!("annuaire"));
    other["website"] = json!("https://acme.test");
    let saved = save(&ada, &acme, other).await;
    assert_eq!(saved.0, 200, "{}", saved.1);
    assert_eq!(saved.1["name"], "ACME 2");
    assert_eq!(saved.1["extended"]["origin"], "annuaire");
    let emptied = save(&ada, &acme, account("ACME", Value::Null)).await;
    assert_eq!(why(&emptied), (422, "extended.origin", "required"));
}

#[sqlx::test(migrations = false)]
async fn one_of_several_goes_without_the_others(pool: PgPool) {
    let db = db(&pool).await;
    let ada = client(&db, &app(&db), "Tenant").await;
    origins(&ada, true, false).await;
    let acme = create(&ada, "ACME", json!(["salon", "annuaire"])).await;
    act(&ada, ORIGINS, "annuaire", "archive").await;
    let more = json!(["salon", "annuaire", "recommandation"]);
    let saved = save(&ada, &acme, account("ACME", more.clone())).await;
    assert_eq!(saved.1["extended"]["origin"], more);
    let less = json!(["salon", "recommandation"]);
    let saved = save(&ada, &acme, account("ACME", less.clone())).await;
    assert_eq!(saved.1["extended"]["origin"], less);
    let again = save(&ada, &acme, account("ACME", more)).await;
    assert_eq!(why(&again), (422, "extended.origin[1]", "value_archived"));
}

/// Made again, it is the one that was withdrawn: the server tells which.
#[sqlx::test(migrations = false)]
async fn a_withdrawn_value_is_not_made_twice(pool: PgPool) {
    let db = db(&pool).await;
    let ada = client(&db, &app(&db), "Tenant").await;
    origins(&ada, false, false).await;
    act(&ada, ORIGINS, "annuaire", "archive").await;
    let withdrawn = value(&ada, ORIGINS, "annuaire").await["id"].clone();
    for (body, field, id) in [
        (
            json!({ "labels": { "fr": " ANNUAIRE" } }),
            "labels.fr",
            &withdrawn,
        ),
        // The key alone says it too.
        (
            json!({ "labels": { "fr": "Bottin" }, "key": "annuaire" }),
            "key",
            &withdrawn,
        ),
        // One that is still offered is only refused.
        (
            json!({ "labels": { "fr": "Salon" } }),
            "labels.fr",
            &Value::Null,
        ),
    ] {
        let answer = ada.send("POST", ORIGINS, body).await;
        assert_eq!(why(&answer), (409, field, "value_exists"));
        assert_eq!(&answer.1["error"]["withdrawn"], id, "{}", answer.1);
        if !id.is_null() {
            assert_eq!(answer.1["error"]["name"], "Annuaire");
        }
    }
    let all = ada.ok("GET", ORIGINS, Value::Null).await;
    assert_eq!(all.as_array().unwrap().len(), 3);
}

async fn industry(client: &Client, name: &str, parent: &Value) -> Value {
    let body = json!({ "labels": { "fr": name }, "parent_id": parent });
    let all = client.ok("POST", INDUSTRIES, body).await;
    let mut all = all.as_array().unwrap().iter();
    all.find(|one| one["labels"]["fr"] == name).unwrap()["id"].clone()
}

#[sqlx::test(migrations = false)]
async fn a_branch_goes_and_comes_back_together(pool: PgPool) {
    let db = db(&pool).await;
    let ada = client(&db, &app(&db), "Tenant").await;
    let trade = industry(&ada, "Commerce", &Value::Null).await;
    for name in ["Gros", "Détail", "Marché"] {
        industry(&ada, name, &trade).await;
    }
    let in_industry =
        |name: &str, key: &str| json!({ "name": name, "status": "customer", "industry": key });
    let mut kept = Vec::new();
    for (i, key) in ["commerce", "gros", "gros", "detail"].iter().enumerate() {
        let account = in_industry(&format!("A{i}"), key);
        kept.push(ada.ok("POST", "/accounts", account).await);
    }
    assert_eq!(uses(&ada, INDUSTRIES, "commerce").await, (1, 4));
    assert_eq!(uses(&ada, INDUSTRIES, "gros").await, (2, 2));

    // One alone, before the others.
    act(&ada, INDUSTRIES, "marche", "archive").await;
    act(&ada, INDUSTRIES, "commerce", "archive").await;
    let refused = async |key: &str| {
        let answer = ada.send("POST", "/accounts", in_industry("B", key)).await;
        assert_eq!(why(&answer), (422, "industry", "value_archived"), "{key}");
    };
    for key in ["commerce", "gros", "detail", "marche"] {
        refused(key).await;
    }
    let path = format!("/accounts/{}", kept[1]["id"].as_str().unwrap());
    let saved = save(&ada, &path, in_industry("Renommé", "gros")).await;
    assert_eq!(saved.1["industry"], "gros");

    act(&ada, INDUSTRIES, "commerce", "restore").await;
    for key in ["commerce", "gros", "detail"] {
        ada.ok("POST", "/accounts", in_industry("B", key)).await;
    }
    refused("marche").await;
}

/// A record counts once, wherever it has the value and however many times.
#[sqlx::test(migrations = false)]
async fn each_record_counts_once(pool: PgPool) {
    let db = db(&pool).await;
    let ada = client(&db, &app(&db), "Tenant").await;
    let accounts = schema(&ada).await;
    let trade = industry(&ada, "Commerce", &Value::Null).await;
    industry(&ada, "Gros", &trade).await;
    let path = format!("/schemas/{}", accounts.as_str().unwrap());
    let others = json!({ "key": "others", "labels": { "fr": "Autres" }, "type": "list",
                         "multiple": true, "list": "accounts.industries" });
    ada.ok("POST", &format!("{path}/fields"), others).await;
    // In a group of a group.
    add_field(&ada, &accounts, "sites", "Sites", "object").await;
    let detail = ada.ok("GET", &path, Value::Null).await;
    let mut fields = detail["fields"].as_array().unwrap().iter();
    let sites = fields.find(|field| field["key"] == "sites").unwrap()["nested_schema_id"].clone();
    let shops = json!({ "key": "shops", "labels": { "fr": "Magasins" }, "type": "object",
                        "multiple": true });
    let sites = format!("/schemas/{}/fields", sites.as_str().unwrap());
    let shops = ada.ok("POST", &sites, shops).await["nested_schema_id"].clone();
    let shops = format!("/schemas/{}/fields", shops.as_str().unwrap());
    for (key, multiple) in [("kind", false), ("kinds", true)] {
        let field = json!({ "key": key, "labels": { "fr": key }, "type": "list",
                            "multiple": multiple, "list": "accounts.industries" });
        ada.ok("POST", &shops, field).await;
    }
    let shop = json!({ "kind": "gros", "kinds": ["gros", "commerce"] });
    let account = json!({
        "name": "ACME", "status": "customer", "industry": "gros",
        "extended": { "others": ["commerce", "gros"], "sites": { "shops": [shop, shop] } },
    });
    let acme = ada.ok("POST", "/accounts", account).await;
    let deep = json!({
        "name": "Loin", "status": "customer",
        "extended": { "sites": { "shops": [{ "kinds": ["gros"] }] } },
    });
    ada.ok("POST", "/accounts", deep).await;
    assert_eq!(uses(&ada, INDUSTRIES, "gros").await, (2, 2));
    assert_eq!(uses(&ada, INDUSTRIES, "commerce").await, (1, 2));

    // Two addresses of the same account.
    let path = format!("/accounts/{}/addresses", acme["id"].as_str().unwrap());
    for city in ["Paris", "Lyon"] {
        let address = json!({ "kind": "billing", "line1": "1 rue", "city": city, "country": "FR" });
        ada.ok("POST", &path, address).await;
    }
    let types = "/accounts/address-types";
    assert_eq!(uses(&ada, types, "billing").await, (1, 1));
}
