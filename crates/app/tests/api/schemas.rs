//! Custom properties: schemas, and the values accounts store for them.

use crate::common::{Client, app, client};
use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

async fn schema(client: &Client, name: &str, fields: Value) -> String {
    let (status, body) = client
        .send("POST", "/schemas", json!({ "name": name }))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let id = body["id"].as_str().unwrap().to_owned();
    for field in fields.as_array().unwrap() {
        add_field(client, &id, field.clone()).await;
    }
    id
}

async fn add_field(client: &Client, schema: &str, field: Value) -> String {
    let (status, body) = client
        .send("POST", &format!("/schemas/{schema}/fields"), field)
        .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    body["id"].as_str().unwrap().to_owned()
}

/// The schema of accounts, with the given fields.
async fn account_schema(client: &Client, fields: Value) -> String {
    let (status, body) = client.send("PUT", "/accounts/schema", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let id = body["id"].as_str().unwrap().to_owned();
    for field in fields.as_array().unwrap() {
        add_field(client, &id, field.clone()).await;
    }
    id
}

fn account(extended: Value) -> Value {
    json!({ "name": "ACME", "status": "customer", "extended": extended })
}

async fn update(client: &Client, path: &str, version: i32, account: Value) -> (StatusCode, Value) {
    let body = json!({ "version": version, "account": account });
    client.send("PUT", path, body).await
}

#[sqlx::test(migrations = false)]
async fn accounts_store_simple_and_nested_values(pool: PgPool) {
    let app = app(&pool).await;
    let client = client(&pool, &app, "Tenant").await;
    let site = schema(
        &client,
        "Site",
        json!([
            { "key": "city", "label": "Ville", "type": "text", "required": true },
            { "key": "opened_on", "label": "Ouverture", "type": "date" },
        ]),
    )
    .await;
    account_schema(
        &client,
        json!([
            { "key": "headcount", "label": "Effectif", "type": "number", "required": true },
            { "key": "size", "label": "Taille", "type": "choice", "options": ["PME", "ETI"] },
            { "key": "certified", "label": "Certifié", "type": "boolean" },
            { "key": "tags", "label": "Étiquettes", "type": "text", "multiple": true },
            { "key": "sites", "label": "Sites", "type": "object", "multiple": true,
              "nested_schema_id": site },
        ]),
    )
    .await;

    let extended = json!({
        "headcount": 12.5, "size": "PME", "certified": false, "tags": ["a", "b"],
        "sites": [{ "city": "Lyon", "opened_on": "2020-02-29" }, { "city": "Paris" }],
    });
    let (status, body) = client
        .send("POST", "/accounts", account(extended.clone()))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let path = format!("/accounts/{}", body["id"].as_str().unwrap());
    let (_, body) = client.get(&path).await;
    assert_eq!(body["extended"], extended);
    let (_, history) = client.get(&format!("{path}/history")).await;
    assert_eq!(history[0]["changes"].as_array().unwrap().len(), 6);

    for (wrong, location) in [
        (json!({}), "headcount"),
        (json!({ "headcount": "12" }), "headcount"),
        (json!({ "headcount": 1, "size": "GE" }), "size"),
        (json!({ "headcount": 1, "certified": "oui" }), "certified"),
        (json!({ "headcount": 1, "tags": "a" }), "tags"),
        (json!({ "headcount": 1, "typo": 1 }), "typo"),
        (
            json!({ "headcount": 1, "sites": [{ "city": "x" }, {}] }),
            "sites[1].city",
        ),
        (
            json!({ "headcount": 1, "sites": [{ "city": "x", "opened_on": "2021-02-29" }] }),
            "sites[0].opened_on",
        ),
        (
            json!({ "headcount": 1, "sites": [{ "city": "x", "typo": 1 }] }),
            "sites[0].typo",
        ),
    ] {
        let (status, body) = update(&client, &path, 1, account(wrong)).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        let message = body["error"]["message"].as_str().unwrap();
        assert!(
            message.starts_with(&format!("extended.{location} :")),
            "{message}"
        );
    }

    // A refused change leaves everything as it was.
    assert_eq!(client.get(&path).await.1["extended"], extended);
    let (status, body) = update(
        &client,
        &path,
        1,
        account(json!({ "headcount": 3, "tags": [] })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        client.get(&path).await.1["extended"],
        json!({ "headcount": 3 })
    );
}

#[sqlx::test(migrations = false)]
async fn schemas_evolve_without_breaking_existing_accounts(pool: PgPool) {
    let renamed = |name: &str, extended: &Value| json!({ "name": name, "status": "customer", "extended": extended });
    let app = app(&pool).await;
    let client = client(&pool, &app, "Tenant").await;
    let id = account_schema(&client, json!([])).await;
    let color = add_field(
        &client,
        &id,
        json!({ "key": "color", "label": "Couleur", "type": "choice", "options": ["red", "blue"] }),
    )
    .await;
    let note = add_field(
        &client,
        &id,
        json!({ "key": "note", "label": "Note", "type": "text" }),
    )
    .await;
    let values = json!({ "color": "red", "note": "hello" });
    let (_, body) = client
        .send("POST", "/accounts", account(values.clone()))
        .await;
    let path = format!("/accounts/{}", body["id"].as_str().unwrap());

    // "red" is withdrawn: kept where it was, refused elsewhere.
    let (status, body) = client
        .send(
            "PUT",
            &format!("/schemas/{id}/fields/{color}"),
            json!({ "label": "Couleur", "required": false, "options": ["blue"], "position": 0 }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        update(&client, &path, 1, renamed("B", &values)).await.0,
        StatusCode::OK
    );
    assert_eq!(
        client
            .send("POST", "/accounts", account(values.clone()))
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );

    // An archived property disappears, even through an edit, and comes back.
    let note_path = format!("/schemas/{id}/fields/{note}");
    client
        .send("POST", &format!("{note_path}/archive"), Value::Null)
        .await;
    let visible = json!({ "color": "red" });
    assert_eq!(client.get(&path).await.1["extended"], visible);
    assert_eq!(
        update(&client, &path, 2, renamed("C", &visible)).await.0,
        StatusCode::OK
    );
    client
        .send("POST", &format!("{note_path}/restore"), Value::Null)
        .await;
    assert_eq!(client.get(&path).await.1["extended"], values);

    // The schema of a table cannot be archived as a whole.
    let (status, _) = client
        .send("POST", &format!("/schemas/{id}/archive"), Value::Null)
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
}

#[sqlx::test(migrations = false)]
async fn inconsistent_schemas_are_refused(pool: PgPool) {
    let app = app(&pool).await;
    let client = client(&pool, &app, "Tenant").await;
    let inner = schema(&client, "Inner", json!([])).await;
    let nested = json!({
        "key": "inner", "label": "x", "type": "object", "nested_schema_id": inner
    });
    let outer = schema(&client, "Outer", json!([nested])).await;

    let fields = format!("/schemas/{inner}/fields");
    for target in [&inner, &outer] {
        let field = json!({
            "key": "loop", "label": "x", "type": "object", "nested_schema_id": target
        });
        assert_eq!(
            client.send("POST", &fields, field).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
    }
    for field in [
        json!({ "key": "Bad key", "label": "x", "type": "text" }),
        json!({ "key": "a", "label": "x", "type": "choice" }),
        json!({ "key": "a", "label": "x", "type": "object" }),
        json!({ "key": "a", "label": "x", "type": "text", "options": ["b"] }),
    ] {
        assert_eq!(
            client.send("POST", &fields, field).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
    }
    let duplicate = json!({ "key": "inner", "label": "x", "type": "text" });
    let (status, _) = client
        .send("POST", &format!("/schemas/{outer}/fields"), duplicate)
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
}

#[sqlx::test(migrations = false)]
async fn schemas_belong_to_one_tenant(pool: PgPool) {
    let app = app(&pool).await;
    let first = client(&pool, &app, "First").await;
    let second = client(&pool, &app, "Second").await;
    let secret = json!([{ "key": "secret", "label": "x", "type": "text" }]);
    let id = account_schema(&first, secret).await;
    // Asking again returns the same schema.
    assert_eq!(account_schema(&first, json!([])).await, id);

    assert_eq!(second.get("/schemas").await.1, json!([]));
    assert_eq!(
        second.get(&format!("/schemas/{id}")).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        second
            .send("POST", "/accounts", account(json!({ "secret": "x" })))
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_ne!(account_schema(&second, json!([])).await, id);
    let own = schema(&second, "Own", json!([])).await;
    let field = json!({ "key": "a", "label": "x", "type": "object", "nested_schema_id": id });
    assert_eq!(
        second
            .send("POST", &format!("/schemas/{own}/fields"), field)
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
}

#[sqlx::test(migrations = false)]
async fn fields_are_listed_and_put_in_order(pool: PgPool) {
    let app = app(&pool).await;
    let client = client(&pool, &app, "Tenant").await;
    let schema = client.ok("PUT", "/accounts/schema", Value::Null).await;
    let path = format!("/schemas/{}", schema["id"].as_str().unwrap());
    let mut ids = Vec::new();
    for key in ["a", "b", "c"] {
        let field = json!({ "key": key, "label": key, "type": "text" });
        let field = client.ok("POST", &format!("{path}/fields"), field).await;
        ids.push(field["id"].clone());
    }
    let archive = format!("{path}/fields/{}/archive", ids[1].as_str().unwrap());
    client.ok("POST", &archive, Value::Null).await;

    let order = json!({ "fields": [ids[2], ids[0]] });
    client.ok("PUT", &format!("{path}/order"), order).await;
    let schemas = client.ok("GET", "/schemas", Value::Null).await;
    assert_eq!(schemas[0]["target"], "accounts");
    let fields = schemas[0]["fields"].as_array().unwrap().iter();
    let active = fields.filter(|field| field["archived_at"].is_null());
    let keys: Vec<_> = active.map(|field| &field["key"]).collect();
    assert_eq!(json!(keys), json!(["c", "a"]));

    // Someone else added, archived or removed a field meanwhile.
    for order in [json!([ids[2]]), json!(ids), json!([ids[2], ids[2]])] {
        let order = json!({ "fields": order });
        let status = client.status("PUT", &format!("{path}/order"), order).await;
        assert_eq!(status, 409);
    }
}
