//! Tracking of every change, and past states of the records.

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::common::{Client, app, client};

async fn ok(client: &Client, method: &str, path: &str, body: Value) -> Value {
    let (status, body) = client.send(method, path, body).await;
    assert!(status.is_success(), "{method} {path}: {body}");
    body
}

#[sqlx::test(migrations = false)]
async fn an_account_can_be_seen_as_it_was(pool: PgPool) {
    let app = app(&pool).await;
    let client = client(&pool, &app, "Tenant").await;
    let schema = ok(&client, "PUT", "/accounts/schema", Value::Null).await;
    let fields = format!("/schemas/{}/fields", schema["id"].as_str().unwrap());
    let note = json!({ "key": "note", "label": "Note", "type": "text" });
    let note = ok(&client, "POST", &fields, note).await;

    let created = json!({ "name": "Old", "status": "prospect", "extended": { "note": "a" } });
    let account = ok(&client, "POST", "/accounts", created).await;
    let path = format!("/accounts/{}", account["id"].as_str().unwrap());
    let address =
        json!({ "kind": "billing", "line1": "1 rue X", "city": "Paris", "country": "FR" });
    let address = ok(&client, "POST", &format!("{path}/addresses"), address).await;
    let before = ok(&client, "GET", &path, Value::Null).await;

    // Everything changes, even the definition of the properties.
    let update = json!({
        "version": 1,
        "account": { "name": "New", "status": "customer", "extended": { "note": "b" } }
    });
    ok(&client, "PUT", &path, update.clone()).await;
    let address_path = format!("{path}/addresses/{}", address["id"].as_str().unwrap());
    ok(&client, "DELETE", &address_path, Value::Null).await;
    let archive = format!("{fields}/{}/archive", note["id"].as_str().unwrap());
    ok(&client, "POST", &archive, Value::Null).await;

    let history = ok(&client, "GET", &format!("{path}/history"), Value::Null).await;
    let time = |i: usize| history[i]["occurred_at"].as_str().unwrap();
    // 0: address removed, 1: updated, 2: address added, 3: created
    let past = ok(
        &client,
        "GET",
        &format!("{path}?at={}", time(2)),
        Value::Null,
    )
    .await;
    assert_eq!(past, before);
    let past = ok(
        &client,
        "GET",
        &format!("{path}?at={}", time(1)),
        Value::Null,
    )
    .await;
    assert_eq!(past["name"], "New");
    assert_eq!(past["extended"], json!({ "note": "b" }));
    assert_eq!(past["addresses"].as_array().unwrap().len(), 1);
    let past = ok(
        &client,
        "GET",
        &format!("{path}?at={}", time(0)),
        Value::Null,
    )
    .await;
    assert_eq!(past["addresses"], json!([]));
    assert_eq!(
        client
            .get(&format!("{path}?at=2020-01-01T00:00:00Z"))
            .await
            .0,
        StatusCode::NOT_FOUND
    );

    let changes = history[1]["changes"].as_array().unwrap();
    assert_eq!(changes.len(), 2);
    assert_eq!(changes[0]["table_name"], "accounts.accounts");
    assert_eq!(changes[0]["before"]["name"], "Old");
    assert_eq!(changes[0]["after"]["name"], "New");
    assert_eq!(changes[1]["table_name"], "accounts.account_extended_values");
    assert_eq!(changes[1]["before"]["value"], "a");
    assert_eq!(changes[1]["after"]["value"], "b");
    assert_eq!(history[0]["changes"][0]["action"], "delete");
    assert_eq!(history[0]["changes"][0]["after"], Value::Null);
}

#[sqlx::test(migrations = false)]
async fn only_real_changes_are_recorded(pool: PgPool) {
    let app = app(&pool).await;
    let client = client(&pool, &app, "Tenant").await;
    let schema = ok(&client, "PUT", "/accounts/schema", Value::Null).await;
    let fields = format!("/schemas/{}/fields", schema["id"].as_str().unwrap());
    for key in ["a", "b"] {
        let field = json!({ "key": key, "label": key, "type": "number" });
        ok(&client, "POST", &fields, field).await;
    }
    let mut account = json!({ "name": "X", "status": "prospect", "extended": { "a": 1, "b": 1 } });
    let created = ok(&client, "POST", "/accounts", account.clone()).await;
    let path = format!("/accounts/{}", created["id"].as_str().unwrap());

    let same = json!({ "version": 1, "account": account });
    assert_eq!(ok(&client, "PUT", &path, same).await["version"], 1);
    account["extended"]["b"] = json!(2);
    let one_value = json!({ "version": 1, "account": account });
    assert_eq!(ok(&client, "PUT", &path, one_value).await["version"], 2);

    let history = ok(&client, "GET", &format!("{path}/history"), Value::Null).await;
    assert_eq!(history.as_array().unwrap().len(), 2);
    // The account itself (its version) and property "b", not "a".
    assert_eq!(history[0]["changes"].as_array().unwrap().len(), 2);
    assert_eq!(history[0]["changes"][1]["after"]["value"], 2);
}

/// Even direct SQL cannot go unnoticed, nor rewrite the past.
#[sqlx::test(migrations = false)]
async fn the_database_enforces_tracking(pool: PgPool) {
    let app = app(&pool).await;
    let first = client(&pool, &app, "First").await;
    first.create("ACME", None).await;
    let tenant: String = sqlx::query_scalar("SELECT id::text FROM kernel.tenants")
        .fetch_one(&pool)
        .await
        .unwrap();

    let set_tenant = async |conn: &mut sqlx::PgConnection| {
        sqlx::query("SELECT set_config('app.tenant_id', $1, true)")
            .bind(&tenant)
            .execute(conn)
            .await
            .unwrap();
    };
    for refused in [
        // No operation nor actor declared.
        "UPDATE accounts.accounts SET name = 'x'",
        "TRUNCATE accounts.accounts CASCADE",
        "UPDATE accounts.accounts_history SET data = '{}'",
        "DELETE FROM accounts.accounts_history",
        "DELETE FROM kernel.tracking",
        "UPDATE kernel.events SET actor = 'x'",
    ] {
        let mut tx = pool.begin().await.unwrap();
        set_tenant(&mut tx).await;
        assert!(
            sqlx::query(refused).execute(&mut *tx).await.is_err(),
            "{refused}"
        );
    }

    // Traces are isolated by tenant like everything else.
    let second = client(&pool, &app, "Second").await;
    second.create("Other", None).await;
    for table in ["kernel.tracking", "accounts.accounts_history"] {
        let mut tx = pool.begin().await.unwrap();
        set_tenant(&mut tx).await;
        let sql =
            format!("SELECT count(*), count(*) FILTER (WHERE tenant_id = $1::uuid) FROM {table}");
        let (visible, own): (i64, i64) = sqlx::query_as(sqlx::AssertSqlSafe(sql))
            .bind(&tenant)
            .fetch_one(&mut *tx)
            .await
            .unwrap();
        assert_eq!((visible, own), (1, 1), "{table}");
    }
}
