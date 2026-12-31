//! Where the tables of the diagrams were moved to.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::batches::{BATCH, CLOSE, lines, norelia, open};
use crate::common::{app, client, db};
use crate::copies::reason;
use crate::updates::{ended, update_of};

const LAYOUTS: &str = "/schemas/layouts";
const ACCOUNT: &str = "/schemas/layouts/account";

#[sqlx::test(migrations = false)]
async fn everyone_finds_the_tables_where_they_were_moved(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let ada = client(&db, &app, "One").await;
    let two = client(&db, &app, "Two").await;
    assert_eq!(ada.ok("GET", LAYOUTS, Value::Null).await, json!({}));

    // Two people move different tables: both are kept.
    let accounts = json!({ "accounts.accounts": { "x": 40, "y": -120 } });
    let types = json!({ "accounts.address_types": { "x": 900, "y": 0 } });
    ada.ok("PUT", ACCOUNT, accounts.clone()).await;
    ada.ok("PUT", ACCOUNT, types).await;
    // Nothing moved: nothing happened.
    ada.ok("PUT", ACCOUNT, accounts).await;
    ada.ok("PUT", ACCOUNT, json!({})).await;
    let expected = json!({ "account": {
        "accounts.accounts": { "x": 40, "y": -120 },
        "accounts.address_types": { "x": 900, "y": 0 },
    } });
    assert_eq!(ada.ok("GET", LAYOUTS, Value::Null).await, expected);
    assert_eq!(two.ok("GET", LAYOUTS, Value::Null).await, json!({}));

    let refused = [
        (json!({ "Accounts": { "x": 0, "y": 0 } }), "key_format"),
        (
            json!({ "accounts.accounts": { "x": 100_001, "y": 0 } }),
            "out_of_range",
        ),
    ];
    for (places, why) in refused {
        let answer = ada.send("PUT", ACCOUNT, places).await;
        assert_eq!(reason(&answer), (422, why));
    }
    let elsewhere = ada.status("PUT", "/schemas/layouts/A%20b", json!({}));
    assert_eq!(elsewhere.await, 404);

    ada.ok("DELETE", ACCOUNT, Value::Null).await;
    ada.ok("DELETE", ACCOUNT, Value::Null).await;
    assert_eq!(ada.ok("GET", LAYOUTS, Value::Null).await, json!({}));
    let events = ada.ok("GET", "/events?object=layout", Value::Null).await;
    let events: Vec<_> = events.as_array().unwrap().iter().collect();
    let names: Vec<_> = events.iter().map(|event| &event["event"]).collect();
    assert_eq!(names, ["layout.reset", "layout.changed", "layout.changed"]);
}

/// They only tell how a diagram is shown: no lock holds them, and no version
/// takes them away.
#[sqlx::test(migrations = false)]
async fn a_layout_changes_even_when_the_settings_are_locked(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = norelia(&db).await;
    let claire = &norelia.client;
    let first = json!({ "accounts.accounts": { "x": 40, "y": 0 } });
    claire.ok("PUT", ACCOUNT, first.clone()).await;
    let copy = norelia.copy(norelia.input("Recette")).await;
    let recette = norelia.within(&copy);
    let base = copy["version"]["number"].as_i64().unwrap();
    // The copy starts with it.
    let expected = json!({ "account": first });
    assert_eq!(recette.ok("GET", LAYOUTS, Value::Null).await, expected);

    // The settings of both are locked now.
    let second = json!({ "accounts.accounts": { "x": 80, "y": 20 } });
    claire.ok("PUT", ACCOUNT, second.clone()).await;
    let tried = json!({ "accounts.accounts": { "x": 200, "y": 0 } });
    recette.ok("PUT", ACCOUNT, tried).await;

    // What is tried in the copy goes to the production, not its layout.
    open(&recette).await;
    assert!(lines(&recette.ok("GET", BATCH, Value::Null).await).is_empty());
    let role = json!({ "name": "Lecture", "permissions": [] });
    recette.ok("POST", "/roles", role).await;
    recette.ok("POST", CLOSE, json!({ "name": "Rôle" })).await;
    let input = json!({ "version": base + 1, "choices": {} });
    claire.ok("POST", &update_of(&copy), input).await;
    let shown = ended(claire).await;
    assert_eq!(shown["update"]["failure"], Value::Null, "{shown}");
    let expected = json!({ "account": second });
    assert_eq!(claire.ok("GET", LAYOUTS, Value::Null).await, expected);
}
