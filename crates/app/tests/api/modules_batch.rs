//! What programs see and do of the changes of a copy: they start them, and a person ends them.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::api_keys::{key, profile};
use crate::batches::{BATCH, CLOSE, locks, norelia, open};
use crate::common::{Client, db};
use crate::copies::ENVIRONMENTS;
use crate::modules::{MODULES, module, refusal, why};
use crate::views::{program, read};

const ACTION: &str = "/v1/views/modules/actions/change_settings";

async fn described(client: &Client) -> Value {
    read(client, "/modules").await
}

fn can_start(view: &Value) -> bool {
    let mut actions = view["actions"].as_array().unwrap().iter();
    actions.any(|one| one["name"] == "change_settings")
}

async fn start(client: &Client) -> Value {
    client.ok("POST", ACTION, json!({ "values": {} })).await
}

/// Another program in this copy, whose first one has the usual name.
async fn program_in(client: &Client) -> Client {
    let rights = ["schemas.write", "schemas.create_modules"];
    program(client, &rights).await
}

#[sqlx::test(migrations = false)]
async fn a_program_starts_to_change_a_copy(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = norelia(&db).await;
    let copy = norelia.copy(norelia.input("Recette")).await;
    let recette = norelia.within(&copy);
    let claude = program_in(&recette).await;

    let view = described(&claude).await;
    assert_eq!(view["batch"]["open"], false);
    assert_eq!(view["batch"]["key"], Value::Null);
    let action = &view["actions"][0];
    assert_eq!(action["name"], "change_settings");
    assert_eq!(action["label"], "Modifier les réglages");
    assert_eq!(action["unavailable"], Value::Null);
    let asks = claude.ok("GET", ACTION, Value::Null).await;
    assert_eq!(asks["parameters"], json!([]));
    assert_eq!(locks(&recette).await.1, false);
    let wrong = claude
        .send("POST", ACTION, json!({ "values": { "x": 1 } }))
        .await;
    assert_eq!(why(&wrong), refusal(422, "x", "unknown_parameter"));
    assert_eq!(locks(&recette).await.1, false);

    let done = start(&claude).await;
    assert_eq!(done["view"], "modules");
    assert_eq!(locks(&recette).await, (json!(false), json!(true)));
    // Asked for again, it goes on.
    assert_eq!(start(&claude).await["key"], done["key"]);

    // It is told as the work of the person, through the program.
    let events = norelia.client.ok("GET", "/events", Value::Null).await;
    let events = events.as_array().unwrap();
    let opened = events
        .iter()
        .find(|event| event["event"] == "settings_batch.opened");
    let opened = opened.unwrap_or_else(|| panic!("{events:?}"));
    assert_eq!(
        (&opened["actor_name"], &opened["connection"]),
        (&json!("Claire"), &json!("Site web"))
    );

    recette
        .ok("POST", MODULES, module("sales", "Ventes", &[]))
        .await;
    let view = described(&claude).await;
    let batch = &view["batch"];
    assert_eq!(
        (&batch["open"], &batch["opened_by"]),
        (&json!(true), &json!("Claire"))
    );
    assert_eq!(batch["opened_through"], "Site web");
    assert!(!can_start(&view));
    let change = &batch["changes"]["lines"][0]["values"];
    assert_eq!(batch["changes"]["total"], 1);
    assert_eq!(
        (&change["action"]["key"], &change["name"]),
        (&json!("added"), &json!("Ventes"))
    );
    // All of them are read by pages too.
    assert_eq!(batch["key"], done["key"]);
    let path = format!("/modules/records/{}", done["key"].as_str().unwrap());
    let record = read(&claude, &format!("{path}?section=changes&limit=1")).await;
    assert_eq!(record["sections"][0]["lines"], batch["changes"]["lines"]);

    // Another program works there too, and sees who started.
    let rights = ["schemas.write", "schemas.create_modules"];
    let other = profile(&recette, "Autre", &rights).await;
    let (other, _) = key(&recette, "Autre", &other).await;
    assert_eq!(described(&other).await["batch"]["opened_by"], "Claire");
}

#[sqlx::test(migrations = false)]
async fn only_a_person_ends_the_changes(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = norelia(&db).await;
    let copy = norelia.copy(norelia.input("Recette")).await;
    let recette = norelia.within(&copy);
    let claude = program_in(&recette).await;
    let done = start(&claude).await;
    recette
        .ok("POST", MODULES, module("sales", "Ventes", &[]))
        .await;

    // Claire is an administrator, and sees these buttons.
    for name in [
        "close",
        "abandon",
        "close_batch",
        "create_copy",
        "update_copy",
    ] {
        let path = format!("/v1/views/modules/actions/{name}");
        let answer = claude.send("POST", &path, json!({ "values": {} })).await;
        assert_eq!(
            why(&answer),
            refusal(404, "action", "unknown_action"),
            "{name}"
        );
    }
    let copy = format!("{ENVIRONMENTS}/{}", copy["id"].as_str().unwrap());
    for (method, path, body) in [
        ("POST", CLOSE, json!({ "name": "Ventes" })),
        ("DELETE", BATCH, Value::Null),
        ("POST", BATCH, Value::Null),
        ("POST", ENVIRONMENTS, norelia.input("Essais")),
        ("POST", "/environments/version", Value::Null),
        ("DELETE", &copy, Value::Null),
    ] {
        let answer = claude.send(method, path, body).await;
        assert_eq!(
            why(&answer),
            refusal(403, "-", "for_screens"),
            "{method} {path}"
        );
    }

    // A person ends them while the program works: what was saved stays.
    recette.ok("POST", CLOSE, json!({ "name": "Ventes" })).await;
    let view = described(&claude).await;
    assert_eq!(view["batch"]["open"], false);
    let path = format!(
        "/v1/views/modules/records/{}",
        done["key"].as_str().unwrap()
    );
    assert_eq!(claude.get(&path).await.0, 404);
    let all = read(&claude, "/modules/records?search=ventes").await;
    assert_eq!(all["total"], 1);
}

#[sqlx::test(migrations = false)]
async fn a_program_is_told_why_it_cannot_start(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = norelia(&db).await;
    // In production, the action does not exist, and the reason says where to go.
    let in_production = program_in(&norelia.client).await;
    let view = described(&in_production).await;
    assert_eq!(view["batch"]["open"], false);
    assert!(!can_start(&view));
    assert!(
        view["batch"]["note"]
            .as_str()
            .unwrap()
            .contains("copie de test")
    );
    for method in ["GET", "POST"] {
        let body = if method == "GET" {
            Value::Null
        } else {
            json!({ "values": {} })
        };
        let answer = in_production.send(method, ACTION, body).await;
        assert_eq!(why(&answer), refusal(409, "-", "only_in_copy"), "{method}");
        let message = answer.1["error"]["message"].as_str().unwrap();
        assert!(message.contains("a person has to make it"), "{message}");
    }

    let first = norelia.copy(norelia.input("Recette")).await;
    let second = norelia.copy(norelia.input("Essais")).await;
    let (first, second) = (norelia.within(&first), norelia.within(&second));
    let claude = program_in(&second).await;
    open(&first).await;
    let action = described(&claude).await["actions"][0].clone();
    assert_eq!(action["unavailable"]["reason"], "other_batch_open");
    let text = action["unavailable"]["text"].as_str().unwrap();
    assert!(text.contains("« Recette »"), "{text}");
    let answer = claude.send("POST", ACTION, json!({ "values": {} })).await;
    assert_eq!(why(&answer), refusal(409, "-", "other_batch_open"));

    let role = json!({ "name": "Ventes", "permissions": [] });
    first.ok("POST", "/roles", role).await;
    first.ok("POST", CLOSE, json!({ "name": "Ventes" })).await;
    let action = described(&claude).await["actions"][0].clone();
    assert_eq!(action["unavailable"]["reason"], "copy_behind");
}
