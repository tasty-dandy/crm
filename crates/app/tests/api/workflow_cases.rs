//! What happens at a step has several cases: the first one that is met tells where the record
//! goes.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::common::db;
use crate::modules::{refusal, why};
use crate::objects::{close, id};
use crate::workflow_actions::{
    SUPPORT, TICKETS, WORKFLOWS, at, button, followed, labels, made, press, save, settle, step,
};
use crate::workflow_records::{acme, installation, prepared, told};

const SITE: &str = "/workflows/support/site";

/// A case of « Clôturer ».
fn closing(more: Value, to: &str) -> Value {
    let mut case = more;
    case["button"] = json!({ "key": "close", "labels": labels("Clôturer") });
    case["to"] = to.into();
    case
}

/// « En cours », that makes a ticket, goes to « Clôturé » or to « En attente ». This one goes
/// back to « En cours ».
fn site(ways: Value) -> Value {
    let mut site = installation("site", 1, ways);
    let steps = site["definition"]["steps"].as_array_mut().unwrap();
    steps.push(step(
        "waiting",
        "En attente",
        json!([button("Reprendre", "running")]),
    ));
    site
}

#[sqlx::test(migrations = false)]
async fn a_button_leads_where_its_first_case_that_is_met_says(pool: PgPool) {
    let db = db(&pool).await;
    let recette = prepared(&db).await;
    let ways = json!([
        closing(json!({ "guard": "client" }), "closed"),
        closing(json!({}), "waiting"),
    ]);
    recette.ok("POST", SUPPORT, site(ways)).await;
    close(&recette).await;
    let acme = acme(&db, &recette).await;

    // One button, whatever the number of its cases.
    let shown = followed(&recette, "account", &acme).await;
    let buttons = shown["workflows"][0]["buttons"].as_array().unwrap();
    assert_eq!(buttons.len(), 1);
    assert_eq!(buttons[0]["transition"], 0);
    assert_eq!(buttons[0]["met"], true);
    // The case that is not met can be forced: the other one is what the button does.
    let forced = shown["workflows"][0]["forced"].as_array().unwrap();
    assert_eq!(forced.len(), 1);
    assert_eq!(forced[0]["transition"], 0);

    assert_eq!(press(&recette, &acme, 0).await.0, 204);
    assert_eq!(at(&recette, &acme).await, "waiting");
    let (kind, last) = told(&recette, &format!("/accounts/{acme}")).await.remove(0);
    assert_eq!(kind, "advanced");
    assert_eq!(last["by"]["labels"]["fr"], "Clôturer");
    assert_eq!(last["to"]["fr"], "En attente");
    assert_eq!(last.get("guard"), None);

    // Back to an earlier step: what is done on entering it is done again.
    assert_eq!(made(&recette, TICKETS).await.len(), 1);
    assert_eq!(press(&recette, &acme, 0).await.0, 204);
    assert_eq!(at(&recette, &acme).await, "running");
    assert_eq!(made(&recette, TICKETS).await.len(), 2);

    // The guard is looked at when it is pressed, not when the page was shown.
    let shown = followed(&recette, "account", &acme).await;
    save(&recette, &acme, "customer", Some("D-7")).await;
    let one = &shown["workflows"][0];
    let path = format!("{WORKFLOWS}/instances/{}/press", id(one));
    let body = json!({ "step": one["step"], "entered_at": one["entered_at"], "transition": 0 });
    assert_eq!(recette.send("POST", &path, body).await.0, 204);
    assert_eq!(at(&recette, &acme).await, "closed");
    let (_, last) = told(&recette, &format!("/accounts/{acme}")).await.remove(0);
    assert_eq!(last["guard"]["fr"], "Client");
}

#[sqlx::test(migrations = false)]
async fn without_any_case_met_the_record_stays(pool: PgPool) {
    let db = db(&pool).await;
    let recette = prepared(&db).await;
    let told = json!({ "guard": "client", "otherwise": labels("Il manque le client.") });
    let ways = json!([
        closing(told, "closed"),
        { "event": "account.updated", "guard": "client", "to": "closed" },
        { "event": "account.archived", "to": "waiting" },
    ]);
    recette.ok("POST", SUPPORT, site(ways)).await;
    close(&recette).await;
    let acme = acme(&db, &recette).await;

    let refused = press(&recette, &acme, 0).await;
    assert_eq!(why(&refused), refusal(409, "-", "condition_unmet"));
    assert_eq!(
        refused.1["error"]["otherwise"]["fr"],
        "Il manque le client."
    );
    // An event is waited for again.
    save(&recette, &acme, "prospect", Some("D-8")).await;
    settle(&db).await;
    assert_eq!(at(&recette, &acme).await, "running");
    save(&recette, &acme, "customer", Some("D-8")).await;
    settle(&db).await;
    assert_eq!(at(&recette, &acme).await, "closed");
}

#[sqlx::test(migrations = false)]
async fn each_case_can_be_forced(pool: PgPool) {
    let db = db(&pool).await;
    let recette = prepared(&db).await;
    let ways = json!([
        closing(json!({ "guard": "client" }), "closed"),
        closing(json!({}), "waiting"),
    ]);
    recette.ok("POST", SUPPORT, site(ways)).await;
    close(&recette).await;
    let acme = acme(&db, &recette).await;
    save(&recette, &acme, "customer", Some("D-7")).await;
    settle(&db).await;

    // The button would close it: « En attente » is the other choice.
    let shown = followed(&recette, "account", &acme).await;
    let one = &shown["workflows"][0];
    let forced = one["forced"].as_array().unwrap();
    assert_eq!(forced.len(), 1);
    assert_eq!(
        (&forced[0]["transition"], &forced[0]["lead"]),
        (&json!(1), &json!(0))
    );
    assert_eq!(forced[0]["unmet"]["first"]["fr"], "Clôturé");
    let path = format!("{WORKFLOWS}/instances/{}/force", id(one));
    let force = |transition: usize| {
        json!({ "step": one["step"], "entered_at": one["entered_at"],
                "transition": transition, "reason": "Le client attend une pièce" })
    };
    let refused = recette.send("POST", &path, force(0)).await;
    assert_eq!(why(&refused), refusal(409, "-", "nothing_to_force"));
    assert_eq!(recette.send("POST", &path, force(1)).await.0, 204);
    assert_eq!(at(&recette, &acme).await, "waiting");
}

#[sqlx::test(migrations = false)]
async fn what_is_never_tried_is_refused(pool: PgPool) {
    let db = db(&pool).await;
    let recette = prepared(&db).await;
    let ways = json!([
        closing(json!({}), "waiting"),
        closing(json!({ "guard": "client" }), "closed"),
    ]);
    let refused = recette.send("POST", SUPPORT, site(ways)).await;
    let place = "definition.steps[0].transitions[0].guard";
    assert_eq!(why(&refused), refusal(422, place, "condition_missing"));

    // Two buttons can have the same name: each one is on its own.
    let apart = json!([button("Clôturer", "waiting"), button("Clôturer", "closed")]);
    let made = recette.ok("POST", SUPPORT, site(apart)).await;
    let ways = json!([
        closing(json!({ "guard": "client" }), "closed"),
        closing(json!({ "guard": "client" }), "waiting"),
    ]);
    // Nobody would know why nothing happens.
    let body = json!({ "version": made["version"], "labels": made["labels"],
                       "definition": site(ways)["definition"] });
    let refused = recette.send("PUT", SITE, body).await;
    let place = "definition.steps[0].transitions[0].otherwise.fr";
    assert_eq!(why(&refused), refusal(422, place, "required"));
}
