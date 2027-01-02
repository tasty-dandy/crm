//! Which fields tell who someone is: what the code says, and what each tenant adds.

use std::collections::BTreeSet;

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::batches::{BATCH, hold, lines, open, release};
use crate::common::{Client, app, client, db};
use crate::copies::reason;
use crate::modules::{MODULES, hugo};
use crate::objects::{close, field, id, ready, schema_of};

const PERSONAL: &str = "/schemas/personal";
const INDUSTRY: &str = "/schemas/personal/accounts.accounts/industry";

async fn all(client: &Client) -> Value {
    client.ok("GET", PERSONAL, Value::Null).await
}

/// Names of those that are, in one table.
fn marked(all: &Value, table: &str) -> Vec<String> {
    let fields = all["supplied"][table].as_object().unwrap().iter();
    let marked = fields.filter(|(_, field)| field["personal"] == true);
    marked.map(|(key, _)| key.clone()).collect()
}

fn say(personal: bool) -> Value {
    json!({ "personal": personal })
}

#[sqlx::test(migrations = false)]
async fn the_code_says_it_of_people(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let ada = client(&db, &app, "One").await;
    let shown = all(&ada).await;
    let people = ["first_name", "last_name"];
    assert_eq!(marked(&shown, "contacts.contacts"), people);
    assert_eq!(marked(&shown, "contacts.emails"), ["value"]);
    assert_eq!(marked(&shown, "contacts.phones"), ["value"]);
    assert_eq!(marked(&shown, "kernel.members"), ["email", "name"]);
    for table in ["accounts.accounts", "accounts.addresses"] {
        assert_eq!(marked(&shown, table), Vec::<String>::new());
    }
    assert_eq!(shown["added"], json!([]));

    // Any field that a diagram shows can be, but for the values of the lists.
    let structure = ada.ok("GET", "/structure", Value::Null).await;
    let tables = structure["tables"].as_array().unwrap().iter();
    let drawn: BTreeSet<_> = tables
        .filter(|table| table["kind"] != "list")
        .flat_map(|table| {
            let name = table["key"].as_str().unwrap();
            let fields = table["fields"].as_array().unwrap().iter();
            fields.map(move |field| (name, field["key"].as_str().unwrap()))
        })
        .collect();
    let told = shown["supplied"].as_object().unwrap().iter();
    let told: BTreeSet<_> = told
        .filter(|(table, _)| *table != "kernel.members")
        .flat_map(|(table, fields)| {
            let fields = fields.as_object().unwrap().keys();
            fields.map(move |key| (table.as_str(), key.as_str()))
        })
        .collect();
    assert_eq!(told, drawn);

    // It stays, for the reason that is told beforehand.
    let last = "contacts.contacts/last_name";
    let change = &shown["supplied"]["contacts.contacts"]["last_name"]["change"];
    assert_eq!(change["off"]["reason"], "personal_by_module");
    assert_eq!(change["names"]["fr"], "Donnée personnelle (RGPD)");
    let path = format!("{PERSONAL}/{last}");
    let refused = ada.send("PUT", &path, say(false)).await;
    assert_eq!(reason(&refused), (409, "personal_by_module"));
    assert_eq!(ada.ok("PUT", &path, say(true)).await["personal"], true);
    for nowhere in ["accounts.accounts/nothing", "nothing/name"] {
        let path = format!("{PERSONAL}/{nowhere}");
        assert_eq!(ada.status("PUT", &path, say(true)).await, 404);
    }
}

#[sqlx::test(migrations = false)]
async fn a_tenant_says_it_of_others_and_takes_it_back(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let ada = client(&db, &app, "One").await;
    let two = client(&db, &app, "Two").await;
    let saved = ada.ok("PUT", INDUSTRY, say(true)).await;
    assert_eq!(saved["personal"], true);
    assert_eq!(saved["change"]["off"], Value::Null);
    // Again: nothing happens.
    ada.ok("PUT", INDUSTRY, say(true)).await;
    assert_eq!(marked(&all(&ada).await, "accounts.accounts"), ["industry"]);
    let nothing = Vec::<String>::new();
    assert_eq!(marked(&all(&two).await, "accounts.accounts"), nothing);
    ada.ok("PUT", INDUSTRY, say(false)).await;
    ada.ok("PUT", INDUSTRY, say(false)).await;
    assert_eq!(marked(&all(&ada).await, "accounts.accounts"), nothing);

    let events = "/events?object=personal_field";
    let events = ada.ok("GET", events, Value::Null).await;
    let events = events.as_array().unwrap();
    let names: Vec<_> = events.iter().map(|event| &event["event"]).collect();
    let expected = ["personal_field.unmarked", "personal_field.marked"];
    assert_eq!(names, expected);
    assert!(
        events.iter().all(|event| event["actor"] == "token:test"),
        "{events:?}"
    );
}

#[sqlx::test(migrations = false)]
async fn a_field_that_was_added_is_changed_with_the_rest(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let ada = client(&db, &app, "One").await;
    // Nothing of an account is someone, until it is said.
    let accounts = schema_of(&ada, "accounts").await;
    let badge = ada
        .ok("POST", &accounts, field("badge", "Badge", "text"))
        .await;
    assert_eq!(badge["personal"], false);
    let emails = schema_of(&ada, "contacts.emails").await;
    let note = ada.ok("POST", &emails, field("note", "Note", "text")).await;
    assert_eq!(note["personal"], true);

    // All that is in a group is as personal as the group.
    let group = ada
        .ok("POST", &accounts, field("owner", "Dirigeant", "object"))
        .await;
    let inner = format!(
        "/schemas/{}/fields",
        group["nested_schema_id"].as_str().unwrap()
    );
    let age = ada.ok("POST", &inner, field("age", "Âge", "number")).await;
    assert_eq!(age["personal"], false);
    let added = async |expected: &[&Value]| {
        let mut ids: Vec<_> = expected.iter().map(|one| id(one)).collect();
        ids.sort_unstable();
        assert_eq!(all(&ada).await["added"], json!(ids));
    };
    added(&[&note]).await;
    let change = async |fields: &str, one: &Value, personal: bool| {
        let input = json!({ "labels": one["labels"], "multiple": one["multiple"],
                            "required": false, "position": 0, "personal": personal });
        let path = format!("{fields}/{}", id(one));
        ada.ok("PUT", &path, input).await;
    };
    change(&accounts, &group, true).await;
    added(&[&note, &group, &age]).await;
    change(&accounts, &group, false).await;
    change(&inner, &age, true).await;
    change(&accounts, &badge, true).await;
    change(&emails, &note, false).await;
    added(&[&badge, &age]).await;
}

/// It is a setting: it goes from a copy to the production with the others.
#[sqlx::test(migrations = false)]
async fn it_follows_the_versions(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, _, recette) = ready(&db).await;
    let claire = &norelia.client;
    // Their settings are locked, and it is told.
    let shown = all(claire).await;
    let change = &shown["supplied"]["accounts.accounts"]["industry"]["change"];
    assert_eq!(change["off"]["reason"], "settings_locked");
    let refused = claire.send("PUT", INDUSTRY, say(true)).await;
    assert_eq!(reason(&refused), (409, "settings_locked"));

    // Also of an object of the tenant, and of what is linked to it.
    let lines_table = json!({ "object": "m_sales.deal", "key": "lines",
                              "labels": { "fr": "Lignes" } });
    let path = format!("{MODULES}/sales/linked_tables");
    recette.ok("POST", &path, lines_table).await;
    let deal = format!("{PERSONAL}/m_sales.deal/name");
    let line = format!("{PERSONAL}/m_sales.deal__lines/record_id");
    for path in [INDUSTRY, &deal, &line] {
        recette.ok("PUT", path, say(true)).await;
    }
    let batch = recette.ok("GET", BATCH, Value::Null).await;
    let told = lines(&batch).join("\n");
    assert!(told.contains("industry"), "{told}");
    close(&recette).await;
    let copy = norelia.copy(norelia.input("Essais")).await;
    let other = norelia.within(&copy);
    assert_eq!(
        marked(&all(&other).await, "accounts.accounts"),
        Vec::<String>::new()
    );
    hold(&pool, "Recette").await;
    let refused = recette.send("PUT", INDUSTRY, say(false)).await;
    assert_eq!(reason(&refused), (409, "settings_locked"));

    // What is not there any more takes its marks with it.
    release(&pool, "Recette").await;
    open(&recette).await;
    let linked = format!("{path}/m_sales.deal/lines");
    assert_eq!(recette.status("DELETE", &linked, Value::Null).await, 204);
    let shown = all(&recette).await;
    assert_eq!(shown["supplied"]["m_sales.deal__lines"], Value::Null);
    assert_eq!(marked(&shown, "m_sales.deal"), ["name"]);
    let module = format!("{MODULES}/sales");
    assert_eq!(recette.status("DELETE", &module, Value::Null).await, 204);
    let shown = all(&recette).await;
    assert_eq!(marked(&shown, "accounts.accounts"), ["industry"]);
    close(&recette).await;
}

#[sqlx::test(migrations = false)]
async fn whoever_cannot_change_the_fields_only_sees_it(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let (hugo, _) = hugo(&recette, json!(["accounts.read"])).await;
    let shown = all(&hugo).await;
    let change = &shown["supplied"]["accounts.accounts"]["industry"]["change"];
    assert_eq!(change["off"]["reason"], "missing_permission");
    assert_eq!(hugo.status("PUT", INDUSTRY, say(true)).await, 403);
}
