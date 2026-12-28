//! Tracking of every change, and past states of the records.

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::common::{app, client, db, inside};

#[sqlx::test(migrations = false)]
async fn an_account_can_be_seen_as_it_was(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let schema = client
        .ok("PUT", "/schemas/tables/accounts", Value::Null)
        .await;
    let fields = format!("/schemas/{}/fields", schema["id"].as_str().unwrap());
    let note = json!({ "key": "note", "labels": { "fr": "Note" }, "type": "text" });
    let note = client.ok("POST", &fields, note).await;

    let created = json!({ "name": "Old", "status": "prospect", "extended": { "note": "a" } });
    let account = client.ok("POST", "/accounts", created).await;
    let path = format!("/accounts/{}", account["id"].as_str().unwrap());
    let address =
        json!({ "kind": "billing", "line1": "1 rue X", "city": "Paris", "country": "FR" });
    let address = client
        .ok("POST", &format!("{path}/addresses"), address)
        .await;
    let before = client.ok("GET", &path, Value::Null).await;

    // Everything changes, even the definition of the properties.
    let update = json!({
        "version": 1,
        "account": { "name": "New", "status": "customer", "extended": { "note": "b" } }
    });
    client.ok("PUT", &path, update.clone()).await;
    let address_path = format!("{path}/addresses/{}", address["id"].as_str().unwrap());
    client.ok("DELETE", &address_path, Value::Null).await;
    let archive = format!("{fields}/{}/archive", note["id"].as_str().unwrap());
    client.ok("POST", &archive, Value::Null).await;

    let history = client
        .ok("GET", &format!("{path}/history"), Value::Null)
        .await;
    let time = |i: usize| history[i]["occurred_at"].as_str().unwrap();
    // 0: address removed, 1: updated, 2: address added, 3: created
    let past = client
        .ok("GET", &format!("{path}?at={}", time(2)), Value::Null)
        .await;
    assert_eq!(past, before);
    let past = client
        .ok("GET", &format!("{path}?at={}", time(1)), Value::Null)
        .await;
    assert_eq!(past["name"], "New");
    assert_eq!(past["extended"], json!({ "note": "b" }));
    assert_eq!(past["addresses"].as_array().unwrap().len(), 1);
    let past = client
        .ok("GET", &format!("{path}?at={}", time(0)), Value::Null)
        .await;
    assert_eq!(past["addresses"], json!([]));
    assert_eq!(
        client
            .get(&format!("{path}?at=2020-01-01T00:00:00Z"))
            .await
            .0,
        StatusCode::NOT_FOUND
    );

    // The record, then its properties: each is a column.
    let changes = history[1]["changes"].as_array().unwrap();
    assert_eq!(changes.len(), 2);
    assert_eq!(changes[0]["table_name"], "accounts.accounts");
    assert_eq!(changes[0]["before"]["name"], "Old");
    assert_eq!(changes[0]["after"]["name"], "New");
    assert_eq!(changes[1]["table_name"], "accounts.accounts");
    assert_eq!(note["column_name"], "x_note");
    assert_eq!(changes[1]["before"]["x_note"], "a");
    assert_eq!(changes[1]["after"]["x_note"], "b");
    assert_eq!(history[0]["changes"][0]["action"], "delete");
    assert_eq!(history[0]["changes"][0]["after"], Value::Null);
}

#[sqlx::test(migrations = false)]
async fn only_real_changes_are_recorded(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let schema = client
        .ok("PUT", "/schemas/tables/accounts", Value::Null)
        .await;
    let fields = format!("/schemas/{}/fields", schema["id"].as_str().unwrap());
    for key in ["a", "b"] {
        let field = json!({ "key": key, "labels": { "fr": key }, "type": "number" });
        client.ok("POST", &fields, field).await;
    }
    let mut account = json!({ "name": "X", "status": "prospect", "extended": { "a": 1, "b": 1 } });
    let created = client.ok("POST", "/accounts", account.clone()).await;
    let path = format!("/accounts/{}", created["id"].as_str().unwrap());

    let same = json!({ "version": 1, "account": account });
    assert_eq!(client.ok("PUT", &path, same).await["version"], 1);
    account["extended"]["b"] = json!(2);
    let one_value = json!({ "version": 1, "account": account });
    assert_eq!(client.ok("PUT", &path, one_value).await["version"], 2);

    let history = client
        .ok("GET", &format!("{path}/history"), Value::Null)
        .await;
    assert_eq!(history.as_array().unwrap().len(), 2);
    // The account itself (its version) and property "b", not "a".
    assert_eq!(history[0]["changes"].as_array().unwrap().len(), 2);
    assert_eq!(history[0]["changes"][1]["after"]["x_b"], 2);
}

/// Even direct SQL cannot go unnoticed, nor rewrite the past.
#[sqlx::test(migrations = false)]
async fn the_databases_enforce_tracking(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    client(&db, &app, "First").await.create("ACME", None).await;
    let inside = inside(&pool, "First").await;
    for (database, refused) in [
        // No operation nor actor declared.
        (&inside, "UPDATE accounts.accounts SET name = 'x'"),
        (&inside, "TRUNCATE accounts.accounts CASCADE"),
        (&inside, "UPDATE accounts.accounts_history SET data = '{}'"),
        (&inside, "DELETE FROM accounts.accounts_history"),
        (&inside, "DELETE FROM kernel.tracking"),
        (&inside, "UPDATE kernel.events SET actor = 'x'"),
        (&pool, "UPDATE system.tenants SET name = 'x'"),
        (&pool, "UPDATE system.tenants_history SET data = '{}'"),
        (&pool, "DELETE FROM system.tracking"),
        (&pool, "DELETE FROM system.events"),
    ] {
        let result = sqlx::query(refused).execute(database).await;
        assert!(result.is_err(), "{refused}");
    }
}
