//! The properties that a tenant adds to the tables linked to an object: the
//! addresses, the e-mails, the phones, and the links between contacts and
//! accounts. They follow the rules of those of an object.

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::batches::{CLOSE, norelia, open};
use crate::common::{Client, app, client, db, fill, inside};
use crate::copies::{count, reason};
use crate::updates::{ended, update_of, used};

const TABLES: [&str; 4] = [
    "accounts.addresses",
    "contacts.emails",
    "contacts.phones",
    "contacts.links",
];

fn field(key: &str, kind: &str) -> Value {
    json!({ "key": key, "labels": { "fr": format!("Le {key}") }, "type": kind })
}

/// Returns the path of the property, with the property.
async fn add(client: &Client, table: &str, field: Value) -> (String, Value) {
    let path = format!("/schemas/tables/{table}");
    let schema = client.ok("PUT", &path, Value::Null).await;
    let path = format!("/schemas/{}/fields", schema["id"].as_str().unwrap());
    let made = client.ok("POST", &path, field).await;
    (format!("{path}/{}", id(&made)), made)
}

fn id(value: &Value) -> &str {
    value["id"].as_str().unwrap()
}

fn address(line1: &str, extended: &Value) -> Value {
    json!({ "kind": "billing", "line1": line1, "city": "Brest", "country": "FR",
            "extended": extended })
}

async fn history(client: &Client, path: &str) -> Vec<Value> {
    let path = format!("{path}/history");
    let events = client.ok("GET", &path, Value::Null).await;
    events.as_array().unwrap().clone()
}

/// What the history tells of a table, from the latest change.
async fn told(client: &Client, path: &str, table: &str) -> Vec<Value> {
    let events = history(client, path).await;
    let changes = events.iter();
    changes
        .flat_map(|event| event["changes"].as_array().unwrap())
        .filter(|change| change["table_name"] == table)
        .cloned()
        .collect()
}

#[sqlx::test(migrations = false)]
async fn an_address_has_its_own_properties(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    // The same name can be used on the account.
    add(&client, "accounts", field("hours", "text")).await;
    let account = client.create("Kerven", None).await;
    let path = format!("/accounts/{account}");
    let addresses = format!("{path}/addresses");
    let old = client
        .ok("POST", &addresses, address("1 rue", &json!({})))
        .await;
    assert_eq!(old["extended"], json!({}));

    let (hours, _) = add(&client, "accounts.addresses", field("hours", "text")).await;
    let mut days = field("days", "text");
    days["multiple"] = json!(true);
    add(&client, "accounts.addresses", days).await;
    let mut dock = field("dock", "list");
    dock["new_list"] = json!({ "labels": { "fr": "Quais" } });
    let (_, dock) = add(&client, "accounts.addresses", dock).await;
    fill(&client, dock["list"].as_str().unwrap(), &["Nord", "Sud"]).await;

    // Its columns keep their names, and so does the account.
    for name in ["Ville", "Compte"] {
        let schema = client.ok("GET", "/schemas", Value::Null).await;
        let schema = schema.as_array().unwrap().iter();
        let mut schema = schema.filter(|schema| schema["target"] == "accounts.addresses");
        let fields = format!("/schemas/{}/fields", id(schema.next().unwrap()));
        let same = json!({ "key": "same", "labels": { "fr": name }, "type": "text" });
        let answer = client.send("POST", &fields, same).await;
        assert_eq!(reason(&answer), (409, "column_exists"), "{}", answer.1);
    }

    let first = json!({ "hours": "8 h", "days": ["lundi", "mardi"], "dock": "nord" });
    let made = client
        .ok("POST", &addresses, address("2 rue", &first))
        .await;
    assert_eq!(made["extended"], first);
    let wrong = address("3 rue", &json!({ "dock": "est" }));
    let answer = client.send("POST", &addresses, wrong).await;
    assert_eq!(answer.0, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(answer.1["error"]["field"], "extended.dock");

    let second = json!({ "hours": "7 h", "days": ["jeudi"], "dock": "nord" });
    let address_path = format!("{addresses}/{}", id(&made));
    let changed = client
        .ok("PUT", &address_path, address("2 rue", &second))
        .await;
    assert_eq!(changed["extended"], second);
    let shown = client.ok("GET", &path, Value::Null).await;
    assert_eq!(shown["extended"], json!({}));
    assert_eq!(shown["addresses"][0]["extended"], json!({}));
    assert_eq!(shown["addresses"][1]["extended"], second);

    // The history of the account tells it, several values included.
    let changes = told(&client, &path, "accounts.addresses").await;
    let change = &changes[0];
    let last = changes
        .iter()
        .rfind(|c| c["row_id"] == change["row_id"] && c["before"]["x_days"] == first["days"]);
    let last = last.unwrap();
    assert_eq!(last["after"]["x_days"], json!(["jeudi"]));
    assert_eq!(last["after"]["account_id"], json!(account));

    // Nothing is counted but addresses.
    let counts = "/schemas/tables/accounts.addresses/counts";
    let counts = client.ok("GET", counts, Value::Null).await;
    assert!(counts.as_object().unwrap().values().all(|n| *n == 1));
    assert_eq!(counts.as_object().unwrap().len(), 3);
    let answer = client.send("DELETE", &hours, Value::Null).await;
    assert_eq!(reason(&answer), (409, "property_used"));

    // Removed with all that it had, which the past still tells.
    let at = history(&client, &path).await[0]["occurred_at"]
        .as_str()
        .unwrap()
        .to_owned();
    client.ok("DELETE", &address_path, Value::Null).await;
    let tenant = inside(&pool, "Tenant").await;
    assert_eq!(count(&tenant, "accounts.x_days").await, 0);
    let past = format!("{path}?at={}", at.replace('+', "%2B"));
    let past = client.ok("GET", &past, Value::Null).await;
    assert_eq!(past["addresses"][1]["extended"], second);
    let gone = &told(&client, &path, "accounts.addresses").await[0];
    assert_eq!(gone["action"], "delete");
    assert_eq!(gone["before"]["x_days"], json!(["jeudi"]));
}

#[sqlx::test(migrations = false)]
async fn a_required_property_only_holds_what_is_saved(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let account = client.create("Kerven", None).await;
    let addresses = format!("/accounts/{account}/addresses");
    let empty = address("1 rue", &json!({}));
    let old = client.ok("POST", &addresses, empty.clone()).await;
    for table in TABLES {
        let mut hours = field("hours", "text");
        hours["required"] = json!(true);
        add(&client, table, hours).await;
    }
    let refused = async |method: &str, path: &str, body: Value, field: &str| {
        let answer = client.send(method, path, body).await;
        assert_eq!(answer.0, StatusCode::UNPROCESSABLE_ENTITY, "{}", answer.1);
        assert_eq!(answer.1["error"]["field"], field);
    };
    // The account can still be saved.
    let change = json!({ "version": 1, "account": { "name": "Riou", "status": "prospect" } });
    client
        .ok("PUT", &format!("/accounts/{account}"), change)
        .await;
    refused("POST", &addresses, empty.clone(), "extended.hours").await;
    let path = format!("{addresses}/{}", id(&old));
    refused("PUT", &path, empty, "extended.hours").await;

    // A new contact tells which line is wrong.
    let work = |extended: Value| json!({ "kind": "work", "value": "a@b.fr", "extended": extended });
    let new = json!({ "contact": { "last_name": "Morvan" }, "emails": [work(json!({}))] });
    refused("POST", "/contacts", new, "emails[0].extended.hours").await;
    let hours = json!({ "hours": "8 h" });
    let new = json!({ "contact": { "last_name": "Morvan" }, "emails": [work(hours.clone())],
                      "account": { "account_id": account } });
    refused("POST", "/contacts", new.clone(), "account.extended.hours").await;
    let mut new = new;
    new["account"]["extended"] = hours.clone();
    let made = client.ok("POST", "/contacts", new).await;
    let shown = client
        .ok("GET", &format!("/contacts/{}", id(&made)), Value::Null)
        .await;
    assert_eq!(shown["emails"][0]["extended"], hours);
    assert_eq!(shown["accounts"][0]["extended"], hours);
}

#[sqlx::test(migrations = false)]
async fn a_contact_has_properties_on_each_line(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    for table in &TABLES[1..] {
        add(&client, table, field("note", "text")).await;
        let mut tags = field("tags", "text");
        tags["multiple"] = json!(true);
        add(&client, table, tags).await;
    }
    let account = client.create("Kerven", None).await;
    let contact = json!({ "contact": { "last_name": "Morvan" } });
    let contact = client.ok("POST", "/contacts", contact).await;
    let path = format!("/contacts/{}", id(&contact));
    let first = json!({ "note": "Le matin", "tags": ["a", "b"] });
    let second = json!({ "note": "Le soir", "tags": ["b"] });
    let line = |value: &str, extended: &Value| {
        let kind = if value.contains('@') {
            "work"
        } else {
            "mobile"
        };
        json!({ "kind": kind, "value": value, "extended": extended })
    };
    let mut lines = Vec::new();
    for (table, value) in [("emails", "a@b.fr"), ("phones", "0102030405")] {
        let made = client
            .ok("POST", &format!("{path}/{table}"), line(value, &first))
            .await;
        assert_eq!(made["extended"], first);
        lines.push((format!("{path}/{table}/{}", id(&made)), table, value));
    }
    let link = json!({ "account_id": account, "extended": first });
    client.ok("POST", &format!("{path}/accounts"), link).await;
    let link_path = format!("{path}/accounts/{account}");

    let at = history(&client, &path).await[0]["occurred_at"]
        .as_str()
        .unwrap()
        .to_owned();
    let change = json!({ "job_title": null, "extended": second });
    for _ in 0..2 {
        for (path, _, value) in &lines {
            let changed = client.ok("PUT", path, line(value, &second)).await;
            assert_eq!(changed["extended"], second);
        }
        client.ok("PUT", &link_path, change.clone()).await;
    }
    // The second time, nothing changed: nothing is told.
    assert_eq!(history(&client, &path).await.len(), 7);

    let shown = client.ok("GET", &path, Value::Null).await;
    let past = format!("{path}?at={}", at.replace('+', "%2B"));
    let past = client.ok("GET", &past, Value::Null).await;
    for table in ["emails", "phones", "accounts"] {
        assert_eq!(shown[table][0]["extended"], second, "{table}");
        assert_eq!(past[table][0]["extended"], first, "{table}");
    }
    for table in &TABLES[1..] {
        let changes = told(&client, &path, table).await;
        let number = TABLES[1..].iter().position(|name| name == table).unwrap();
        // The name of a column is never used twice.
        let column = ["x_tags", "x_tags_2", "x_tags_3"][number];
        let changed = |c: &Value| {
            c["before"][column] == first["tags"] && c["after"][column] == second["tags"]
        };
        assert!(changes.iter().any(changed), "{table} {changes:?}");
    }

    // The page of the account shows the link.
    let list = client
        .ok("GET", &format!("/contacts?account={account}"), Value::Null)
        .await;
    assert_eq!(list["items"][0]["accounts"][0]["extended"], second);

    // The journal names the property and its table.
    let events = client.ok("GET", "/events?event=contact.phone_updated", Value::Null);
    let event = format!("/events/{}", id(&events.await[0]));
    let event = client.ok("GET", &event, Value::Null).await;
    let changes = event["changes"].as_array().unwrap();
    let note = changes.iter().find(|change| change["after"] == "Le soir");
    let note = note.unwrap_or_else(|| panic!("{event}"));
    assert_eq!(note["extended"], "contacts.phones");
    assert_eq!(note["part"]["fr"], "Téléphones");
}

/// With the real Supabase and Greenmask.
#[sqlx::test(migrations = false)]
async fn a_version_tells_the_records_with_what_goes(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = norelia(&db).await;
    let claire = &norelia.client;
    let (hours, _) = add(claire, "accounts.addresses", field("hours", "text")).await;
    let mut dock = field("dock", "list");
    dock["new_list"] = json!({ "labels": { "fr": "Quais" } });
    let (_, dock) = add(claire, "accounts.addresses", dock).await;
    let list = dock["list"].as_str().unwrap();
    fill(claire, list, &["Nord", "Sud"]).await;
    let copy = norelia.copy(norelia.input("Recette")).await;
    let recette = norelia.within(&copy);

    let account = claire.create("Kerven", None).await;
    let path = format!("/accounts/{account}");
    for line1 in ["1 rue", "2 rue"] {
        let extended = json!({ "hours": "8 h", "dock": "nord" });
        let addresses = format!("{path}/addresses");
        claire
            .ok("POST", &addresses, address(line1, &extended))
            .await;
    }

    open(&recette).await;
    let (phone, _) = add(&recette, "contacts.phones", field("note", "text")).await;
    recette.ok("DELETE", &hours, Value::Null).await;
    let values = format!("/schemas/lists/{list}/values");
    let known = recette.ok("GET", &values, Value::Null).await;
    let north = known.as_array().unwrap().iter();
    let mut north = north.filter(|value| value["key"] == "nord");
    let north = format!("{values}/{}", id(north.next().unwrap()));
    recette.ok("DELETE", &north, Value::Null).await;
    recette.ok("POST", CLOSE, json!({ "name": "Quais" })).await;

    // Two addresses, but one account to open.
    let update = update_of(&copy);
    let shown = claire.ok("GET", &update, Value::Null).await;
    let used = used(&shown);
    let names: Vec<_> = used.iter().map(|one| (one.0.as_str(), one.1)).collect();
    assert_eq!(names, [("Le hours", 1), ("Nord", 1)], "{shown}");
    let choices = used.iter().map(|one| (one.2.as_str().unwrap(), "erase"));
    let choices: std::collections::HashMap<_, _> = choices.collect();
    let version = copy["version"]["number"].as_i64().unwrap() + 1;
    let input = json!({ "version": version, "choices": choices });
    claire.ok("POST", &update, input).await;
    let shown = ended(claire).await;
    assert_eq!(shown["update"]["failure"], Value::Null, "{shown}");

    let shown = claire.ok("GET", &path, Value::Null).await;
    let addresses = shown["addresses"].as_array().unwrap();
    assert_eq!(addresses.len(), 2);
    assert!(addresses.iter().all(|one| one["extended"] == json!({})));
    let phone = phone.rsplit_once('/').unwrap().0.to_owned();
    let schema = phone.trim_end_matches("/fields");
    let schema = claire.ok("GET", schema, Value::Null).await;
    assert_eq!(schema["target"], "contacts.phones");
}
