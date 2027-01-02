//! Giving up the changes of a copy, with what people typed to try them.

use crm_kernel::Db;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::backups::join_as;
use crate::batches::{BATCH, add_field, locks, open, schema, settings};
use crate::common::{Client, db, inside};
use crate::copies::count;
use crate::modules::{MODULES, module, refusal, why};
use crate::objects::{DEAL, DEALS, add, close, id, object, ready};
use crate::workflow_actions::settle;

pub const BACK: &str = "/environments/batch/back";

/// Each thing that is lost: its name, how, and for how many.
fn lost(shown: &Value) -> Vec<(String, String, i64)> {
    let lost = shown["lost"].as_array().unwrap().iter();
    let mut lost: Vec<_> = lost
        .map(|one| {
            let title = &one["title"];
            let title = title["fr"].as_str().or(title.as_str()).unwrap();
            let loss = one["loss"].as_str().unwrap();
            let count = one["count"].as_i64().unwrap();
            (title.to_owned(), loss.to_owned(), count)
        })
        .collect();
    lost.sort();
    lost
}

fn expected(all: &[(&str, &str, i64)]) -> Vec<(String, String, i64)> {
    all.iter()
        .map(|(name, loss, count)| ((*name).to_owned(), (*loss).to_owned(), *count))
        .collect()
}

async fn account(client: &Client, name: &str, more: Value) -> String {
    let mut account = json!({ "name": name, "status": "customer", "extended": {} });
    for (key, value) in more.as_object().unwrap() {
        account[key] = value.clone();
    }
    let made = client.ok("POST", "/accounts", account).await;
    format!("/accounts/{}", id(&made))
}

async fn get(client: &Client, path: &str) -> Value {
    client.ok("GET", path, Value::Null).await
}

/// A copy whose version has opportunities, with what the changes are made on.
async fn tried(db: &Db) -> (crate::copies::Company, Client) {
    let (norelia, _, recette) = ready(db).await;
    close(&recette).await;
    (norelia, recette)
}

#[sqlx::test(migrations = false)]
async fn what_was_typed_to_try_goes_with_the_changes(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, recette) = tried(&db).await;
    let before = settings(&recette).await;
    let role = json!({ "name": "Ventes", "permissions": ["accounts.write"] });
    open(&recette).await;

    let schema = schema(&recette).await;
    add_field(&recette, &schema, "priority", "Priorité", "text").await;
    let steel = json!({ "labels": { "fr": "Acier" }, "parent_id": null });
    recette.ok("POST", "/accounts/industries", steel).await;
    let industries = get(&recette, "/accounts/industries").await;
    let industries = industries.as_array().unwrap().iter();
    let steel = industries
        .clone()
        .find(|one| one["labels"]["fr"] == "Acier");
    let steel = steel.unwrap().clone();
    let dock = json!({ "labels": { "fr": "Quai" } });
    recette.ok("POST", "/accounts/address-types", dock).await;
    let types = get(&recette, "/accounts/address-types").await;
    let types = types.as_array().unwrap().iter();
    let dock = types.clone().find(|one| one["labels"]["fr"] == "Quai");
    let dock = dock.unwrap()["key"].clone();
    recette
        .ok("POST", MODULES, module("claims", "Réclamations", &[]))
        .await;
    add(&recette, "claims", object("claim", "Litige", "Litiges")).await;
    add(&recette, "sales", object("quote", "Devis", "Devis")).await;
    let role = recette.ok("POST", "/roles", role).await;
    let hugo = join_as(&recette, "hugo", &role["id"]).await;

    let mut urgent = Vec::new();
    for name in ["Forges", "Fonderie"] {
        let more = json!({ "extended": { "priority": "haute", "headcount": 4 } });
        urgent.push(account(&recette, name, more).await);
    }
    let sector = json!({ "industry": steel["key"] });
    let sector = account(&recette, "Aciérie", sector).await;
    assert!(get(&recette, &sector).await["industry"].is_string());
    for kind in [&dock, &json!("billing")] {
        let address = json!({ "kind": kind, "line1": "1 rue du Port", "city": "Lyon",
                              "country": "FR" });
        let path = format!("{sector}/addresses");
        recette.ok("POST", &path, address).await;
    }
    for path in ["/records/claims/claim", "/records/sales/quote", DEALS] {
        let one = json!({ "name": "Un", "assigned_user_id": null });
        recette.ok("POST", path, one).await;
    }

    // Only an administrator, who is told all of it.
    for (method, path) in [("GET", BACK), ("DELETE", BATCH)] {
        let answer = hugo.send(method, path, Value::Null).await;
        assert_eq!(why(&answer), refusal(403, "-", "missing_permission"));
    }
    let shown = get(&recette, BACK).await;
    assert_eq!(
        lost(&shown),
        expected(&[
            ("Acier", "value", 1),
            ("Devis", "records", 1),
            ("Priorité", "value", 2),
            ("Quai", "part", 1),
            ("Réclamations", "records", 1),
            ("hugo", "profile", 1),
        ]),
        "{shown}"
    );
    let changes = get(&recette, BATCH).await;
    let changes = changes["changes"].as_array().unwrap().len();
    assert_eq!(shown["changes"], changes);
    assert_eq!(shown["back"], json!([]));
    assert_eq!(shown["action"]["off"], Value::Null);

    recette.ok("DELETE", BATCH, Value::Null).await;
    let after = settings(&recette).await;
    assert_eq!(after, before);
    assert_eq!(locks(&recette).await, (json!(false), json!(false)));
    assert_eq!(get(&recette, BATCH).await, Value::Null);
    // The records stay, without what only the changes let them have.
    for path in &urgent {
        let found = get(&recette, path).await;
        assert_eq!(found["extended"], json!({ "headcount": 4 }));
        let change = json!({ "version": found["version"], "account": {
            "name": "Renommé", "status": "customer", "extended": { "headcount": 5 } } });
        recette.ok("PUT", path, change).await;
    }
    let found = get(&recette, &sector).await;
    assert_eq!(found["industry"], Value::Null);
    let left = found["addresses"].as_array().unwrap();
    assert_eq!(left.len(), 1, "{left:?}");
    assert_eq!(left[0]["kind"], "billing");
    assert_eq!(get(&recette, DEALS).await["total"], 1);
    for path in ["/records/claims/claim", "/records/sales/quote"] {
        assert_eq!(recette.status("GET", path, Value::Null).await, 404);
    }
    // Who joined is still there, with the rights that everyone has.
    hugo.ok("GET", "/accounts", Value::Null).await;
    // Nothing of it was ever in the production.
    let production = inside(&pool, "Norélia").await;
    assert_eq!(count(&production, "accounts.accounts").await, 0);

    // The same again, from the same place.
    open(&recette).await;
    add_field(&recette, &schema, "priority", "Priorité", "text").await;
    let shown = get(&recette, BACK).await;
    assert_eq!((&shown["lost"], &shown["changes"]), (&json!([]), &json!(1)));
    recette.ok("DELETE", BATCH, Value::Null).await;
    assert_eq!(settings(&norelia.client).await.len(), before.len());
}

#[sqlx::test(migrations = false)]
async fn what_was_taken_away_comes_back(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = tried(&db).await;
    let forges = json!({ "extended": { "headcount": 12 } });
    let forges = account(&recette, "Forges", forges).await;
    let one = json!({ "name": "Un", "assigned_user_id": null });
    recette.ok("POST", DEALS, one).await;
    let before = settings(&recette).await;

    open(&recette).await;
    let path = crate::batches::schema_of(&recette).await;
    let detail = get(&recette, &path).await;
    let headcount = format!("{path}/fields/{}", id(&detail["fields"][0]));
    let archive = format!("{headcount}/archive");
    recette.ok("POST", &archive, Value::Null).await;
    assert_eq!(get(&recette, &forges).await["extended"], json!({}));
    let shown = get(&recette, BACK).await;
    assert_eq!(shown["lost"], json!([]));
    let back = &shown["back"][0];
    assert_eq!(
        (&back["title"]["fr"], &back["count"]),
        (&json!("Effectif"), &json!(1)),
        "{shown}"
    );
    recette.ok("DELETE", BATCH, Value::Null).await;
    assert_eq!(settings(&recette).await, before);
    let found = get(&recette, &forges).await;
    assert_eq!(found["extended"], json!({ "headcount": 12 }));
    assert_eq!(get(&recette, DEALS).await["total"], 1);
}

#[sqlx::test(migrations = false)]
async fn a_rule_that_came_back_would_refuse_what_was_typed(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let rule = json!({ "key": "name", "labels": { "fr": "Même nom" }, "fields": ["name"],
                       "loose": true });
    let rules = "/schemas/tables/accounts/duplicate_rules";
    let rule = recette.ok("POST", rules, rule).await;
    close(&recette).await;
    account(&recette, "Forges", json!({})).await;
    open(&recette).await;
    let path = format!("/schemas/duplicate_rules/{}", id(&rule));
    recette.ok("DELETE", &path, Value::Null).await;
    let schema = schema(&recette).await;
    add_field(&recette, &schema, "priority", "Priorité", "text").await;
    let typed = json!({ "extended": { "priority": "haute" } });
    let again = account(&recette, "Forges", typed.clone()).await;

    let shown = get(&recette, BACK).await;
    let off = &shown["action"]["off"];
    assert_eq!(
        (&off["reason"], &off["name"]["fr"]),
        (&json!("duplicates_of"), &json!("Même nom")),
        "{shown}"
    );
    // Nothing changed: neither the settings nor the records.
    let answer = recette.send("DELETE", BATCH, Value::Null).await;
    assert_eq!(why(&answer), refusal(409, "-", "duplicates_of"));
    assert_eq!(locks(&recette).await, (json!(false), json!(true)));
    let found = get(&recette, &again).await;
    assert_eq!(found["extended"], typed["extended"]);

    let change = json!({ "version": 1, "account": {
        "name": "Autres forges", "status": "customer", "extended": {} } });
    recette.ok("PUT", &again, change).await;
    recette.ok("DELETE", BATCH, Value::Null).await;
    assert_eq!(get(&recette, &again).await["name"], "Autres forges");
}

#[sqlx::test(migrations = false)]
async fn a_record_stops_following_what_is_given_up(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let labels = |name: &str| json!({ "fr": name });
    let button = |to: &str| json!([{ "button": { "labels": labels("Suite") }, "to": to }]);
    let steps = |middle: &str| {
        json!({ "starts": [{ "event": format!("{DEAL}.created") }], "steps": [
            { "key": "first", "labels": labels("Début"), "transitions": button(middle) },
            { "key": middle, "labels": labels("Milieu"), "transitions": [] },
        ] })
    };
    let input = json!({ "key": "sale", "labels": labels("Vente"), "object": DEAL,
                        "definition": steps("middle") });
    recette.ok("POST", "/workflows/sales", input).await;
    close(&recette).await;
    let made = async |name: &str| {
        let one = json!({ "name": name, "assigned_user_id": null });
        let made = recette.ok("POST", DEALS, one).await;
        settle(&db).await;
        id(&made).to_owned()
    };
    let followed = async |record: &str| {
        let path = format!("/workflows/records/{DEAL}/{record}");
        get(&recette, &path).await["workflows"].clone()
    };
    let old = made("Avant").await;

    open(&recette).await;
    let change = json!({ "version": 1, "labels": labels("Vente"), "definition": steps("other") });
    recette.ok("PUT", "/workflows/sales/sale", change).await;
    let new = made("Après").await;
    assert_eq!(followed(&new).await[0]["version"], 2);
    let shown = get(&recette, BACK).await;
    assert_eq!(
        lost(&shown),
        expected(&[("Vente", "followed", 1)]),
        "{shown}"
    );
    recette.ok("DELETE", BATCH, Value::Null).await;

    assert_eq!(followed(&new).await, json!([]));
    assert_eq!(followed(&old).await[0]["version"], 1);
    let path = format!("{DEALS}/{new}");
    assert_eq!(get(&recette, &path).await["name"], "Après");
    // The next one starts again, on the version that came back.
    let next = made("Ensuite").await;
    assert_eq!(followed(&next).await[0]["version"], 1);
}
