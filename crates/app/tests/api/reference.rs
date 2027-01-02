//! The records that a module brings with it.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::backups::{BACKUPS, go_back, join_as, put};
use crate::batches::{BATCH, hold, lines, open, release};
use crate::common::{Client, db};
use crate::modules::{MODULES, files, refusal, why};
use crate::objects::{DEALS, close, field, id, ready, schema_of};
use crate::updates::update_of;

fn path() -> String {
    format!("{MODULES}/sales/objects/deal/reference")
}

fn data(name: &str, price: i64, tags: &[&str]) -> Value {
    json!({ "name": name, "extended": { "price": price, "tags": tags, "unit": "month",
                                        "site": [{ "city": "Lyon" }] } })
}

/// A price, several tags, a unit from a list and a group.
async fn fields(recette: &Client) -> (String, Value, String) {
    let fields = schema_of(recette, "m_sales.deal").await;
    let mut price = field("price", "Prix", "number");
    price["required"] = json!(true);
    price["minimum"] = json!(0);
    let price = recette.ok("POST", &fields, price).await;
    let mut tags = field("tags", "Mots", "text");
    tags["multiple"] = json!(true);
    recette.ok("POST", &fields, tags).await;
    let mut unit = field("unit", "Unité", "list");
    unit["new_list"] = json!({ "labels": { "fr": "Unités" }, "tree": false });
    let unit = recette.ok("POST", &fields, unit).await;
    let values = format!("/schemas/lists/{}/values", unit["list"].as_str().unwrap());
    for (key, name) in [("month", "Mois"), ("day", "Jour")] {
        let value = json!({ "key": key, "labels": { "fr": name }, "parent_id": null });
        recette.ok("POST", &values, value).await;
    }
    let mut site = field("site", "Sites", "object");
    site["multiple"] = json!(true);
    let site = recette.ok("POST", &fields, site).await;
    let nested = format!(
        "/schemas/{}/fields",
        site["nested_schema_id"].as_str().unwrap()
    );
    recette
        .ok("POST", &nested, field("city", "Ville", "text"))
        .await;
    (fields, price, values)
}

async fn records(client: &Client) -> Vec<Value> {
    let page = client.ok("GET", DEALS, Value::Null).await;
    page["items"].as_array().unwrap().clone()
}

async fn one(client: &Client, name: &str) -> Value {
    let found = records(client).await.into_iter();
    let mut found = found.filter(|record| record["name"] == name);
    found
        .next()
        .unwrap_or_else(|| panic!("no record is called {name}"))
}

/// Has a record say something else, as people do.
async fn change(client: &Client, name: &str, to: &str, price: i64) -> Value {
    let record = one(client, name).await;
    let mut extended = record["extended"].clone();
    extended["price"] = json!(price);
    let body = json!({ "version": record["version"], "record": {
        "name": to, "assigned_user_id": record["assigned_user_id"], "extended": extended } });
    let path = format!("{DEALS}/{}", id(&record));
    client.ok("PUT", &path, body).await
}

async fn told(client: &Client, name: &str) -> Vec<String> {
    let path = format!("{DEALS}/{}/history", id(&one(client, name).await));
    let history = client.ok("GET", &path, Value::Null).await;
    let events = history.as_array().unwrap().iter();
    events
        .map(|event| event["kind"].as_str().unwrap().to_owned())
        .collect()
}

fn names(delivered: &Value) -> Vec<&str> {
    let all = delivered.as_array().unwrap().iter();
    all.map(|one| one["name"].as_str().unwrap()).collect()
}

#[sqlx::test(migrations = false)]
async fn they_are_typed_with_the_module(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, _, recette) = ready(&db).await;
    let (fields, price, values) = fields(&recette).await;
    assert_eq!(recette.ok("GET", &path(), Value::Null).await, json!([]));

    // Checked as a record is.
    for (input, field, reason) in [
        (
            json!({ "name": " ", "extended": { "price": 1 } }),
            "name",
            "required",
        ),
        (
            json!({ "name": "A", "extended": {} }),
            "extended.price",
            "required",
        ),
        (
            json!({ "name": "A", "extended": { "price": -1 } }),
            "extended.price",
            "number_out_of_range",
        ),
        (
            json!({ "name": "A", "extended": { "price": 1, "unit": "year" } }),
            "extended.unit",
            "unknown_value",
        ),
        (
            json!({ "name": "A", "extended": { "price": 1, "other": 1 } }),
            "extended.other",
            "unknown_property",
        ),
    ] {
        let answer = recette.send("POST", &path(), input).await;
        assert_eq!(why(&answer), refusal(422, field, reason));
    }
    // Nobody is ever in charge of one.
    let owned = json!({ "name": "A", "extended": { "price": 1 }, "assigned_user_id": null });
    assert_eq!(recette.status("POST", &path(), owned).await, 422);

    let made = recette
        .ok(
            "POST",
            &path(),
            data(" Essentiel ", 29, &["web", "l'été \\ 100 %"]),
        )
        .await;
    assert_eq!(made["name"], "Essentiel");
    assert!(made.get("object_id").is_none());
    // The record is there at once, with the same id.
    let record = one(&recette, "Essentiel").await;
    assert_eq!(record["id"], made["record_id"]);
    assert_eq!(record["extended"], made["extended"]);
    assert_eq!(record["assigned_user_id"], Value::Null);
    assert_eq!(record["delivered"]["changed"], false);
    assert_eq!(told(&recette, "Essentiel").await, ["m_sales:deal.created"]);
    let shown = recette.ok("GET", BATCH, Value::Null).await;
    assert!(
        lines(&shown).contains(&"added Donnée de référence Essentiel".to_owned()),
        "{shown}"
    );

    // What it relies on does not go away.
    let field = format!("{fields}/{}", id(&price));
    let answer = recette.send("DELETE", &field, Value::Null).await;
    assert_eq!(why(&answer), refusal(409, "-", "property_used"));
    let all = recette.ok("GET", &values, Value::Null).await;
    let month = all
        .as_array()
        .unwrap()
        .iter()
        .find(|value| value["key"] == "month")
        .unwrap();
    // The record that comes from it is not another one.
    let uses = format!("{values}/uses");
    let uses = recette.ok("GET", &uses, Value::Null).await;
    let once = json!([{ "table": "m_sales.deal", "count": 1, "with_parts": 1 }]);
    assert_eq!(uses, json!({ id(month): once }));

    // Changed in both places, until people change the record.
    let this = format!("{}/{}", path(), id(&made));
    recette
        .ok("PUT", &this, data("Essentiel", 31, &["web"]))
        .await;
    let record = one(&recette, "Essentiel").await;
    assert_eq!(record["extended"]["price"], 31);
    assert_eq!(record["extended"]["tags"], json!(["web"]));
    assert_eq!(record["version"], 2);
    close(&recette).await;
    hold(&pool, "Recette").await;
    let answer = recette.send("POST", &path(), data("B", 1, &[])).await;
    assert_eq!(why(&answer), refusal(409, "-", "settings_locked"));

    // In the pages of the CRM, only the record changes.
    let changed = change(&recette, "Essentiel", "Essentiel", 35).await;
    assert_eq!(changed["delivered"]["changed"], true);
    assert_eq!(changed["delivered"]["extended"]["price"], 31);
    let kept = recette.ok("GET", &path(), Value::Null).await;
    assert_eq!(kept[0]["extended"]["price"], 31);
    let typed = json!({ "name": "À la main", "assigned_user_id": null,
                        "extended": { "price": 1 } });
    let typed = recette.ok("POST", DEALS, typed).await;
    assert_eq!(typed["delivered"], Value::Null);
    let nothing = format!("{DEALS}/{}/delivered", id(&typed));
    let body = json!({ "version": 1 });
    assert_eq!(recette.status("POST", &nothing, body).await, 404);
    release(&pool, "Recette").await;
    open(&recette).await;
    recette
        .ok("PUT", &this, data("Essentiel", 40, &["web"]))
        .await;
    let record = one(&recette, "Essentiel").await;
    assert_eq!(record["extended"]["price"], 35);
    assert_eq!(record["delivered"]["extended"]["price"], 40);

    // It no longer comes with the module, and the record stays.
    let second = recette.ok("POST", &path(), data("Équipe", 79, &[])).await;
    let second = format!("{}/{}", path(), id(&second));
    assert_eq!(recette.status("DELETE", &second, Value::Null).await, 204);
    assert_eq!(recette.status("DELETE", &second, Value::Null).await, 404);
    assert_eq!(one(&recette, "Équipe").await["delivered"], Value::Null);

    // Given up, the changes leave the records as they were delivered before.
    recette
        .ok("PUT", &this, data("Essentiel", 35, &["web"]))
        .await;
    assert_eq!(recette.status("DELETE", BATCH, Value::Null).await, 204);
    let kept = recette.ok("GET", &path(), Value::Null).await;
    assert_eq!(kept[0]["extended"]["price"], 31);

    // Not without the right, nor from another company.
    let role = json!({ "name": "Ventes", "permissions": ["m_sales:deal.write"] });
    let role = norelia.client.send("POST", "/roles", role).await;
    assert_ne!(role.0, 201, "the production does not know the module yet");
    open(&recette).await;
    let role = json!({ "name": "Ventes", "permissions": ["m_sales:deal.write"] });
    let role = recette.ok("POST", "/roles", role).await;
    let hugo = join_as(&recette, "hugo", &role["id"]).await;
    for (method, body) in [("GET", Value::Null), ("POST", data("C", 1, &[]))] {
        let answer = hugo.send(method, &path(), body).await;
        assert_eq!(why(&answer), refusal(403, "-", "missing_permission"));
    }
    let answer = norelia.client.send("GET", &path(), Value::Null).await;
    assert_eq!(answer.0, 404);
}

#[sqlx::test(migrations = false)]
async fn they_go_to_production_and_come_back_corrected(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette) = ready(&db).await;
    let claire = &norelia.client;
    fields(&recette).await;
    let mut made = Vec::new();
    for (name, price) in [
        ("Essentiel", 29),
        ("Équipe", 79),
        ("Formation", 450),
        ("Audit", 900),
    ] {
        made.push(
            recette
                .ok("POST", &path(), data(name, price, &["web"]))
                .await,
        );
    }
    close(&recette).await;
    let typed = json!({ "name": "Essai", "assigned_user_id": null, "extended": { "price": 1 } });
    recette.ok("POST", DEALS, typed).await;

    // Told before it is done, and only those of the module.
    let shown = claire.ok("GET", &update_of(&copy), Value::Null).await;
    let delivery = &shown["deliveries"][0];
    assert_eq!(shown["deliveries"].as_array().unwrap().len(), 1);
    assert_eq!(delivery["plurals"]["fr"], "Opportunités");
    assert_eq!(
        names(&delivery["added"]),
        ["Essentiel", "Équipe", "Formation", "Audit"]
    );
    put(claire, &copy, 2).await;
    let there = records(claire).await;
    assert_eq!(there.len(), 4);
    let same = |one: &Value| made.iter().any(|made| made["record_id"] == one["id"]);
    assert!(there.iter().all(same), "{there:?}");
    assert_eq!(told(claire, "Essentiel").await, ["m_sales:deal.created"]);
    let kept = files(&pool, &norelia).await;
    let its = &kept["modules/sales/schemas.reference.json"];
    assert!(its.to_string().contains("Formation"), "{kept}");
    assert!(!kept.to_string().contains("Essai\""));

    // The company makes some of them its own.
    let mine = change(claire, "Formation", "Formation", 520).await;
    let audit = one(claire, "Audit").await;
    let away = format!("{DEALS}/{}/archive", id(&audit));
    claire.ok("POST", &away, Value::Null).await;

    // A new version: one more, two corrected, one renamed, one gone.
    open(&recette).await;
    recette
        .ok("POST", &path(), data("Maintenance", 99, &[]))
        .await;
    let of = |i: usize| format!("{}/{}", path(), id(&made[i]));
    recette
        .ok("PUT", &of(1), data("Équipe +", 85, &["web", "équipe"]))
        .await;
    recette
        .ok("PUT", &of(2), data("Formation", 480, &["web"]))
        .await;
    recette
        .ok("PUT", &of(3), data("Audit", 950, &["web"]))
        .await;
    assert_eq!(recette.status("DELETE", &of(0), Value::Null).await, 204);
    close(&recette).await;
    let shown = claire.ok("GET", &update_of(&copy), Value::Null).await;
    let delivery = &shown["deliveries"][0];
    assert_eq!(names(&delivery["added"]), ["Maintenance"]);
    assert_eq!(names(&delivery["corrected"]), ["Équipe +", "Audit"]);
    assert_eq!(names(&delivery["kept"]), ["Formation"]);
    let corrected = &delivery["corrected"][0];
    assert_eq!(corrected["old_name"], "Équipe");
    let price = &corrected["fields"][0];
    assert_eq!(price["labels"]["fr"], "Prix");
    assert_eq!(
        (&price["before"], &price["after"]),
        (&json!(79), &json!(85))
    );
    assert_eq!(corrected["fields"][1]["short"], false);
    assert_eq!(delivery["kept"][0]["fields"][0]["after"], 520);

    put(claire, &copy, 3).await;
    let price = async |name: &str| one(claire, name).await["extended"]["price"].clone();
    assert_eq!(price("Équipe +").await, 85);
    assert_eq!(price("Formation").await, 520);
    assert_eq!(price("Maintenance").await, 99);
    assert_eq!(
        told(claire, "Équipe +").await,
        ["m_sales:deal.updated", "m_sales:deal.created"]
    );
    // What the module no longer has is a record like the others.
    assert_eq!(one(claire, "Essentiel").await["delivered"], Value::Null);
    // Archived by the company, it is corrected without coming back.
    assert!(
        !records(claire)
            .await
            .iter()
            .any(|one| one["name"] == "Audit")
    );
    let answer = claire
        .ok("GET", &format!("{DEALS}/{}", id(&audit)), Value::Null)
        .await;
    assert_eq!(answer["extended"]["price"], 950);
    assert!(answer["archived_at"].is_string());
    // The same version again brings nothing.
    let answer = claire.send("GET", &update_of(&copy), Value::Null).await;
    assert_eq!(why(&answer).2, "nothing_to_apply");

    // The record can be again what the module says.
    let formation = one(claire, "Formation").await;
    assert_eq!(formation["delivered"]["changed"], true);
    assert_eq!(formation["delivered"]["extended"]["price"], 480);
    let back = format!("{DEALS}/{}/delivered", id(&formation));
    let old = claire.send("POST", &back, json!({ "version": 1 })).await;
    assert_eq!(why(&old), refusal(409, "-", "record_changed"));
    let body = json!({ "version": mine["version"] });
    let again = claire.ok("POST", &back, body).await;
    assert_eq!(again["extended"]["price"], 480);
    assert_eq!(again["delivered"]["changed"], false);
    assert_eq!(told(claire, "Formation").await.len(), 3);

    // Back to the first backup, then forward again.
    let backups = claire.ok("GET", BACKUPS, Value::Null).await;
    let backup = backups.as_array().unwrap()[0].clone();
    go_back(claire, &backup).await;
    assert_eq!(price("Équipe").await, 79);
    assert_eq!(price("Formation").await, 520);
}

#[sqlx::test(migrations = false)]
async fn a_new_environment_has_them_as_they_are(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette) = ready(&db).await;
    let claire = &norelia.client;
    fields(&recette).await;
    let first = recette
        .ok("POST", &path(), data("Essentiel", 29, &["web"]))
        .await;
    recette
        .ok("POST", &path(), data("Équipe", 79, &["web"]))
        .await;
    close(&recette).await;
    put(claire, &copy, 2).await;
    change(claire, "Équipe", "Équipe de Jean", 80).await;
    let typed = json!({ "name": "Dupont", "assigned_user_id": null, "extended": { "price": 7 } });
    claire.ok("POST", DEALS, typed).await;
    // Gone from the module, and still in both.
    open(&recette).await;
    let this = format!("{}/{}", path(), id(&first));
    assert_eq!(recette.status("DELETE", &this, Value::Null).await, 204);
    close(&recette).await;
    put(claire, &copy, 3).await;

    let other = norelia.copy(norelia.input("Essais")).await;
    let essais = norelia.within(&other);
    assert_eq!(records(&essais).await.len(), 3);
    // Those of the module are readable, and without what people wrote there.
    assert_eq!(one(&essais, "Équipe").await["extended"]["price"], 79);
    assert_eq!(
        one(&essais, "Équipe").await["extended"]["tags"],
        json!(["web"])
    );
    one(&essais, "Essentiel").await;
    assert!(
        !records(&essais)
            .await
            .iter()
            .any(|one| one["name"] == "Dupont")
    );
}
