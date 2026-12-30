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

/// Like any other setting, once the production is locked.
#[sqlx::test(migrations = false)]
async fn a_layout_goes_from_a_copy_to_the_production(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = norelia(&db).await;
    let claire = &norelia.client;
    let copy = norelia.copy(norelia.input("Recette")).await;
    let recette = norelia.within(&copy);
    let base = copy["version"]["number"].as_i64().unwrap();
    let places = json!({ "accounts.accounts": { "x": 40, "y": 0 } });
    let answer = claire.send("PUT", ACCOUNT, places.clone()).await;
    assert_eq!(reason(&answer), (409, "settings_locked"));

    open(&recette).await;
    recette.ok("PUT", ACCOUNT, places.clone()).await;
    let told = lines(&recette.ok("GET", BATCH, Value::Null).await);
    assert_eq!(told, ["added Disposition d'un diagramme account"]);
    recette.ok("POST", CLOSE, json!({ "name": "Place" })).await;
    let input = json!({ "version": base + 1, "choices": {} });
    claire.ok("POST", &update_of(&copy), input).await;
    let shown = ended(claire).await;
    assert_eq!(shown["update"]["failure"], Value::Null, "{shown}");
    let expected = json!({ "account": places });
    assert_eq!(claire.ok("GET", LAYOUTS, Value::Null).await, expected);
}
