//! The tables of the properties that have several values, and of the groups:
//! they only depend on the properties as they are.

use std::time::Duration;

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::batches::{BATCH, CLOSE, open};
use crate::common::{Client, app, client, db, fill, inside};
use crate::copies::{ENVIRONMENTS, count, reason};
use crate::going_back::BACK;
use crate::updates::{ended, update_of};

/// Every type, and a group with a group.
const FIELDS: [(&str, &str); 7] = [
    ("tag", "text"),
    ("note", "number"),
    ("flag", "boolean"),
    ("day", "date"),
    ("size", "list"),
    ("site", "object"),
    ("a__b", "text"),
];
const NESTED: [(&str, &str); 3] = [("code", "text"), ("floor", "object"), ("a__b", "number")];
const DEEP: [(&str, &str); 3] = [("room", "text"), ("area", "number"), ("use", "list")];

fn field(key: &str, kind: &str, multiple: bool) -> Value {
    let mut field = json!({ "key": key, "labels": { "fr": format!("Le {key}") }, "type": kind,
                            "multiple": multiple });
    if kind == "list" {
        field["new_list"] = json!({ "labels": { "fr": format!("Liste {key}") } });
    }
    field
}

/// Where a property is changed.
type Fields = Vec<(String, Value)>;

async fn add(client: &Client, schema: &str, field: Value) -> (String, Value) {
    let path = format!("/schemas/{schema}/fields");
    let field = client.ok("POST", &path, field).await;
    let path = format!("{path}/{}", field["id"].as_str().unwrap());
    if let Some(list) = field["list"].as_str() {
        fill(client, list, &["S", "M", "L"]).await;
    }
    (path, field)
}

async fn accounts(client: &Client) -> String {
    let schema = client.ok("PUT", "/schemas/tables/accounts", Value::Null);
    schema.await["id"].as_str().unwrap().to_owned()
}

async fn add_all(client: &Client, multiple: bool) -> Fields {
    let mut all = Vec::new();
    let mut schema = accounts(client).await;
    for fields in [&FIELDS[..], &NESTED, &DEEP] {
        let mut group = String::new();
        for (key, kind) in fields {
            let added = add(client, &schema, field(key, kind, multiple)).await;
            if let Some(nested) = added.1["nested_schema_id"].as_str() {
                nested.clone_into(&mut group);
            }
            all.push(added);
        }
        schema = group;
    }
    all
}

async fn switch(client: &Client, path: &str, field: &Value, multiple: bool) -> (StatusCode, Value) {
    let input = json!({ "labels": field["labels"], "multiple": multiple, "required": false,
                        "position": field["position"] });
    client.send("PUT", path, input).await
}

/// Everything about the tables of the accounts, but the order of the columns.
async fn structure(pool: &PgPool, tenant: &str) -> Vec<String> {
    sqlx::query_scalar(
        "WITH tables AS (
             SELECT oid, relname FROM pg_class
             WHERE relnamespace = 'accounts'::regnamespace AND relkind = 'r'
         )
         SELECT concat_ws(' ', relname, attname, format_type(atttypid, atttypmod), attnotnull,
                          pg_get_expr(adbin, adrelid)) AS line
         FROM tables t JOIN pg_attribute a ON attrelid = t.oid AND attnum > 0 AND NOT attisdropped
             LEFT JOIN pg_attrdef ON adrelid = t.oid AND adnum = attnum
         UNION ALL
         SELECT concat_ws(' ', relname, conname, pg_get_constraintdef(c.oid))
         FROM tables t JOIN pg_constraint c ON conrelid = t.oid
         UNION ALL
         SELECT concat_ws(' ', relname, pg_get_indexdef(indexrelid))
         FROM tables t JOIN pg_index ON indrelid = t.oid
         UNION ALL
         SELECT concat_ws(' ', relname, pg_get_triggerdef(g.oid))
         FROM tables t JOIN pg_trigger g ON tgrelid = t.oid AND NOT tgisinternal
         UNION ALL
         SELECT pg_get_functiondef(oid) FROM pg_proc WHERE pronamespace = 'accounts'::regnamespace
         ORDER BY line",
    )
    .fetch_all(&inside(pool, tenant).await)
    .await
    .unwrap()
}

fn account(extended: &Value) -> Value {
    json!({ "name": "ACME", "status": "customer", "extended": extended })
}

fn single() -> Value {
    json!({
        "tag": "l'un \"deux\" \\ {}", "note": 1.5, "flag": false, "day": "2024-02-29", "size": "m",
        "site": { "code": "A", "floor": { "room": "R", "area": 12, "use": "s" }, "a__b": 7 }, "a__b": "x",
    })
}

fn several() -> Value {
    json!({
        "tag": ["l'un \"deux\" \\ {}"], "note": [1.5], "flag": [false], "day": ["2024-02-29"],
        "size": ["m"], "a__b": ["x"],
        "site": [{ "code": ["A"], "floor": [{ "room": ["R"], "area": [12], "use": ["s"] }], "a__b": [7] }],
    })
}

/// In every order, whether a group changes before or after its fields.
#[sqlx::test(migrations = false)]
async fn the_structure_only_depends_on_the_properties(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    for (to, before, after) in [(true, single(), several()), (false, several(), single())] {
        let direct = client(&db, &app, &format!("Direct {to}")).await;
        add_all(&direct, to).await;
        let expected = structure(&pool, &format!("Direct {to}")).await;
        let tables = expected
            .iter()
            .filter(|line| line.contains("PRIMARY KEY ("));
        assert!(tables.count() > 5, "{expected:#?}");
        for reversed in [false, true] {
            let name = format!("Changed {to} {reversed}");
            let changed = client(&db, &app, &name).await;
            let mut fields = add_all(&changed, !to).await;
            if reversed {
                fields.reverse();
            }
            let made = changed.ok("POST", "/accounts", account(&before)).await;
            let empty = changed.ok("POST", "/accounts", account(&json!({}))).await;
            for (path, field) in &fields {
                let answer = switch(&changed, path, field, to).await;
                assert_eq!(answer.0, StatusCode::OK, "{path} {}", answer.1);
            }
            let found = structure(&pool, &name).await;
            pretty(&found, &expected);
            // The values followed.
            for (record, values) in [(made, &after), (empty, &json!({}))] {
                let path = format!("/accounts/{}", record["id"].as_str().unwrap());
                assert_eq!(&changed.get(&path).await.1["extended"], values);
            }
            // There and back.
            for (path, field) in &fields {
                assert_eq!(switch(&changed, path, field, !to).await.0, 200);
            }
            for (path, field) in &fields {
                assert_eq!(switch(&changed, path, field, to).await.0, 200);
            }
            pretty(&structure(&pool, &name).await, &expected);
        }
    }
}

/// Shows what differs only.
fn pretty(found: &[String], expected: &[String]) {
    let less: Vec<_> = expected.iter().filter(|l| !found.contains(l)).collect();
    let more: Vec<_> = found.iter().filter(|l| !expected.contains(l)).collect();
    assert!(less.is_empty() && more.is_empty(), "{less:#?} {more:#?}");
}

#[sqlx::test(migrations = false)]
async fn several_values_are_not_lost(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let schema = accounts(&client).await;
    let (tag, tag_field) = add(&client, &schema, field("tag", "text", true)).await;
    // The same group is used twice.
    let group = client
        .ok("POST", "/schemas", json!({ "name": "Lieu" }))
        .await;
    let group = group["id"].as_str().unwrap();
    let (code, code_field) = add(&client, group, field("code", "text", true)).await;
    let mut groups = Vec::new();
    for key in ["first", "second"] {
        let mut place = field(key, "object", true);
        place["nested_schema_id"] = json!(group);
        groups.push(add(&client, &schema, place).await);
    }
    let mut paths = Vec::new();
    for extended in [
        json!({ "tag": ["a", "b"], "first": [{ "code": ["a", "b"] }, { "code": ["c", "d"] }],
                "second": [{ "code": ["a", "b"] }] }),
        json!({ "tag": ["a"], "second": [{ "code": ["a", "b"] }] }),
        json!({ "tag": ["a", "b", "c"], "first": [{ "code": ["a"] }] }),
    ] {
        let made = client.ok("POST", "/accounts", account(&extended)).await;
        paths.push(format!("/accounts/{}", made["id"].as_str().unwrap()));
    }
    let before = structure(&pool, "Tenant").await;
    let refused = async |path: &str, field: &Value, count: i64| {
        let (status, body) = switch(&client, path, field, false).await;
        let expected = json!({ "code": "conflict", "field": "multiple",
                               "reason": "several_values", "count": count });
        assert_eq!((status, &body["error"]), (StatusCode::CONFLICT, &expected));
    };
    refused(&tag, &tag_field, 2).await;
    // Each record is counted once.
    refused(&code, &code_field, 2).await;
    refused(&groups[0].0, &groups[0].1, 1).await;
    pretty(&structure(&pool, "Tenant").await, &before);

    // Once corrected.
    for path in [&paths[0], &paths[2]] {
        let change = json!({ "version": 1, "account": account(&json!({ "tag": ["b"] })) });
        client.ok("PUT", path, change).await;
    }
    let answer = switch(&client, &tag, &tag_field, false).await;
    assert_eq!(answer.0, StatusCode::OK, "{}", answer.1);
    let account = client.ok("GET", &paths[0], Value::Null).await;
    assert_eq!(account["extended"], json!({ "tag": "b" }));

    // While people work, nothing changes either.
    let mut reader = inside(&pool, "Tenant").await.begin().await.unwrap();
    sqlx::query("SELECT FROM accounts.accounts")
        .execute(&mut *reader)
        .await
        .unwrap();
    let answer = switch(&client, &tag, &tag_field, true).await;
    assert_eq!(reason(&answer), (409, "table_busy"));
}

#[sqlx::test(migrations = false)]
async fn the_history_tells_what_is_in_inner_tables(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let schema = accounts(&client).await;
    let (tag, tag_field) = add(&client, &schema, field("tag", "text", true)).await;
    let (_, site) = add(&client, &schema, field("site", "object", true)).await;
    let nested = site["nested_schema_id"].as_str().unwrap();
    add(&client, nested, field("code", "text", false)).await;
    add(&client, nested, field("phone", "text", true)).await;
    let first = json!({ "tag": ["a", "b"], "site": [{ "code": "A", "phone": ["1", "2"] }] });
    let made = client.ok("POST", "/accounts", account(&first)).await;
    let path = format!("/accounts/{}", made["id"].as_str().unwrap());
    let second = json!({ "tag": ["b"],
                         "site": [{ "code": "B" }, { "code": "C", "phone": ["3"] }] });
    let change = json!({ "version": 1, "account": account(&second) });
    client.ok("PUT", &path, change).await;

    let history = format!("{path}/history");
    let events = client.ok("GET", &history, Value::Null).await;
    assert_eq!(events.as_array().unwrap().len(), 2, "{events}");
    let last = events[0]["changes"].as_array().unwrap();
    // The rows added, changed and removed are told with their record, once.
    let change = last.last().unwrap();
    assert_eq!(change["table_name"], "accounts.accounts");
    assert_eq!(change["before"]["x_tag"], json!(["a", "b"]));
    assert_eq!(change["after"]["x_tag"], json!(["b"]));
    assert_eq!(change["before"]["x_site"], first["site"]);
    assert_eq!(change["after"]["x_site"], second["site"]);

    // The past still reads, whatever a property became since.
    let answer = switch(&client, &tag, &tag_field, false).await;
    assert_eq!(answer.0, StatusCode::OK, "{}", answer.1);
    let events = client.ok("GET", &history, Value::Null).await;
    let events = events.as_array().unwrap();
    let at = events.last().unwrap()["occurred_at"].as_str().unwrap();
    let past = format!("{path}?at={}", at.replace('+', "%2B"));
    let past = client.ok("GET", &past, Value::Null).await;
    assert_eq!(past["extended"], first);

    // Other programs than this one are told as well.
    let tenant = inside(&pool, "Tenant").await;
    let mut tx = tenant.begin().await.unwrap();
    let phones: Vec<String> = sqlx::query_scalar(
        "SELECT relname::text FROM pg_class
         WHERE relname LIKE 'x\\_site\\_\\_%' AND relkind = 'r'",
    )
    .fetch_all(&mut *tx)
    .await
    .unwrap();
    assert_eq!(phones, ["x_site__phone"]);
    let snapshots = "accounts.accounts_history";
    let before = count(&tenant, snapshots).await;
    sqlx::raw_sql(
        "SELECT set_config('app.operation_id', gen_random_uuid()::text, true),
                set_config('app.actor', 'test', true);
         INSERT INTO kernel.events (operation_id, actor, kind, entity_id, version, tracking_id)
         SELECT kernel.current_operation(), 'test', 'account.updated', id, 1, 0
         FROM accounts.accounts;
         UPDATE accounts.x_site__phone SET value = '4';
         UPDATE accounts.x_site__phone SET value = '4';",
    )
    .execute(&mut *tx)
    .await
    .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(count(&tenant, snapshots).await, before + 1);
    let account = client.ok("GET", &path, Value::Null).await;
    assert_eq!(account["extended"]["site"][1]["phone"], json!(["4"]));

    // No row without its record, and none is left behind.
    let orphan = sqlx::query(
        "INSERT INTO accounts.x_site (parent_id, position) VALUES (gen_random_uuid(), 1)",
    )
    .execute(&tenant)
    .await
    .unwrap_err();
    let code = orphan.as_database_error().unwrap().code().unwrap();
    assert_eq!(code, "23503");
    let mut tx = tenant.begin().await.unwrap();
    sqlx::raw_sql(
        "SELECT set_config('app.operation_id', gen_random_uuid()::text, true),
                set_config('app.actor', 'test', true);
         DELETE FROM accounts.accounts;",
    )
    .execute(&mut *tx)
    .await
    .unwrap();
    for table in ["accounts.x_site", "accounts.x_site__phone"] {
        let left: i64 =
            sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*) FROM {table}")))
                .fetch_one(&mut *tx)
                .await
                .unwrap();
        assert_eq!(left, 0, "{table}");
    }
}

/// With the real Supabase and Greenmask.
#[sqlx::test(migrations = false)]
async fn a_version_waits_for_several_values_to_be_corrected(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = crate::batches::norelia(&db).await;
    let claire = &norelia.client;
    let schema = accounts(claire).await;
    let (tag, tag_field) = add(claire, &schema, field("tag", "text", true)).await;
    let (note, note_field) = add(claire, &schema, field("note", "number", false)).await;
    let extended = json!({ "tag": ["a"], "note": 3 });
    let copied = claire.ok("POST", "/accounts", account(&extended)).await;
    let copied = format!("/accounts/{}", copied["id"].as_str().unwrap());
    let copy = norelia.copy(norelia.input("Recette")).await;
    let behind = norelia.copy(norelia.input("Essais")).await;
    let recette = norelia.within(&copy);
    let essais = norelia.within(&behind);
    let base = copy["version"]["number"].as_i64().unwrap();
    let mut paths = Vec::new();
    for (client, tags) in [(claire, 2), (claire, 3), (claire, 1), (&essais, 2)] {
        let tags: Vec<_> = ["a", "b", "c"].into_iter().take(tags).collect();
        let extended = json!({ "tag": tags, "note": 3 });
        let made = client.ok("POST", "/accounts", account(&extended)).await;
        paths.push(format!("/accounts/{}", made["id"].as_str().unwrap()));
    }

    // What is given up leaves nothing, and the records keep their values.
    let before = structure(&pool, "Recette").await;
    open(&recette).await;
    let answer = switch(&recette, &note, &note_field, true).await;
    assert_eq!(answer.0, StatusCode::OK, "{}", answer.1);
    let found = recette.ok("GET", &copied, Value::Null).await;
    assert_eq!(found["extended"], json!({ "tag": ["a"], "note": [3] }));
    // Several are tried: only the first one stays.
    let tried = json!({ "tag": ["a"], "note": [7, 3, 5] });
    let tried = recette.ok("POST", "/accounts", account(&tried)).await;
    let tried = format!("/accounts/{}", tried["id"].as_str().unwrap());
    let shown = recette.ok("GET", BACK, Value::Null).await;
    let lost = &shown["lost"][0];
    assert_eq!(
        (&lost["loss"], &lost["count"], &lost["title"]["fr"]),
        (&json!("several"), &json!(1), &json!("Le note")),
        "{shown}"
    );
    recette.ok("DELETE", BATCH, Value::Null).await;
    pretty(&structure(&pool, "Recette").await, &before);
    let found = recette.ok("GET", &copied, Value::Null).await;
    assert_eq!(found["extended"], json!({ "tag": ["a"], "note": 3 }));
    let found = recette.ok("GET", &tried, Value::Null).await;
    assert_eq!(found["extended"], json!({ "tag": ["a"], "note": 7 }));

    open(&recette).await;
    for (path, field, multiple) in [(&tag, &tag_field, false), (&note, &note_field, true)] {
        let answer = switch(&recette, path, field, multiple).await;
        assert_eq!(answer.0, StatusCode::OK, "{}", answer.1);
    }
    recette
        .ok("POST", CLOSE, json!({ "name": "Étiquette" }))
        .await;
    let update = update_of(&copy);
    let before = structure(&pool, "Norélia").await;
    let shown = claire.ok("GET", &update, Value::Null).await;
    let changes = shown["changes"].as_array().unwrap();
    let mut several: Vec<_> = changes.iter().map(|change| &change["several"]).collect();
    several.sort_by_key(|count| count.is_null());
    assert_eq!(several, [&json!(2), &Value::Null], "{shown}");
    let input = json!({ "version": base + 1, "choices": {} });
    let refused = json!({ "code": "conflict", "reason": "several_values_of",
                          "name": { "fr": "Le tag" }, "count": 2 });
    let answer = claire.send("POST", &update, input.clone()).await;
    assert_eq!(answer.0, StatusCode::CONFLICT);
    let mut error = answer.1["error"].clone();
    if error["field"].is_null() {
        error.as_object_mut().unwrap().remove("field");
    }
    assert_eq!(error, refused);
    pretty(&structure(&pool, "Norélia").await, &before);
    let shown = claire.ok("GET", ENVIRONMENTS, Value::Null).await;
    assert_eq!(shown["update"], Value::Null);

    // Once corrected.
    let correct = async |client: &Client, path: &str| {
        let extended = json!({ "tag": ["z"], "note": 3 });
        let change = json!({ "version": 1, "account": account(&extended) });
        client.ok("PUT", path, change).await;
    };
    correct(claire, &paths[0]).await;
    correct(claire, &paths[1]).await;
    claire.ok("POST", &update, input).await;
    let shown = ended(claire).await;
    assert_eq!(shown["update"]["failure"], Value::Null, "{shown}");
    let found = claire.ok("GET", &paths[0], Value::Null).await;
    assert_eq!(found["extended"], json!({ "tag": "z", "note": [3] }));
    pretty(
        &structure(&pool, "Norélia").await,
        &structure(&pool, "Recette").await,
    );

    // The same for a copy that takes this version.
    let last = "/environments/version";
    let answer = essais.send("POST", last, Value::Null).await;
    assert_eq!(reason(&answer), (409, "several_values_of"));
    assert_eq!(answer.1["error"]["count"], 1);
    correct(&essais, &paths[3]).await;
    essais.ok("POST", last, Value::Null).await;
    for _ in 0..600 {
        let found = essais.ok("GET", &paths[3], Value::Null).await;
        if found["extended"]["tag"] == "z" {
            pretty(
                &structure(&pool, "Essais").await,
                &structure(&pool, "Norélia").await,
            );
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("the copy never has the version");
}
