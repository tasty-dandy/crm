//! Buttons of a step that ask for something first: what is answered is written on the record,
//! which goes on at the same time, or nothing happens at all.

use axum::http::StatusCode;
use crm_kernel::Db;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::actions::actions;
use crate::api_keys::{key, profile};
use crate::backups::join_as;
use crate::batches::open;
use crate::common::{Client, db};
use crate::modules::{refusal, why};
use crate::objects::{close, field, id, schema_of};
use crate::workflow_actions::{
    SUPPORT, WORKFLOWS, account, at, button, followed, labels, ready, settle, step,
};

fn asked(field: &str, required: bool, filled: bool) -> Value {
    json!({ "field": field, "required": required, "filled": filled })
}

/// « À qualifier », then « Perdu », or « À rappeler » when the reason is the price.
fn losing() -> Value {
    let mut lose = button("Perdre", "lost");
    lose["button"]["asks"] = json!([
        asked("extended.reason", true, false),
        asked("extended.rival", false, true),
        asked("extended.score", false, false),
    ]);
    lose["button"]["key"] = json!("lose");
    let mut later = lose.clone();
    later["otherwise"] = labels("Dites pourquoi");
    (later["to"], later["guard"]) = (json!("later"), json!("expensive"));
    let first = step("first", "À qualifier", json!([later, lose]));
    // Would be left at once if the answers were heard from there.
    let changed = json!([{ "event": "account.updated", "to": "over" }]);
    json!({ "key": "losing", "labels": labels("Vente"), "object": "account",
        "definition": {
            "starts": [{ "event": "account.created" }],
            "steps": [first, step("lost", "Perdu", changed),
                      step("later", "À rappeler", json!([])), step("over", "Fini", json!([]))],
        } })
}

/// The accounts have a reason, a rival and a score from 1 to 5, and a guard looks at the
/// reason.
async fn prepared(db: &Db) -> Client {
    let (_, recette) = ready(db).await;
    let accounts = schema_of(&recette, "accounts").await;
    let mut score = field("score", "Note", "number");
    (score["minimum"], score["maximum"]) = (json!(1), json!(5));
    for input in [
        field("reason", "Motif", "text"),
        field("rival", "Concurrent", "text"),
        score,
    ] {
        recette.ok("POST", &accounts, input).await;
    }
    let price = json!({ "type": "field", "field": "extended.reason", "is": "is", "value": "Prix" });
    let guard = json!({ "labels": labels("Trop cher"), "key": "expensive", "object": "account",
        "definition": { "matching": "all", "conditions": [price] } });
    recette.ok("POST", "/guards", guard).await;
    recette
}

async fn answer(client: &Client, account: &str, values: Value) -> (StatusCode, Value) {
    let shown = followed(client, "account", account).await;
    let one = &shown["workflows"][0];
    let path = format!("{WORKFLOWS}/instances/{}/press", id(one));
    let body = json!({ "step": one["step"], "entered_at": one["entered_at"],
                       "transition": one["buttons"][0]["transition"], "values": values });
    client.send("POST", &path, body).await
}

async fn history(client: &Client, account: &str) -> Vec<Value> {
    let path = format!("/accounts/{account}/history");
    let all = client.ok("GET", &path, Value::Null).await;
    all.as_array().unwrap().clone()
}

async fn extended(client: &Client, account: &str) -> Value {
    let path = format!("/accounts/{account}");
    client.ok("GET", &path, Value::Null).await["extended"].clone()
}

#[sqlx::test(migrations = false)]
async fn the_answers_and_the_passage_are_one_thing(pool: PgPool) {
    let db = db(&pool).await;
    let recette = prepared(&db).await;
    recette.ok("POST", SUPPORT, losing()).await;
    close(&recette).await;
    let acme = account(&recette, "ACME", None).await;
    settle(&db).await;

    // The window knows what to show, in order.
    let shown = followed(&recette, "account", &acme).await;
    let buttons = shown["workflows"][0]["buttons"].as_array().unwrap();
    assert_eq!(buttons.len(), 1, "{shown}");
    let asks = buttons[0]["asks"].as_array().unwrap();
    let keys: Vec<_> = asks.iter().map(|one| one["key"].clone()).collect();
    assert_eq!(
        keys,
        ["extended.reason", "extended.rival", "extended.score"]
    );
    assert_eq!(asks[0]["required"], true);
    assert_eq!(buttons[0]["met"], true);

    // Missing, or refused by the field: told by its name, and nothing changed.
    let before = history(&recette, &acme).await.len();
    let told = answer(&recette, &acme, json!({ "extended.rival": "Quai" })).await;
    assert_eq!(why(&told), refusal(422, "extended.reason", "required"));
    let wrong = json!({ "extended.reason": "Délai", "extended.score": 9 });
    let told = answer(&recette, &acme, wrong).await;
    assert_eq!(
        (why(&told).0, &*why(&told).1),
        (422, "extended.score"),
        "{told:?}"
    );
    assert_eq!(at(&recette, &acme).await, "first");
    assert_eq!(extended(&recette, &acme).await.get("rival"), None);

    let good = json!({ "extended.reason": "Délai", "extended.rival": "Quai" });
    assert_eq!(
        answer(&recette, &acme, good).await.0,
        StatusCode::NO_CONTENT
    );
    settle(&db).await;
    // The next step did not hear the answers as a change of the record.
    assert_eq!(at(&recette, &acme).await, "lost");
    let now = extended(&recette, &acme).await;
    assert_eq!(
        (&now["reason"], &now["rival"]),
        (&json!("Délai"), &json!("Quai"))
    );

    // One line more in the history, with both.
    let after = history(&recette, &acme).await;
    assert_eq!(after.len(), before + 1, "{after:#?}");
    assert_eq!(after[0]["kind"], "workflow_instance.advanced");
    let tables = after[0]["changes"].as_array().unwrap().iter();
    let tables: Vec<_> = tables.map(|one| one["table_name"].clone()).collect();
    assert!(tables.contains(&json!("workflows.instances")), "{tables:?}");
    assert!(tables.contains(&json!("accounts.accounts")), "{tables:?}");

    // Later, a change is heard as before.
    let path = format!("/accounts/{acme}");
    let now = recette.ok("GET", &path, Value::Null).await;
    let body = json!({ "version": now["version"], "account": { "name": "ACME 2",
        "status": "prospect", "extended": now["extended"] } });
    recette.ok("PUT", &path, body).await;
    settle(&db).await;
    assert_eq!(at(&recette, &acme).await, "over");
}

#[sqlx::test(migrations = false)]
async fn the_answers_choose_where_the_record_goes(pool: PgPool) {
    let db = db(&pool).await;
    let recette = prepared(&db).await;
    let mut only = losing();
    // Without the last case, the button only works for the price.
    only["definition"]["steps"][0]["transitions"]
        .as_array_mut()
        .unwrap()
        .truncate(1);
    let steps = only["definition"]["steps"].as_array_mut().unwrap();
    steps.retain(|one| one["key"] == "first" || one["key"] == "later");
    recette.ok("POST", SUPPORT, losing()).await;
    close(&recette).await;
    let acme = account(&recette, "ACME", None).await;
    settle(&db).await;
    let price = json!({ "extended.reason": "Prix" });
    assert_eq!(answer(&recette, &acme, price.clone()).await.0, 204);
    assert_eq!(at(&recette, &acme).await, "later");

    open(&recette).await;
    let path = format!("{SUPPORT}/losing");
    let all = recette.ok("GET", WORKFLOWS, Value::Null).await;
    let mut all = all.as_array().unwrap().iter();
    let now = all.find(|one| one["key"] == "losing").unwrap();
    let body = json!({ "version": now["version"], "labels": only["labels"],
                       "definition": only["definition"] });
    recette.ok("PUT", &path, body).await;
    close(&recette).await;
    let quai = account(&recette, "Quai", None).await;
    settle(&db).await;
    let before = history(&recette, &quai).await.len();
    let told = answer(&recette, &quai, json!({ "extended.reason": "Délai" })).await;
    assert_eq!(why(&told), refusal(409, "-", "condition_unmet"));
    // What was answered is undone with the rest.
    assert_eq!(extended(&recette, &quai).await.get("reason"), None);
    assert_eq!(history(&recette, &quai).await.len(), before);
    assert_eq!(answer(&recette, &quai, price).await.0, 204);
    assert_eq!(at(&recette, &quai).await, "later");
}

#[sqlx::test(migrations = false)]
async fn a_field_opens_with_its_value_or_empty(pool: PgPool) {
    let db = db(&pool).await;
    let recette = prepared(&db).await;
    let mut losing = losing();
    for rank in [0, 1] {
        let asks = json!([
            asked("extended.reason", false, false),
            asked("extended.rival", false, true),
            asked("name", false, true)
        ]);
        losing["definition"]["steps"][0]["transitions"][rank]["button"]["asks"] = asks;
    }
    recette.ok("POST", SUPPORT, losing).await;
    close(&recette).await;
    let extended_now = json!({ "reason": "Ancien", "rival": "Quai" });
    let body = json!({ "name": "ACME", "status": "prospect", "extended": extended_now });
    let acme = recette.ok("POST", "/accounts", body).await;
    let acme = id(&acme).to_owned();
    settle(&db).await;
    let shown = followed(&recette, "account", &acme).await;
    let button = &shown["workflows"][0]["buttons"][0];
    let start = json!({ "extended.rival": "Quai", "name": "ACME" });
    assert_eq!(button["start"], start);
    // The record always needs its name, whatever the button says.
    assert_eq!(button["asks"][2]["required"], true);

    // Emptied: gone. Opened empty and left so: as it was.
    let values = json!({ "extended.reason": null, "extended.rival": null, "name": "ACME 2" });
    assert_eq!(answer(&recette, &acme, values).await.0, 204);
    let path = format!("/accounts/{acme}");
    let now = recette.ok("GET", &path, Value::Null).await;
    assert_eq!(now["name"], "ACME 2");
    assert_eq!(now["extended"]["reason"], "Ancien");
    assert_eq!(now["extended"].get("rival"), None, "{now}");
}

#[sqlx::test(migrations = false)]
async fn a_button_gives_the_right_to_answer(pool: PgPool) {
    let db = db(&pool).await;
    let recette = prepared(&db).await;
    let role = json!({ "name": "Lecture", "permissions": ["accounts.read"] });
    let role = recette.ok("POST", "/roles", role).await;
    let hugo = join_as(&recette, "hugo", &role["id"]).await;
    let mut losing = losing();
    for rank in [0, 1] {
        losing["definition"]["steps"][0]["transitions"][rank]["button"]["roles"] =
            json!([role["id"]]);
    }
    recette.ok("POST", SUPPORT, losing).await;
    close(&recette).await;
    let acme = account(&recette, "ACME", None).await;
    settle(&db).await;
    let good = json!({ "extended.reason": "Délai" });
    assert_eq!(answer(&hugo, &acme, good).await.0, 204);
    assert_eq!(extended(&recette, &acme).await["reason"], "Délai");
}

/// Programs and agents read what the button asks for, then press it.
#[sqlx::test(migrations = false)]
async fn a_program_is_told_what_to_give(pool: PgPool) {
    let db = db(&pool).await;
    let recette = prepared(&db).await;
    recette.ok("POST", SUPPORT, losing()).await;
    close(&recette).await;
    let acme = account(&recette, "ACME", None).await;
    settle(&db).await;
    let profile = profile(&recette, "Tout", &["accounts.read", "accounts.write"]).await;
    let program = key(&recette, "Agent", &profile).await.0;
    let record = format!("/v1/views/accounts/records/{acme}");
    let told = program.ok("GET", &record, Value::Null).await;
    let mut all = actions(&told).into_iter();
    let press = all.find(|one| one.contains("press")).unwrap();
    let path = format!("{record}/actions/{press}");
    let told = program.ok("GET", &path, Value::Null).await;
    let parameters = told["parameters"].as_array().unwrap();
    assert_eq!(parameters.len(), 3, "{told}");
    let reason = parameters[0]["name"].as_str().unwrap().to_owned();
    assert_eq!(parameters[0]["required"], true);
    let body = json!({ "values": {}, "request": told["request"] });
    let (status, error) = program.send("POST", &path, body).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{error}");
    assert!(error.to_string().contains(&reason), "{error}");
    let body = json!({ "values": { reason: "Délai" }, "request": told["request"] });
    program.ok("POST", &path, body).await;
    assert_eq!(at(&recette, &acme).await, "lost");
}

#[sqlx::test(migrations = false)]
async fn only_known_fields_are_asked_and_they_stay(pool: PgPool) {
    let db = db(&pool).await;
    let recette = prepared(&db).await;
    let of = |asks: Value| {
        let mut losing = losing();
        losing["definition"]["steps"][0]["transitions"] = json!([button("Perdre", "lost")]);
        losing["definition"]["steps"][0]["transitions"][0]["button"]["asks"] = asks;
        let steps = losing["definition"]["steps"].as_array_mut().unwrap();
        steps.remove(2);
        losing
    };
    let at = "definition.steps[0].transitions[0].button.asks";
    for (asks, place, reason) in [
        (
            json!([asked("extended.nothing", true, false)]),
            "[0]",
            "unknown_field",
        ),
        (json!([asked("", true, false)]), "[0]", "required"),
        (
            json!([asked("name", true, false), asked("name", true, false)]),
            "[1]",
            "asked_twice",
        ),
    ] {
        let told = recette.send("POST", SUPPORT, of(asks)).await;
        assert_eq!(
            why(&told),
            refusal(422, &format!("{at}{place}.field"), reason)
        );
    }
    let made = of(json!([asked("extended.reason", true, false)]));
    recette.ok("POST", SUPPORT, made).await;

    // The workflow needs it: its name is told.
    let accounts = schema_of(&recette, "accounts").await;
    let schema = accounts.trim_end_matches("/fields");
    let now = recette.ok("GET", schema, Value::Null).await;
    let mut fields = now["fields"].as_array().unwrap().iter();
    let reason = fields.find(|one| one["key"] == "reason").unwrap();
    let path = format!("{accounts}/{}", id(reason));
    let told = recette.send("DELETE", &path, Value::Null).await;
    assert_eq!(why(&told), refusal(409, "-", "setting_used"));
    assert!(told.1.to_string().contains("Vente"), "{}", told.1);
}
