//! Changing the settings of a copy, then trying them.

use std::time::Duration;

use axum::http::StatusCode;
use crm_kernel::auth;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::common::{Client, db, inside};
use crate::copies::{Company, ENVIRONMENTS, company, count, named, reason};
use crate::git::Trouble;

pub const BATCH: &str = "/environments/batch";
pub const CLOSE: &str = "/environments/batch/close";

/// Norelia with a property on its accounts, an industry, and room for copies.
pub async fn norelia(db: &crm_kernel::Db) -> Company {
    let norelia = company(db).await;
    let claire = &norelia.client;
    let schema = schema(claire).await;
    add_field(claire, &schema, "headcount", "Effectif", "number").await;
    let industry = json!({ "labels": { "fr": "Bâtiment" }, "parent_id": null });
    claire.ok("POST", "/accounts/industries", industry).await;
    norelia.link().await;
    norelia.give(json!([norelia.main]), 4).await;
    norelia
}

pub async fn schema(client: &Client) -> Value {
    let schema = client
        .ok("PUT", "/schemas/tables/accounts", Value::Null)
        .await;
    schema["id"].clone()
}

pub async fn add_field(
    client: &Client,
    schema: &Value,
    key: &str,
    label: &str,
    kind: &str,
) -> Value {
    let path = format!("/schemas/{}/fields", schema.as_str().unwrap());
    let field = json!({ "key": key, "labels": { "fr": label }, "type": kind, "multiple": false });
    client.ok("POST", &path, field).await["id"].clone()
}

pub async fn open(client: &Client) {
    let answer = client.send("POST", BATCH, Value::Null).await;
    assert_eq!(answer.0, StatusCode::NO_CONTENT, "{}", answer.1);
}

/// The settings of this copy do not change any more, as those of a production that has copies.
pub async fn hold(pool: &PgPool, name: &str) {
    sqlx::query("UPDATE kernel.settings_lock SET locked = true, kept = true, batch = NULL")
        .execute(&inside(pool, name).await)
        .await
        .unwrap();
}

/// They change again.
pub async fn release(pool: &PgPool, name: &str) {
    sqlx::query("UPDATE kernel.settings_lock SET kept = false")
        .execute(&inside(pool, name).await)
        .await
        .unwrap();
}

pub async fn locks(client: &Client) -> (Value, Value) {
    let path = format!("/auth/access/{}", client.tenant.as_ref().unwrap());
    let access = client.ok("GET", &path, Value::Null).await;
    (
        access["settings_locked"].clone(),
        access["changing_settings"].clone(),
    )
}

/// Each change in one line: what, on what, and its name.
pub fn lines(shown: &Value) -> Vec<String> {
    let changes = shown["changes"].as_array().unwrap();
    let text = |change: &Value| {
        let title = |title: &Value| match title {
            Value::String(text) => text.clone(),
            title => title["fr"].as_str().unwrap_or("-").to_owned(),
        };
        let mut line = format!(
            "{} {} {}",
            change["action"].as_str().unwrap(),
            change["names"]["fr"].as_str().unwrap(),
            title(&change["title"]),
        );
        if !change["old_title"].is_null() {
            line += &format!(" ({})", title(&change["old_title"]));
        }
        line
    };
    changes.iter().map(text).collect()
}

/// All the settings, as the screens read them.
pub async fn settings(client: &Client) -> Vec<Value> {
    let mut all = Vec::new();
    for path in [
        "/roles",
        "/profiles",
        "/schemas",
        "/accounts/industries",
        "/accounts/address-types",
        "/contacts/email-types",
    ] {
        all.push(client.ok("GET", path, Value::Null).await);
    }
    let schema = schema_of(client).await;
    all.push(client.ok("GET", &schema, Value::Null).await);
    all
}

pub async fn schema_of(client: &Client) -> String {
    let all = client.ok("GET", "/schemas", Value::Null).await;
    let all = all.as_array().unwrap();
    let ours = all.iter().find(|one| one["target"] == "accounts").unwrap();
    format!("/schemas/{}", ours["id"].as_str().unwrap())
}

#[sqlx::test(migrations = false)]
async fn settings_change_while_records_are_used(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = norelia(&db).await;
    let claire = &norelia.client;
    let durand = claire.create("Aciéries Durand", None).await;
    let contact = json!({ "contact": { "last_name": "Riou" },
                          "account": { "account_id": durand, "job_title": "Directrice" } });
    claire.ok("POST", "/contacts", contact).await;
    let copy = norelia.copy(norelia.input("Recette")).await;
    let base = copy["version"]["number"].as_i64().unwrap();
    let recette = norelia.within(&copy);
    assert_eq!(locks(&recette).await, (json!(false), json!(false)));
    assert_eq!(recette.ok("GET", BATCH, Value::Null).await, Value::Null);
    let contacts = recette.ok("GET", "/contacts", Value::Null).await;
    let contact = contacts["items"][0]["id"].as_str().unwrap().to_owned();

    open(&recette).await;
    // Asking twice changes nothing.
    open(&recette).await;
    assert_eq!(locks(&recette).await, (json!(false), json!(true)));
    let shown = claire.ok("GET", ENVIRONMENTS, Value::Null).await;
    assert_eq!(named(&shown, "Recette")["batch"]["author"], "Claire");
    let shown = recette.ok("GET", BATCH, Value::Null).await;
    assert_eq!(shown["changes"], json!([]));
    assert_eq!(shown["since"]["number"], base);

    // The records are used as ever, by programs too.
    let id = copy["id"].as_str().unwrap().parse().unwrap();
    let token = auth::create_token(&db, id, "test").await.unwrap();
    let program = Client {
        app: claire.app.clone(),
        token: token.secret,
        tenant: None,
    };
    for (client, name) in [(&recette, "Fonderie"), (&program, "Tréfilerie")] {
        let made = json!({ "name": name, "status": "customer", "extended": {} });
        let made = client.ok("POST", "/accounts", made).await;
        let path = format!("/accounts/{}", made["id"].as_str().unwrap());
        let change = json!({ "version": 1, "account": {
            "name": name, "status": "prospect", "extended": { "headcount": 3 } } });
        client.ok("PUT", &path, change).await;
        client
            .ok("POST", &format!("{path}/archive"), Value::Null)
            .await;
        let history = client
            .ok("GET", &format!("{path}/history"), Value::Null)
            .await;
        assert_eq!(history.as_array().unwrap().len(), 3, "{history}");
    }
    let left = format!("/contacts/{contact}/accounts/{durand}");
    recette.ok("DELETE", &left, Value::Null).await;
    // Nothing is copied from what is not a version.
    let mut input = norelia.input("Essais");
    input["source_id"] = copy["id"].clone();
    let answer = claire.send("POST", ENVIRONMENTS, input).await;
    assert_eq!(reason(&answer), (409, "batch_open"));

    // Every sort of change. A new property is used at once.
    let schema = schema(&recette).await;
    let budget = add_field(&recette, &schema, "budget", "Budget annuel", "number").await;
    let typed = json!({ "name": "Laminoir", "status": "customer",
                        "extended": { "budget": 40 } });
    let typed = recette.ok("POST", "/accounts", typed).await;
    assert_eq!(typed["extended"]["budget"], 40);
    let path = schema_of(&recette).await;
    let detail = recette.ok("GET", &path, Value::Null).await;
    let headcount = &detail["fields"][0];
    let field = format!("{path}/fields/{}", headcount["id"].as_str().unwrap());
    let change = json!({ "labels": { "fr": "Salariés" }, "multiple": false, "required": false, "position": 0 });
    recette.ok("PUT", &field, change).await;
    let order = json!({ "fields": [budget, headcount["id"]] });
    recette.ok("PUT", &format!("{path}/order"), order).await;
    let group = json!({ "name": "Livraison" });
    let group = recette.ok("POST", "/schemas", group).await["id"].clone();
    add_field(&recette, &group, "dock", "Quai", "text").await;
    let role = json!({ "name": "Ventes", "permissions": ["accounts.read"] });
    recette.ok("POST", "/roles", role).await;
    let industries = recette.ok("GET", "/accounts/industries", Value::Null).await;
    let building = format!(
        "/accounts/industries/{}",
        industries[0]["id"].as_str().unwrap()
    );
    recette
        .ok("POST", &format!("{building}/archive"), Value::Null)
        .await;
    let shown = recette.ok("GET", BATCH, Value::Null).await;
    let expected = [
        "added Rôle Ventes",
        "changed Propriété Salariés (Effectif)",
        "added Propriété Budget annuel",
        "added Propriété Quai",
        "changed Secteur d'activité Bâtiment",
    ];
    let mut found = lines(&shown);
    found.sort();
    let mut expected = expected.map(str::to_owned);
    expected.sort();
    assert_eq!(found, expected, "{shown}");
    let changes = shown["changes"].as_array().unwrap();
    let added = changes.iter().find(|c| c["title"]["fr"] == "Budget annuel");
    let added = added.unwrap();
    assert_eq!(added["object"], "schema");
    assert_eq!(added["owner"]["target"], "accounts");
    // What leads to it.
    assert_eq!(added["place"]["key"], "budget");
    assert_eq!(added["place"]["id"], budget);
    let fields = added["fields"].as_array().unwrap();
    let kind = fields.iter().find(|field| field["key"] == "type").unwrap();
    assert_eq!(kind["after"], "number");

    let answer = recette.send("POST", CLOSE, json!({ "name": " " })).await;
    assert_eq!(reason(&answer), (422, "required"));
    let made = recette
        .ok("POST", CLOSE, json!({ "name": "Budget et rôles" }))
        .await;
    assert_eq!(made["number"], base + 1);
    assert_eq!(locks(&recette).await, (json!(false), json!(false)));
    let shown = claire.ok("GET", ENVIRONMENTS, Value::Null).await;
    let copy = named(&shown, "Recette");
    assert_eq!(copy["batch"], Value::Null);
    let version = &copy["version"];
    assert_eq!(version["number"], base + 1);
    assert_eq!(version["name"], "Budget et rôles");
    assert_eq!(version["author"], "Claire");
    assert_eq!(version["changes"], 5);
    assert_eq!(named(&shown, "Norélia")["version"]["number"], base);

    // What was typed meanwhile stays in the copy; the production has none of it.
    let kept = format!("/accounts/{}", typed["id"].as_str().unwrap());
    let kept = recette.ok("GET", &kept, Value::Null).await;
    assert_eq!(kept["extended"]["budget"], 40);
    recette.create("Forges", None).await;
    let production = inside(&pool, "Norélia").await;
    assert_eq!(count(&production, "schemas.fields").await, 1);
    assert_eq!(count(&production, "accounts.accounts").await, 1);
    let answer = recette.send("POST", CLOSE, json!({ "name": "x" })).await;
    assert_eq!(reason(&answer), (409, "no_open_batch"));

    // In git, and good for a copy.
    let tag = format!("v{}", base + 1);
    for left in (0..100).rev() {
        if norelia.git.git("norelia", &["tag"]).await.contains(&tag) {
            break;
        }
        assert!(left > 0, "the version never leaves");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let mut input = norelia.input("Essais");
    input["source_id"] = copy["id"].clone();
    let second = norelia.copy(input).await;
    assert_eq!(second["version"]["number"], base + 1);
    assert_eq!(
        settings(&norelia.within(&second)).await,
        settings(&recette).await
    );
}

#[sqlx::test(migrations = false)]
async fn what_is_given_up_leaves_nothing(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = norelia(&db).await;
    let durand = norelia.client.create("Aciéries Durand", None).await;
    let recette = norelia.within(&norelia.copy(norelia.input("Recette")).await);
    let before = settings(&recette).await;
    let account = format!("/accounts/{durand}");
    let shown = recette.ok("GET", &account, Value::Null).await;

    open(&recette).await;
    let path = schema_of(&recette).await;
    let schema = schema(&recette).await;
    add_field(&recette, &schema, "budget", "Budget annuel", "number").await;
    let detail = recette.ok("GET", &path, Value::Null).await;
    // Deleted with its column, that comes back.
    let headcount = detail["fields"][0]["id"].as_str().unwrap();
    recette
        .ok("DELETE", &format!("{path}/fields/{headcount}"), Value::Null)
        .await;
    let role = json!({ "name": "Ventes", "permissions": [] });
    recette.ok("POST", "/roles", role).await;
    let industries = recette.ok("GET", "/accounts/industries", Value::Null).await;
    let building = industries[0]["id"].as_str().unwrap();
    let change = json!({ "labels": { "fr": "BTP" }, "parent_id": null });
    let path = format!("/accounts/industries/{building}");
    recette.ok("PUT", &path, change).await;
    assert_ne!(settings(&recette).await, before);

    let answer = recette.send("DELETE", BATCH, Value::Null).await;
    assert_eq!(answer.0, StatusCode::NO_CONTENT, "{}", answer.1);
    assert_eq!(settings(&recette).await, before);
    assert_eq!(locks(&recette).await, (json!(false), json!(false)));
    let change = json!({ "version": 1, "account": {
        "name": "Aciéries Durand", "status": "customer", "extended": { "headcount": 12 } } });
    assert_eq!(recette.ok("GET", &account, Value::Null).await, shown);
    recette.ok("PUT", &account, change).await;
    let answer = recette.send("DELETE", BATCH, Value::Null).await;
    assert_eq!(reason(&answer), (409, "no_open_batch"));
    let shown = norelia.client.ok("GET", ENVIRONMENTS, Value::Null).await;
    let versions = shown["versions"].as_array().unwrap().len();

    // Nothing changed: no version either.
    open(&recette).await;
    let made = recette.ok("POST", CLOSE, json!({ "name": "Rien" })).await;
    assert_eq!(made["number"], Value::Null);
    let shown = norelia.client.ok("GET", ENVIRONMENTS, Value::Null).await;
    assert_eq!(shown["versions"].as_array().unwrap().len(), versions);
    recette.create("Forges", None).await;
}

#[sqlx::test(migrations = false)]
async fn versions_stay_in_a_single_line(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = norelia(&db).await;
    let claire = &norelia.client;
    // Only in a copy.
    let answer = claire.send("POST", BATCH, Value::Null).await;
    assert_eq!(answer.0, StatusCode::NOT_FOUND);
    let first = norelia.copy(norelia.input("Recette")).await;
    let second = norelia.copy(norelia.input("Essais")).await;
    let base = first["version"]["number"].as_i64().unwrap();
    let (first, second) = (norelia.within(&first), norelia.within(&second));
    open(&first).await;
    let answer = second.send("POST", BATCH, Value::Null).await;
    assert_eq!(reason(&answer), (409, "other_batch_open"));
    assert_eq!(answer.1["error"]["reason"]["environment"], Value::Null);
    assert_eq!(answer.1["error"]["environment"], "Recette");

    // The git service does not answer: everything goes on, and it leaves later.
    *norelia.git.trouble.lock().unwrap() = Trouble::Down;
    let role = json!({ "name": "Ventes", "permissions": [] });
    first.ok("POST", "/roles", role).await;
    first.ok("POST", CLOSE, json!({ "name": "Ventes" })).await;
    first.create("Forges", None).await;
    let sent = async || {
        let shown = claire.ok("GET", ENVIRONMENTS, Value::Null).await;
        let waits = !shown["repository"]["problem"].is_null();
        (named(&shown, "Recette")["version"]["sent"].clone(), waits)
    };
    for left in (0..100).rev() {
        if sent().await.1 {
            break;
        }
        assert!(left > 0, "nothing was tried");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(sent().await.0, false);
    *norelia.git.trouble.lock().unwrap() = Trouble::No;
    claire
        .ok("POST", "/environments/repository/check", Value::Null)
        .await;
    assert_eq!(sent().await, (json!(true), false));

    let answer = second.send("POST", BATCH, Value::Null).await;
    assert_eq!(reason(&answer), (409, "copy_behind"));
    assert_eq!(answer.1["error"]["version"], base + 1);

    // Whatever stopped half-way, asking again finishes.
    open(&first).await;
    let copied = inside(&pool, "Recette").await;
    sqlx::query("UPDATE kernel.settings_lock SET locked = true, batch = NULL")
        .execute(&copied)
        .await
        .unwrap();
    open(&first).await;
    assert_eq!(locks(&first).await, (json!(false), json!(true)));

    // Whoever is not an administrator changes what their role lets them.
    let answer = first.send("DELETE", BATCH, Value::Null).await;
    assert_eq!(answer.0, StatusCode::NO_CONTENT);
}
