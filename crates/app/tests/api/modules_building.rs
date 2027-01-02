//! Programs make modules, and change them, as the grids of « Modules » do.

use serde_json::{Map, Value, json};
use sqlx::PgPool;

use crate::batches::{CLOSE, norelia};
use crate::common::{Client, db};
use crate::modules::{MODULES, refusal, why};
use crate::modules_view::{found, opened};
use crate::objects::{field, schema_of};
use crate::removal::archived;
use crate::views::{program, read};

const VIEW: &str = "/v1/views/modules";
const RIGHTS: [&str; 2] = ["schemas.write", "schemas.create_modules"];

/// The address of an action. `on`: what it changes.
pub fn at(on: Option<&Value>, action: &str) -> String {
    match on {
        None => format!("{VIEW}/actions/{action}"),
        Some(on) => format!("{VIEW}/records/{}/actions/{action}", on.as_str().unwrap()),
    }
}

pub async fn asked(client: &Client, on: Option<&Value>, action: &str) -> Value {
    client.ok("GET", &at(on, action), Value::Null).await
}

pub fn names(all: &Value, key: &str) -> Vec<String> {
    let all = all.as_array().unwrap().iter();
    all.map(|one| one[key].as_str().unwrap().to_owned())
        .collect()
}

pub fn parameter<'a>(action: &'a Value, name: &str) -> &'a Value {
    let all = action["parameters"].as_array().unwrap();
    let found = all.iter().find(|one| one["name"] == name);
    found.unwrap_or_else(|| panic!("{name} in {action}"))
}

pub async fn start(client: &Client) {
    let path = at(None, "change_settings");
    client.ok("POST", &path, json!({ "values": {} })).await;
}

async fn add(client: &Client, french: &str, english: &str) -> Value {
    let values = json!({ "labels.fr": french, "labels.en": english });
    let path = at(None, "add_module");
    client.ok("POST", &path, json!({ "values": values })).await
}

/// Changes a module as it is described now.
async fn change(client: &Client, on: &Value, values: Value) -> (axum::http::StatusCode, Value) {
    let action = asked(client, Some(on), "update_module").await;
    let body = json!({ "values": values, "request": action["request"] });
    client
        .send("POST", &at(Some(on), "update_module"), body)
        .await
}

/// The only thing that is wrong, with its field.
fn wrong(answer: &(axum::http::StatusCode, Value)) -> &Map<String, Value> {
    assert_eq!(why(answer).2, "wrong_values", "{answer:?}");
    let errors = answer.1["error"]["errors"].as_array().unwrap();
    assert_eq!(errors.len(), 1, "{errors:?}");
    errors[0].as_object().unwrap()
}

#[sqlx::test(migrations = false)]
async fn a_program_makes_a_module(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = norelia(&db).await;
    let copy = norelia.copy(norelia.input("Recette")).await;
    let recette = norelia.within(&copy);
    let claude = program(&recette, &RIGHTS).await;

    // Nobody started: it is told where to.
    let view = read(&claude, "/modules").await;
    let actions = view["actions"].as_array().unwrap();
    let add_module = actions
        .iter()
        .find(|one| one["name"] == "add_module")
        .unwrap();
    assert_eq!(add_module["label"], "Nouveau module");
    assert_eq!(add_module["unavailable"]["reason"], "settings_locked");
    let text = add_module["unavailable"]["text"].as_str().unwrap();
    assert!(text.contains("« Modifier les réglages »"), "{text}");
    let values = json!({ "values": { "labels.fr": "Ventes", "labels.en": "Sales" } });
    let path = at(None, "add_module");
    let answer = claude.send("POST", &path, values).await;
    assert_eq!(why(&answer), refusal(409, "-", "settings_locked"));
    let message = answer.1["error"]["message"].as_str().unwrap();
    assert!(message.contains("change_settings"), "{message}");

    start(&claude).await;
    // The same as the grid of the screen.
    let form = asked(&claude, None, "add_module").await;
    let grid = recette
        .ok("GET", "/schemas/new-module/form", Value::Null)
        .await;
    assert_eq!(
        names(&form["parameters"], "name"),
        names(&grid["parameters"], "key")
    );
    assert_eq!(parameter(&form, "labels.fr")["required"], true);
    assert_eq!(parameter(&form, "labels.en")["required"], true);
    let key = parameter(&form, "key");
    assert_eq!(
        (&key["read_only"], &key["value"]),
        (&json!(true), &Value::Null)
    );
    let base = parameter(&form, "needs.base");
    assert_eq!(
        (&base["type"], &base["value"]),
        (&json!("boolean"), &json!(false))
    );
    assert_eq!(base["group"], "A besoin de");
    assert!(
        base["detail"]
            .as_array()
            .unwrap()
            .contains(&json!("Comptes")),
        "{base}"
    );
    let modules = recette.ok("GET", MODULES, Value::Null).await;
    assert_eq!(modules, json!([]));

    // What is wrong is told with the key that it would get.
    let values = json!({ "values": { "labels.en": "After-sales", "size": 3 } });
    let answer = claude.send("POST", &path, values).await;
    assert_eq!(why(&answer).2, "wrong_values");
    let errors = answer.1["error"]["errors"].as_array().unwrap();
    let mut told: Vec<_> = errors
        .iter()
        .map(|one| (one["field"].as_str(), one["reason"].as_str()))
        .collect();
    told.sort_unstable();
    let expected = [
        (Some("labels.fr"), Some("required")),
        (Some("size"), Some("unknown_parameter")),
    ];
    assert_eq!(told, expected);
    assert_eq!(
        parameter(&answer.1["error"]["action"], "key")["value"],
        "after_sales"
    );

    let made = add(&claude, "Ventes", "Sales").await;
    assert_eq!(
        (&made["view"], &made["name"]),
        (&json!("modules"), &json!("sales"))
    );
    let modules = recette.ok("GET", MODULES, Value::Null).await;
    assert_eq!(
        (&modules[0]["key"], &modules[0]["needs"]),
        (&json!("sales"), &json!([]))
    );
    let module = opened(&claude, &made).await;
    assert_eq!(module["name"], "Ventes");
    assert_eq!(module["actions"][0]["name"], "update_module");

    // It is among the changes.
    let batch = read(&claude, "/modules").await["batch"].clone();
    assert_eq!(batch["changes"]["lines"][0]["values"]["name"], "Ventes");

    // A name or a key that is taken, even by what is archived.
    let taken = json!({ "values": { "labels.fr": "Ventes", "labels.en": "Selling" } });
    let answer = claude.send("POST", &path, taken).await;
    let error = wrong(&answer);
    assert_eq!(
        (&error["field"], &error["reason"]),
        (&json!("labels.fr"), &json!("module_exists"))
    );
}

#[sqlx::test(migrations = false)]
async fn a_program_changes_only_what_it_gives(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = norelia(&db).await;
    let copy = norelia.copy(norelia.input("Recette")).await;
    let recette = norelia.within(&copy);
    let claude = program(&recette, &RIGHTS).await;
    start(&claude).await;
    let sales = add(&claude, "Ventes", "Sales").await;
    let support = add(&claude, "Support", "Support").await;
    let (sales, support) = (&sales["key"], &support["key"]);
    let known = async |key: &str| {
        let all = recette.ok("GET", MODULES, Value::Null).await;
        let all = all.as_array().unwrap().clone();
        all.into_iter().find(|one| one["key"] == key).unwrap()
    };

    let described = json!({ "descriptions.fr": "Tout ce qui se vend", "needs.base": true });
    assert_eq!(change(&claude, sales, described).await.0, 200);
    let answer = change(&claude, sales, json!({ "labels.fr": "Vente" })).await;
    assert_eq!(answer.1["name"], "sales");
    let now = known("sales").await;
    assert_eq!(now["labels"]["fr"], "Vente");
    assert_eq!(now["descriptions"]["fr"], "Tout ce qui se vend");
    assert_eq!(now["needs"], json!(["base"]));
    let form = asked(&claude, Some(sales), "update_module").await;
    assert_eq!(parameter(&form, "labels.fr")["value"], "Vente");
    assert_eq!(parameter(&form, "needs.base")["value"], true);
    assert_eq!(parameter(&form, "key")["value"], "sales");
    // Null empties what can be.
    let emptied = json!({ "descriptions.fr": null });
    assert_eq!(change(&claude, sales, emptied).await.0, 200);
    assert_eq!(known("sales").await["descriptions"], json!({}));

    // Two modules cannot need each other, and it is told before.
    assert_eq!(
        change(&claude, sales, json!({ "needs.support": true }))
            .await
            .0,
        200
    );
    let form = asked(&claude, Some(support), "update_module").await;
    let circle = parameter(&form, "needs.sales");
    assert_eq!(circle["unavailable"]["reason"], "module_circle");
    assert!(circle["unavailable"]["text"].is_string());
    let answer = change(&claude, support, json!({ "needs.sales": true })).await;
    assert_eq!(wrong(&answer)["reason"], "module_circle");

    // One that is used stays needed.
    assert_eq!(
        change(&claude, sales, json!({ "needs.support": false }))
            .await
            .0,
        200
    );
    let object =
        json!({ "key": "deal", "labels": { "fr": "Affaire" }, "plurals": { "fr": "Affaires" } });
    recette
        .ok("POST", "/schemas/modules/sales/objects", object)
        .await;
    let mut to_account = field("account", "Compte", "link");
    to_account["target"] = json!("accounts");
    let fields = schema_of(&recette, "m_sales.deal").await;
    recette.ok("POST", &fields, to_account).await;
    let answer = change(&claude, sales, json!({ "needs.base": false })).await;
    let error = wrong(&answer);
    assert_eq!(
        (&error["field"], &error["reason"]),
        (&json!("needs.base"), &json!("module_in_use"))
    );
    assert!(error["uses"].to_string().contains("Compte"), "{error:?}");

    // Someone changed it since it was described.
    let before = asked(&claude, Some(sales), "update_module").await;
    let person = json!({ "labels": { "fr": "Commerce" }, "descriptions": {}, "needs": ["base"] });
    recette.ok("PUT", &format!("{MODULES}/sales"), person).await;
    let path = at(Some(sales), "update_module");
    let late = json!({ "values": { "labels.fr": "Ventes" }, "request": before["request"] });
    let answer = claude.send("POST", &path, late).await;
    assert_eq!(why(&answer), refusal(409, "-", "changed_since"));
    assert_eq!(known("sales").await["labels"]["fr"], "Commerce");
    let unseen = json!({ "values": { "labels.fr": "Ventes" } });
    let answer = claude.send("POST", &path, unseen).await;
    assert_eq!(why(&answer), refusal(422, "request", "describe_first"));

    // The same request never does it twice.
    let form = asked(&claude, None, "add_module").await;
    let body = json!({ "values": { "labels.fr": "Achats", "labels.en": "Purchases" },
                       "request": form["request"] });
    let path = at(None, "add_module");
    let made = claude.ok("POST", &path, body.clone()).await;
    assert_eq!(claude.ok("POST", &path, body).await, made);

    // A module of the program is not changed, and nothing is once a person ended it.
    let base = found(&claude, "", "Module de base").await;
    let base = opened(&claude, &base).await;
    assert_eq!(
        names(&base["actions"], "name"),
        [
            "add_linked_table",
            "add_list",
            "add_norm",
            "delete",
            "add_widget"
        ]
    );
    let form = asked(&claude, Some(sales), "update_module").await;
    recette.ok("POST", CLOSE, json!({ "name": "Ventes" })).await;
    let late = json!({ "values": { "labels.fr": "Ventes" }, "request": form["request"] });
    let answer = claude
        .send("POST", &at(Some(sales), "update_module"), late)
        .await;
    assert_eq!(why(&answer), refusal(409, "-", "settings_locked"));
    assert_eq!(known("sales").await["labels"]["fr"], "Commerce");
}

#[sqlx::test(migrations = false)]
async fn in_production_a_program_is_told_to_go_to_a_copy(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = norelia(&db).await;
    let claude = program(&norelia.client, &RIGHTS).await;
    let action = read(&claude, "/modules").await["actions"][0].clone();
    assert_eq!(action["name"], "add_module");
    assert_eq!(action["unavailable"]["reason"], "only_in_copy");
    let text = action["unavailable"]["text"].as_str().unwrap();
    assert!(text.contains("copie de test"), "{text}");
    let values = json!({ "values": { "labels.fr": "Ventes", "labels.en": "Sales" } });
    let answer = claude.send("POST", &at(None, "add_module"), values).await;
    assert_eq!(why(&answer), refusal(409, "-", "only_in_copy"));
}

#[sqlx::test(migrations = false)]
async fn what_is_archived_keeps_its_key(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette, _) = archived(&db).await;
    let claude = program(&recette, &RIGHTS).await;
    start(&claude).await;
    let path = at(None, "add_module");
    let taken = json!({ "values": { "labels.fr": "Vendre", "labels.en": "Sales" } });
    let answer = claude.send("POST", &path, taken).await;
    let error = wrong(&answer);
    assert_eq!(
        (&error["reason"], &error["archived"]),
        (&json!("module_key_taken"), &json!(true))
    );
    assert_eq!(error["name"]["fr"], "Ventes");
}
