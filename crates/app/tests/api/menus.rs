//! What can be done with each thing of a module, as told to its menus.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::access_profiles::bob;
use crate::batches::{locks, open};
use crate::common::{Client, db};
use crate::modules::{module, refusal, why};
use crate::objects::{DEALS, close, field, ready, schema_of};

async fn actions(client: &Client, module: &str) -> Value {
    let path = format!("/schemas/modules/{module}/actions");
    client.ok("GET", &path, Value::Null).await
}

/// Each action, with the reason when it is not possible.
fn told(actions: &Value) -> Vec<String> {
    let tell = |action: &Value| {
        let key = action["key"].as_str().unwrap().to_owned();
        match action["off"]["reason"].as_str() {
            Some(reason) => format!("{key}: {reason}"),
            None => key,
        }
    };
    actions.as_array().unwrap().iter().map(tell).collect()
}

const LOCKED: [&str; 8] = [
    "see_records",
    "update: settings_locked",
    "add_field: settings_locked",
    "add_linked_table: settings_locked",
    "add_specialization: settings_locked",
    "add_duplicate_rule: settings_locked",
    "add_reference: settings_locked",
    "delete: settings_locked",
];

#[sqlx::test(migrations = false)]
async fn a_menu_tells_what_can_be_done_and_why_not(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let fields = schema_of(&recette, "m_sales.deal").await;
    let note = recette
        .ok("POST", &fields, field("note", "Note", "text"))
        .await;
    let note = note["id"].as_str().unwrap();

    let sales = actions(&recette, "sales").await;
    let background = ["update_module", "add_table", "add_linked_table", "add_list"];
    assert_eq!(told(&sales["module"]), background);
    assert_eq!(sales["module"][1]["names"]["en"], "Add a table");
    let whole = [
        "see_records",
        "update",
        "add_field",
        "add_linked_table",
        "add_specialization",
        "add_duplicate_rule",
        "add_reference",
        "delete",
    ];
    assert_eq!(told(&sales["tables"]["m_sales.deal"]), whole);
    assert_eq!(told(&sales["fields"][note]), ["update", "delete"]);
    assert_eq!(told(&sales["supplied_field"]), ["delete: supplied_by_crm"]);
    // What is next to it in the diagram is changed in its own module.
    let elsewhere = ["see_records", "delete: of_another_module"];
    assert_eq!(told(&sales["tables"]["accounts.accounts"]), elsewhere);

    let base = actions(&recette, "base").await;
    assert_eq!(told(&base["module"]), background[2..]);
    let supplied = [
        "see_records",
        "add_field",
        "add_linked_table",
        "add_specialization",
        "add_duplicate_rule",
        "delete: supplied_by_crm",
    ];
    assert_eq!(told(&base["tables"]["accounts.accounts"]), supplied);
    assert_eq!(told(&base["tables"]["m_sales.deal"]), elsewhere);
    assert_eq!(told(&base["fields"][note]), ["delete: of_another_module"]);
    let list = ["add_values", "delete: supplied_by_crm"];
    assert_eq!(told(&base["tables"]["accounts.industries"]), list);

    // A value, and the field is archived instead.
    close(&recette).await;
    let deal = json!({ "name": "D", "extended": { "note": "x" } });
    recette.ok("POST", DEALS, deal).await;
    open(&recette).await;
    let sales = actions(&recette, "sales").await;
    let used = ["update", "archive", "delete: field_has_values"];
    assert_eq!(told(&sales["fields"][note]), used);

    let answer = recette
        .send("GET", "/schemas/modules/nowhere/actions", Value::Null)
        .await;
    assert_eq!(answer.0, 404);
}

/// What the menu refuses is refused by the server, for the same reason.
#[sqlx::test(migrations = false)]
async fn a_menu_says_the_same_as_the_server(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, _, recette) = ready(&db).await;
    let fields = schema_of(&recette, "m_sales.deal").await;
    let object = "/schemas/modules/sales/objects/deal";

    // Without the right.
    let (bob, _) = bob(&recette, &["accounts.read"]).await;
    let told_bob = actions(&bob, "sales").await;
    let missing = [
        "update: missing_permission",
        "add_field: missing_permission",
        "add_linked_table: missing_permission",
        "add_specialization: missing_permission",
        "add_duplicate_rule: missing_permission",
        "add_reference: missing_permission",
        "delete: missing_permission",
    ];
    assert_eq!(told(&told_bob["tables"]["m_sales.deal"]), missing);
    let answer = bob.send("DELETE", object, Value::Null).await;
    assert_eq!(why(&answer), refusal(403, "-", "missing_permission"));

    // Once the settings are locked.
    close(&recette).await;
    assert_eq!(locks(&recette).await.0, true);
    let sales = actions(&recette, "sales").await;
    assert_eq!(told(&sales["tables"]["m_sales.deal"]), LOCKED);
    for (method, path, body) in [
        ("POST", fields.as_str(), field("size", "Taille", "text")),
        ("DELETE", object, Value::Null),
    ] {
        let answer = recette.send(method, path, body).await;
        assert_eq!(why(&answer), refusal(409, "-", "settings_locked"));
    }

    // In production, a module is changed in a copy.
    let claire = &norelia.client;
    let base = actions(claire, "base").await;
    let off = told(&base["module"]);
    assert_eq!(off[0], "add_linked_table: settings_locked");
    let made = module("other", "Autre", &[]);
    let answer = claire.send("POST", "/schemas/modules", made).await;
    assert_eq!(why(&answer), refusal(409, "-", "settings_locked"));
}
