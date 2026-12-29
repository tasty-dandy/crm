//! Custom properties: schemas, and the values accounts store for them.

use crate::common::{Client, app, client, db, inside};
use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

/// Choices whose value is their French name.
fn choices(names: &[&str]) -> Value {
    let choices = names.iter();
    choices
        .map(|name| json!({ "value": name, "labels": { "fr": name } }))
        .collect()
}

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
    let (status, body) = client
        .send("PUT", "/schemas/tables/accounts", Value::Null)
        .await;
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
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let site = schema(
        &client,
        "Site",
        json!([
            { "key": "city", "labels": { "fr": "Ville" }, "type": "text", "required": true },
            { "key": "opened_on", "labels": { "fr": "Ouverture" }, "type": "date" },
        ]),
    )
    .await;
    account_schema(
        &client,
        json!([
            { "key": "headcount", "labels": { "fr": "Effectif" }, "type": "number", "required": true },
            { "key": "size", "labels": { "fr": "Taille" }, "type": "choice", "options": choices(&["PME", "ETI"]) },
            { "key": "certified", "labels": { "fr": "Certifié" }, "type": "boolean" },
            { "key": "tags", "labels": { "fr": "Étiquettes" }, "type": "text", "multiple": true },
            { "key": "sites", "labels": { "fr": "Sites" }, "type": "object", "multiple": true,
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
    // The record, then all its properties at once.
    assert_eq!(history[0]["changes"].as_array().unwrap().len(), 2);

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
        assert_eq!(body["error"]["field"], format!("extended.{location}"));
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
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let id = account_schema(&client, json!([])).await;
    let color = add_field(
        &client,
        &id,
        json!({ "key": "color", "labels": { "fr": "Couleur" }, "type": "choice", "options": choices(&["red", "blue"]) }),
    )
    .await;
    let note = add_field(
        &client,
        &id,
        json!({ "key": "note", "labels": { "fr": "Note" }, "type": "text" }),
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
            json!({ "labels": { "fr": "Couleur" }, "multiple": false, "required": false, "options": choices(&["blue"]), "position": 0 }),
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
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let inner = schema(&client, "Inner", json!([])).await;
    let nested = json!({
        "key": "inner", "labels": { "fr": "x" }, "type": "object", "nested_schema_id": inner
    });
    let outer = schema(&client, "Outer", json!([nested])).await;

    let fields = format!("/schemas/{inner}/fields");
    for target in [&inner, &outer] {
        let field = json!({
            "key": "loop", "labels": { "fr": "x" }, "type": "object", "nested_schema_id": target
        });
        assert_eq!(
            client.send("POST", &fields, field).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
    }
    for field in [
        json!({ "key": "Bad key", "labels": { "fr": "x" }, "type": "text" }),
        json!({ "key": "a", "labels": { "fr": "x" }, "type": "choice" }),
        json!({ "key": "a", "labels": { "fr": "x" }, "type": "text", "nested_schema_id": outer }),
        json!({ "key": "a", "labels": { "fr": "x" }, "type": "text", "options": choices(&["b"]) }),
    ] {
        assert_eq!(
            client.send("POST", &fields, field).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
    }
    let duplicate = json!({ "key": "inner", "labels": { "fr": "x" }, "type": "text" });
    let (status, _) = client
        .send("POST", &format!("/schemas/{outer}/fields"), duplicate)
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
}

#[sqlx::test(migrations = false)]
async fn schemas_belong_to_one_tenant(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let first = client(&db, &app, "First").await;
    let second = client(&db, &app, "Second").await;
    let secret = json!([{ "key": "secret", "labels": { "fr": "x" }, "type": "text" }]);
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
    let field =
        json!({ "key": "a", "labels": { "fr": "x" }, "type": "object", "nested_schema_id": id });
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
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let schema = client
        .ok("PUT", "/schemas/tables/accounts", Value::Null)
        .await;
    let path = format!("/schemas/{}", schema["id"].as_str().unwrap());
    let mut ids = Vec::new();
    for key in ["a", "b", "c"] {
        let field = json!({ "key": key, "labels": { "fr": key }, "type": "text" });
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

#[sqlx::test(migrations = false)]
async fn a_name_is_only_used_once_per_table(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    assert_eq!(
        client.status("PUT", "/schemas/tables/x", Value::Null).await,
        404
    );
    let id = account_schema(&client, json!([])).await;
    let fields = format!("/schemas/{id}/fields");
    let text =
        |key: &str, label: &str| json!({ "key": key, "labels": { "fr": label }, "type": "text" });
    let size = client.ok("POST", &fields, text("size", "Effectif")).await;
    let old = client.ok("POST", &fields, text("old", "Ancien")).await;
    let path = |field: &Value| format!("{fields}/{}", field["id"].as_str().unwrap());
    let archive = format!("{}/archive", path(&old));
    client.ok("POST", &archive, Value::Null).await;

    let refused = async |method, path: &str, body| {
        let (status, body) = client.send(method, path, body).await;
        assert_eq!(status, StatusCode::CONFLICT, "{body}");
        body["error"].clone()
    };
    // Those of the table itself, whatever the case, accents and spaces.
    for label in ["Statut", " STATUT ", "responsablé", "Numéro  de TVA"] {
        let refusal = refused("POST", &fields, text("a", label)).await;
        assert_eq!(refusal["field"], "labels.fr");
        assert_eq!(refusal["reason"], "column_exists", "{refusal}");
    }
    let refusal = refused("POST", &fields, text("a", "effectif")).await;
    let exists = |name: &str, archived: bool| {
        json!({
            "code": "conflict", "field": "labels.fr", "reason": "property_exists",
            "name": name, "archived": archived,
        })
    };
    assert_eq!(refusal, exists("Effectif", false));
    let refusal = refused("POST", &fields, text("a", "Ancien")).await;
    assert_eq!(refusal, exists("Ancien", true));

    let named = |label: &str| json!({ "labels": { "fr": label }, "multiple": false, "required": true, "position": 0 });
    refused("PUT", &path(&size), named("Nom")).await;
    client.ok("PUT", &path(&size), named("effectif")).await;

    // A structure has names of its own.
    let sites = json!({ "key": "sites", "labels": { "fr": "Sites" }, "type": "object" });
    let sites = client.ok("POST", &fields, sites).await;
    let nested = sites["nested_schema_id"].as_str().unwrap();
    add_field(&client, nested, text("name", "Nom")).await;
}

#[sqlx::test(migrations = false)]
async fn only_unused_fields_are_deleted(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let id = account_schema(&client, json!([])).await;
    let note = json!({ "key": "note", "labels": { "fr": "Note" }, "type": "text" });
    let note = add_field(&client, &id, note).await;
    let spare = json!({ "key": "spare", "labels": { "fr": "Libre" }, "type": "text" });
    let spare = add_field(&client, &id, spare).await;
    let sites =
        json!({ "key": "sites", "labels": { "fr": "Sites" }, "type": "object", "multiple": true });
    let sites = client
        .ok("POST", &format!("/schemas/{id}/fields"), sites)
        .await;
    let nested = sites["nested_schema_id"].as_str().unwrap();
    let sites = sites["id"].as_str().unwrap();
    let city = json!({ "key": "city", "labels": { "fr": "Ville" }, "type": "text" });
    let city = add_field(&client, nested, city).await;
    let area = json!({ "key": "area", "labels": { "fr": "Surface" }, "type": "number" });
    let area = add_field(&client, nested, area).await;

    let values = json!({ "note": "x", "sites": [{ "city": "Lyon" }] });
    let created = client.ok("POST", "/accounts", account(values)).await;
    let used = async || {
        let used = client.ok("GET", "/schemas/used", Value::Null).await;
        let mut used: Vec<String> = serde_json::from_value(used).unwrap();
        used.sort();
        used
    };
    let sorted = |ids: &[&str]| {
        let mut ids: Vec<String> = ids.iter().map(|id| (*id).to_owned()).collect();
        ids.sort();
        ids
    };
    assert_eq!(used().await, sorted(&[&note, sites, &city]));

    let delete = async |schema: &str, field: &str| {
        let path = format!("/schemas/{schema}/fields/{field}");
        client.status("DELETE", &path, Value::Null).await
    };
    for (schema, field, status) in [
        (id.as_str(), note.as_str(), 409),
        (&id, sites, 409),
        (nested, &city, 409),
        (&id, &area, 404),
        (nested, &area, 204),
        (&id, &spare, 204),
        (&id, &spare, 404),
    ] {
        assert_eq!(delete(schema, field).await, status);
    }
    // Another tenant sees and deletes nothing.
    let other = crate::common::client(&db, &app, "Other").await;
    assert_eq!(other.get("/schemas/used").await.1, json!([]));
    let path = format!("/schemas/{id}/fields/{note}");
    assert_eq!(other.status("DELETE", &path, Value::Null).await, 404);

    // Once emptied, everything can go, with the structure.
    let path = format!("/accounts/{}", created["id"].as_str().unwrap());
    assert_eq!(update(&client, &path, 1, account(json!({}))).await.0, 200);
    assert_eq!(used().await, sorted(&[]));
    assert_eq!(delete(&id, &note).await, 204);
    assert_eq!(delete(&id, sites).await, 204);
    assert_eq!(client.get(&format!("/schemas/{nested}")).await.0, 404);
    // The past still reads.
    let events = client
        .ok("GET", &format!("{path}/history"), Value::Null)
        .await;
    let at = events[1]["occurred_at"]
        .as_str()
        .unwrap()
        .replace('+', "%2B");
    let past = client
        .ok("GET", &format!("{path}?at={at}"), Value::Null)
        .await;
    assert_eq!(past["extended"]["note"], "x");
}

/// What is made for the properties of the accounts: name and type of the columns,
/// and those of the values in the other tables, if not a group.
async fn columns(pool: &PgPool, tenant: &str) -> Vec<(String, String)> {
    sqlx::query_as(
        "SELECT attname::text, format_type(atttypid, atttypmod) FROM pg_attribute
         WHERE attrelid = 'accounts.accounts'::regclass AND NOT attisdropped
             AND starts_with(attname, 'x_')
         UNION ALL
         SELECT relname::text, 'table' || COALESCE(' of ' || format_type(atttypid, atttypmod), '')
         FROM pg_class c LEFT JOIN pg_attribute ON attrelid = c.oid AND attname = 'value'
         WHERE relnamespace = 'accounts'::regnamespace AND relkind = 'r'
             AND starts_with(relname, 'x_')
         ORDER BY 1",
    )
    .fetch_all(&inside(pool, tenant).await)
    .await
    .unwrap()
}

#[sqlx::test(migrations = false)]
async fn each_property_is_a_column_or_a_table_of_one_tenant(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let first = client(&db, &app, "First").await;
    client(&db, &app, "Second").await;
    let id = account_schema(&first, json!([])).await;
    let long = "k".repeat(63);
    let fields = format!("/schemas/{id}/fields");
    let mut expected = Vec::new();
    for (key, kind, multiple, column) in [
        ("order", "text", false, "text"),
        ("name", "number", false, "numeric"),
        ("select", "boolean", false, "boolean"),
        ("since", "date", false, "date"),
        ("size", "choice", false, "text"),
        ("place", "object", false, "table"),
        ("tags", "text", true, "table of text"),
        ("notes", "number", true, "table of numeric"),
        ("flags", "boolean", true, "table of boolean"),
        ("dates", "date", true, "table of date"),
        ("sizes", "choice", true, "table of text"),
        ("places", "object", true, "table"),
        (long.as_str(), "text", false, "text"),
    ] {
        let mut field =
            json!({ "key": key, "labels": { "fr": key }, "type": kind, "multiple": multiple });
        // A name of the table itself is refused, not its key.
        field["labels"]["fr"] = json!(format!("p {key}"));
        if kind == "choice" {
            field["options"] = choices(&["PME", "l'autre \"une\""]);
        }
        let field = first.ok("POST", &fields, field).await;
        let name = field["column_name"].as_str().unwrap().to_owned();
        assert_eq!(name, format!("x_{}", &key[..key.len().min(54)]));
        expected.push((name, column.to_owned()));
    }
    expected.sort();
    assert_eq!(columns(&pool, "First").await, expected);
    assert_eq!(columns(&pool, "Second").await, []);

    // Each type comes back as it was given.
    let values = json!({
        "order": "l'un, {\"deux\"} \\ NULL", "name": -0.1, "select": false,
        "since": "0001-01-01", "size": "l'autre \"une\"",
        "tags": ["a,b", "NULL", "\"", "{}"], "notes": [3, 1.5, 2], "flags": [true, false],
        "dates": ["9999-12-31", "2024-02-29"], "sizes": ["PME", "PME"], long: "x",
    });
    let created = first.ok("POST", "/accounts", account(values.clone())).await;
    let path = format!("/accounts/{}", created["id"].as_str().unwrap());
    assert_eq!(first.get(&path).await.1["extended"], values);
    let far = json!({ "since": "+10000-01-01" });
    assert_eq!(update(&first, &path, 1, account(far)).await.0, 422);
    assert_eq!(update(&first, &path, 1, account(json!({}))).await.0, 200);
    assert_eq!(first.get(&path).await.1["extended"], json!({}));
}

#[sqlx::test(migrations = false)]
async fn a_column_goes_with_its_property(pool: PgPool) {
    let db = db(&pool).await;
    let client = client(&db, &app(&db), "Tenant").await;
    let id = account_schema(&client, json!([])).await;
    let size = json!({ "key": "size", "labels": { "fr": "Effectif" }, "type": "number" });
    let field = add_field(&client, &id, size.clone()).await;
    let created = client
        .ok("POST", "/accounts", account(json!({ "size": 10 })))
        .await;
    let path = format!("/accounts/{}", created["id"].as_str().unwrap());
    let act = async |action: &str| {
        let path = format!("/schemas/{id}/fields/{field}/{action}");
        client.ok("POST", &path, Value::Null).await;
    };

    // Archived, it keeps its values.
    act("archive").await;
    assert_eq!(client.get(&path).await.1["extended"], json!({}));
    assert_eq!(update(&client, &path, 1, account(json!({}))).await.0, 200);
    assert_eq!(columns(&pool, "Tenant").await.len(), 1);
    let delete = format!("/schemas/{id}/fields/{field}");
    assert_eq!(client.status("DELETE", &delete, Value::Null).await, 409);
    act("restore").await;
    assert_eq!(client.get(&path).await.1["extended"], json!({ "size": 10 }));

    // Deleted, its column goes. Another with the same key gets a new one: the
    // history still has values of the first.
    assert_eq!(update(&client, &path, 1, account(json!({}))).await.0, 200);
    client.ok("DELETE", &delete, Value::Null).await;
    assert_eq!(columns(&pool, "Tenant").await, []);
    let mut text = size;
    text["type"] = json!("text");
    add_field(&client, &id, text).await;
    let expected = [("x_size_2".to_owned(), "text".to_owned())];
    assert_eq!(columns(&pool, "Tenant").await, expected);
    // Those already connected write in the table as it became.
    let second = client
        .ok("POST", "/accounts", account(json!({ "size": "big" })))
        .await;
    assert_eq!(second["extended"], json!({ "size": "big" }));
}

/// Someone reads the accounts for a long time: a property must not make
/// everybody wait behind.
#[sqlx::test(migrations = false)]
async fn a_busy_table_gets_no_property(pool: PgPool) {
    let db = db(&pool).await;
    let client = client(&db, &app(&db), "Tenant").await;
    let id = account_schema(&client, json!([])).await;
    let mut reader = inside(&pool, "Tenant").await.begin().await.unwrap();
    sqlx::query("SELECT FROM accounts.accounts")
        .execute(&mut *reader)
        .await
        .unwrap();
    let field = |key: &str| json!({ "key": key, "labels": { "fr": key }, "type": "text" });
    let fields = format!("/schemas/{id}/fields");
    let (status, body) = client.send("POST", &fields, field("note")).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["error"]["reason"], "table_busy");
    // Neither the property nor its column.
    let kept = client.get(&format!("/schemas/{id}")).await.1;
    assert_eq!(kept["fields"], json!([]));
    drop(reader);
    assert_eq!(columns(&pool, "Tenant").await, []);

    // Two people at once: only one has the key.
    let (one, two) = tokio::join!(
        client.send("POST", &fields, field("note")),
        client.send(
            "POST",
            &fields,
            json!({ "key": "note", "labels": { "fr": "Autre" }, "type": "number" })
        ),
    );
    let mut answers = [one, two];
    answers.sort_by_key(|(status, _)| *status);
    assert_eq!(answers[0].0, StatusCode::CREATED);
    assert_eq!(answers[1].0, StatusCode::CONFLICT);
    assert_eq!(answers[1].1["error"]["reason"], "key_taken");
    assert_eq!(columns(&pool, "Tenant").await.len(), 1);
}
