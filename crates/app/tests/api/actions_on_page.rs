//! What programs and agents do on the page of a record, of what the company set there: its
//! workflows, and the page itself.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::actions::{actions, errors, parameters};
use crate::batches::{hold, open, release};
use crate::common::{Client, db};
use crate::objects::close;
use crate::views::program;
use crate::workflow_actions::{SUPPORT, TICKETS, at, made, settle};
use crate::workflow_records::{acme, all, by_button, counted, finish, prepared};
use crate::workflow_rescue::{behind, site};

fn path(account: &str, action: &str) -> String {
    format!("/v1/views/accounts/records/{account}/actions/{action}")
}

/// Those of the page of an account.
async fn shown(client: &Client, account: &str) -> Value {
    let path = format!("/v1/views/accounts/records/{account}");
    client.ok("GET", &path, Value::Null).await
}

/// The only one whose name starts so.
fn named<'a>(shown: &'a Value, start: &str) -> Option<&'a Value> {
    let mut all = shown["actions"].as_array().unwrap().iter();
    let found = all.find(|one| one["name"].as_str().unwrap().starts_with(start));
    assert!(all.all(|one| !one["name"].as_str().unwrap().starts_with(start)));
    found
}

fn name(one: &Value) -> &str {
    one["name"].as_str().unwrap()
}

#[sqlx::test(migrations = false)]
async fn an_agent_has_a_record_advance(pool: PgPool) {
    let db = db(&pool).await;
    let recette = prepared(&db).await;
    let ways = by_button(all("closed"));
    recette.ok("POST", SUPPORT, site(ways)).await;
    let rights = [
        "accounts.write",
        "workflows.force",
        "m_support:ticket.write",
    ];
    let agent = program(&recette, &rights).await;
    close(&recette).await;
    let acme = acme(&db, &recette).await;

    let page = shown(&agent, &acme).await;
    let button = named(&page, "press_").unwrap();
    assert_eq!(button["label"], "Clôturer");
    assert_eq!(button["unavailable"]["reason"], "condition_unmet");
    let button = path(&acme, name(button));
    let (status, answer) = agent.send("POST", &button, json!({ "values": {} })).await;
    assert_eq!(status, 409);
    assert_eq!(answer["error"]["reason"], "condition_unmet");

    // One more ticket, that counts with the others.
    let add = path(&acme, name(named(&page, "add_record_").unwrap()));
    let told = agent.ok("GET", &add, Value::Null).await;
    assert!(
        told["label"]
            .as_str()
            .unwrap()
            .starts_with("Ajouter une fiche")
    );
    let doing = json!({ "values": { "name": "Former", "extended.folder": "D-7" } });
    let done = agent.ok("POST", &add, doing).await;
    let tickets = made(&recette, TICKETS).await;
    assert_eq!(tickets.len(), 3);
    assert!(tickets.iter().any(|one| one["id"] == done["key"]));
    assert_eq!(counted(&recette, &acme).await, (0, 3, false));

    for ticket in &tickets {
        finish(&recette, ticket).await;
    }
    settle(&db).await;
    let page = shown(&agent, &acme).await;
    assert_eq!(named(&page, "press_").unwrap()["unavailable"], Value::Null);
    assert!(named(&page, "force_").is_none());
    let request = agent.ok("GET", &button, Value::Null).await["request"].clone();
    let doing = json!({ "values": {}, "request": request });
    let done = agent.ok("POST", &button, doing.clone()).await;
    assert_eq!(done["key"], acme.as_str());
    assert_eq!(at(&recette, &acme).await, "closed");
    // Sent again after a cut, then by someone who still sees the former step.
    assert_eq!(agent.ok("POST", &button, doing).await, done);
    let (status, answer) = agent.send("POST", &button, json!({ "values": {} })).await;
    assert_eq!(
        (status.as_u16(), &answer["error"]["reason"]),
        (409, &json!("step_changed"))
    );
    assert_eq!(answer["error"]["step"]["fr"], "Clôturé");
    let history = format!("/accounts/{acme}/history");
    let history = recette.ok("GET", &history, Value::Null).await;
    assert_eq!(history[0]["connection"], "Site web");
}

#[sqlx::test(migrations = false)]
async fn an_agent_forces_a_step_with_a_reason(pool: PgPool) {
    let db = db(&pool).await;
    let recette = prepared(&db).await;
    let agent = program(&recette, &["accounts.write", "workflows.force"]).await;
    let acme = behind(&db, &recette, by_button(all("closed"))).await;

    // Only an administrator has it follow the version of today, which no program is.
    let page = shown(&agent, &acme).await;
    assert!(named(&page, "change_version_").is_none());
    let screen = format!("/views/account/records/{acme}/actions");
    let screen = recette.ok("GET", &screen, Value::Null).await;
    let moves = screen.as_array().unwrap().iter();
    let moves: Vec<_> = moves
        .filter(|one| one["key"].as_str().unwrap().starts_with("change_version_"))
        .collect();
    assert_eq!(moves.len(), 1);
    assert_eq!(moves[0]["names"]["fr"], "Déplacer vers la version 2");
    let (status, _) = agent
        .send(
            "POST",
            &path(&acme, moves[0]["key"].as_str().unwrap()),
            json!({ "values": {} }),
        )
        .await;
    assert_eq!(status, 404);

    let force = named(&page, "force_").unwrap();
    assert_eq!(force["label"], "Forcer « Clôturer »");
    let force = path(&acme, name(force));
    let told = agent.ok("GET", &force, Value::Null).await;
    assert_eq!(parameters(&told), json!({ "reason*": null }));
    let (_, answer) = agent.send("POST", &force, json!({ "values": {} })).await;
    assert_eq!(errors(&answer["error"]), ["reason: required"]);
    assert_eq!(at(&recette, &acme).await, "running");
    let doing = json!({ "values": { "reason": "Le client a annulé" } });
    agent.ok("POST", &force, doing).await;
    assert_eq!(at(&recette, &acme).await, "closed");
}

#[sqlx::test(migrations = false)]
async fn an_agent_arranges_the_page(pool: PgPool) {
    let db = db(&pool).await;
    let recette = prepared(&db).await;
    let agent = program(&recette, &["accounts.read", "schemas.write"]).await;
    let reader = program_named(&recette).await;
    close(&recette).await;
    hold(&pool, "Recette").await;
    let acme = crate::workflow_actions::account(&recette, "ACME", None).await;
    let layout = "/widgets/screens/account/layout";

    // Locked, as the screen says.
    let page = shown(&agent, &acme).await;
    assert_eq!(actions(&page), ["!customize"]);
    assert_eq!(page["actions"][0]["label"], "Personnaliser la fiche");
    assert_eq!(
        page["actions"][0]["unavailable"]["reason"],
        "settings_locked"
    );
    assert_eq!(actions(&shown(&reader, &acme).await), [""; 0]);
    let customize = path(&acme, "customize");
    let (status, answer) = agent
        .send("POST", &customize, json!({ "values": {} }))
        .await;
    assert_eq!(
        (status.as_u16(), &answer["error"]["reason"]),
        (409, &json!("settings_locked"))
    );

    release(&pool, "Recette").await;
    open(&recette).await;
    assert_eq!(actions(&shown(&agent, &acme).await), ["customize"]);
    let told = agent.ok("GET", &customize, Value::Null).await;
    let now = recette.ok("GET", layout, Value::Null).await;
    let given = parameters(&told);
    assert_eq!(given["sections*"], now["sections"]);

    let doing = json!({ "values": { "sections": [{ "colour": "red" }] },
        "request": told["request"] });
    let (status, answer) = agent.send("POST", &customize, doing).await;
    assert_eq!(status, 422, "{answer}");
    assert_eq!(errors(&answer["error"]), ["sections: layout_format"]);
    let mut sections = now["sections"].clone();
    sections[0]["labels"] = json!({ "fr": "L'essentiel" });
    let doing = json!({ "values": { "sections": sections }, "request": told["request"] });
    agent.ok("POST", &customize, doing).await;
    let saved = recette.ok("GET", layout, Value::Null).await;
    assert_eq!(saved["sections"][0]["labels"]["fr"], "L'essentiel");

    // What was described before is not what it is now.
    let doing = json!({ "values": { "sections": now["sections"] } });
    let (_, answer) = agent.send("POST", &customize, doing.clone()).await;
    assert_eq!(answer["error"]["reason"], "describe_first");
    let mut late = doing;
    late["request"] = told["request"].clone();
    late["request"] = json!(late["request"].as_str().unwrap().replace(
        &told["request"].as_str().unwrap()[..36],
        "01890000-0000-7000-8000-000000000001",
    ));
    let (_, answer) = agent.send("POST", &customize, late).await;
    assert_eq!(answer["error"]["reason"], "changed_since");

    let reset = path(&acme, "reset_layout");
    let request = agent.ok("GET", &reset, Value::Null).await["request"].clone();
    agent
        .ok("POST", &reset, json!({ "values": {}, "request": request }))
        .await;
    let saved = recette.ok("GET", layout, Value::Null).await;
    assert_eq!(saved["sections"], now["sections"]);
    assert_eq!(saved["reset"], Value::Null);
}

/// One that only reads.
async fn program_named(client: &Client) -> Client {
    let reads = crate::api_keys::profile(client, "Lecture", &["accounts.read"]).await;
    crate::api_keys::key(client, "Lecture", &reads).await.0
}
