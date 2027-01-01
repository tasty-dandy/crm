//! What gets a record that is stuck out of its step: going on without the condition, and
//! following the version of today.

use axum::http::StatusCode;
use crm_kernel::Db;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::backups::join_as;
use crate::batches::open;
use crate::common::{Client, db};
use crate::modules::{refusal, why};
use crate::objects::{close, id};
use crate::workflow_actions::{
    SUPPORT, TICKET, TICKETS, WORKFLOWS, account, at, button, copy, create, followed, labels, made,
    names, press, save, settle, step,
};
use crate::workflow_records::{
    acme, all, by_button, by_itself, counted, finish, installation, prepared, told, turn,
};

const SITE: &str = "/workflows/support/site";

/// A ticket, that needs the folder of the account.
fn ticket(name: &str) -> Value {
    let folder = json!({ "extended.folder": copy("record.extended.folder") });
    create(&name.to_lowercase(), TICKET, name, folder)
}

/// « En cours » has two tickets, then waits. Something is done on leaving it, and on
/// entering « Clôturé ».
pub fn site(ways: Value) -> Value {
    let mut site = installation("site", 2, ways);
    let steps = &mut site["definition"]["steps"];
    steps[0]["exit_actions"] = json!([ticket("Review")]);
    steps[1]["actions"] = json!([ticket("Thanks")]);
    site
}

async fn role(client: &Client, name: &str, permissions: Value) -> Value {
    let role = json!({ "name": name, "permissions": permissions });
    client.ok("POST", "/roles", role).await["id"].clone()
}

async fn only(client: &Client, account: &str) -> Value {
    let shown = followed(client, "account", account).await;
    shown["workflows"][0].clone()
}

/// Asks for something about where a record is, as it was shown.
async fn ask(client: &Client, one: &Value, how: &str, more: Value) -> (StatusCode, Value) {
    let mut body = json!({ "step": one["step"], "entered_at": one["entered_at"] });
    for (key, value) in more.as_object().unwrap() {
        body[key] = value.clone();
    }
    let path = format!("{WORKFLOWS}/instances/{}/{how}", id(one));
    client.send("POST", &path, body).await
}

async fn force(client: &Client, one: &Value, transition: usize) -> (StatusCode, Value) {
    let more = json!({ "transition": transition, "reason": "Le client a annulé" });
    ask(client, one, "force", more).await
}

async fn go(client: &Client, one: &Value, version: i64, to: &str) -> (StatusCode, Value) {
    let more = json!({ "version": version, "to": to, "reason": "Condition impossible" });
    ask(client, one, "move", more).await
}

async fn choices(client: &Client, one: &Value) -> (StatusCode, Value) {
    let path = format!("{WORKFLOWS}/instances/{}/move", id(one));
    client.send("GET", &path, Value::Null).await
}

/// Makes the next version of the workflow.
async fn publish(client: &Client, version: i64, workflow: &Value) {
    open(client).await;
    let body = json!({ "version": version, "labels": workflow["labels"],
                       "definition": workflow["definition"] });
    client.ok("PUT", SITE, body).await;
    close(client).await;
}

async fn kinds(client: &Client, account: &str) -> Vec<String> {
    let history = told(client, &format!("/accounts/{account}")).await;
    history.into_iter().map(|(kind, _)| kind).collect()
}

#[sqlx::test(migrations = false)]
async fn forcing_takes_a_right_and_a_reason(pool: PgPool) {
    let db = db(&pool).await;
    let recette = prepared(&db).await;
    recette
        .ok("POST", SUPPORT, site(by_button(all("closed"))))
        .await;
    // Hugo changes the accounts, Lea forces without changing them, and Bob does not see
    // them.
    let sales = role(&recette, "Ventes", json!(["accounts.write"])).await;
    let hugo = join_as(&recette, "hugo", &sales).await;
    let forces = json!(["accounts.read", "workflows.force"]);
    let forces = role(&recette, "Secours", forces).await;
    let lea = join_as(&recette, "lea", &forces).await;
    let blind = role(&recette, "Aveugle", json!(["workflows.force"])).await;
    let bob = join_as(&recette, "bob", &blind).await;
    close(&recette).await;
    let acme = acme(&db, &recette).await;
    finish(&recette, &made(&recette, TICKETS).await[0]).await;
    settle(&db).await;

    let one = only(&hugo, &acme).await;
    assert_eq!(one["buttons"][0]["met"], false);
    assert_eq!(one["forced"], json!([]));
    for (client, reason) in [(&hugo, "missing_permission"), (&bob, "missing_permission")] {
        let refused = force(client, &one, 0).await;
        assert_eq!(why(&refused), refusal(403, "-", reason));
    }
    assert_eq!(only(&recette, &acme).await["forced"][0]["transition"], 0);
    let one = only(&lea, &acme).await;
    assert_eq!(one["buttons"], json!([]));
    let way = &one["forced"][0];
    assert_eq!(way["button"]["fr"], "Clôturer");
    assert_eq!(way["to"]["fr"], "Clôturé");
    let missing = &way["unmet"]["records"];
    assert_eq!((&missing["met"], &missing["all"]), (&json!(1), &json!(2)));
    assert_eq!(missing["expected"]["guard"]["fr"], "Closed");
    assert_eq!(way["unmet"]["guard"], Value::Null);

    for reason in [None, Some(""), Some("  \t ")] {
        let mut more = json!({ "transition": 0 });
        if let Some(reason) = reason {
            more["reason"] = reason.into();
        }
        let refused = ask(&lea, &one, "force", more).await;
        assert_eq!(why(&refused), refusal(422, "reason", "required"));
    }
    assert_eq!(at(&recette, &acme).await, "running");

    // Lea sees no ticket. What is done on the way is done all the same.
    let more = json!({ "transition": 0, "reason": "  Le client a annulé " });
    assert_eq!(ask(&lea, &one, "force", more).await.0, 204);
    assert_eq!(at(&recette, &acme).await, "closed");
    let tickets = made(&recette, TICKETS).await;
    assert_eq!(names(&tickets), ["Livrer", "Brancher", "Review", "Thanks"]);
    let again = force(&lea, &one, 0).await;
    assert_eq!(why(&again), refusal(409, "-", "step_changed"));

    // Who, when, why, and what was missing, without the name of any ticket.
    let path = format!("/accounts/{acme}/history");
    let history = lea.ok("GET", &path, Value::Null).await;
    let forced = &history[0];
    assert_eq!(forced["kind"], "workflow_instance.forced");
    assert_eq!(forced["actor_name"], "lea");
    assert!(forced["occurred_at"].is_string());
    let last = &told(&lea, &format!("/accounts/{acme}")).await[0].1;
    assert_eq!(last["from"]["fr"], "En cours");
    assert_eq!(last["to"]["fr"], "Clôturé");
    assert_eq!(last["by"]["kind"], "force");
    assert_eq!(last["by"]["reason"], "Le client a annulé");
    assert_eq!(last["by"]["button"]["fr"], "Clôturer");
    assert_eq!(last["by"]["unmet"], way["unmet"]);
    for name in names(&tickets) {
        assert!(!history.to_string().contains(name), "{name}");
    }
}

#[sqlx::test(migrations = false)]
async fn only_a_condition_that_is_not_met_is_forced(pool: PgPool) {
    let db = db(&pool).await;
    let recette = prepared(&db).await;
    let forces = json!(["accounts.write", "workflows.force"]);
    let forces = role(&recette, "Secours", forces).await;
    let lea = join_as(&recette, "lea", &forces).await;
    let boss = role(&recette, "Direction", json!(["accounts.read"])).await;
    let mut kept = button("Valider", "closed");
    kept["button"]["roles"] = json!([boss]);
    kept["guard"] = "client".into();
    kept["otherwise"] = labels("Ce compte n'est pas client.");
    let mut spent = all("closed");
    spent["total"] = json!({ "field": "extended.cost", "is": "at_least", "value": 100 });
    spent["count"] = Value::Null;
    let ways = json!([
        button("Clôturer", "closed"),
        kept,
        // The last one is taken by the event: it is not what is forced.
        { "event": "account.archived", "guard": "client", "to": "closed" },
        { "event": "account.archived", "to": "other" },
        { "records": spent, "to": "closed" },
    ]);
    let mut input = site(ways);
    let steps = input["definition"]["steps"].as_array_mut().unwrap();
    steps.push(step("other", "Autre", json!([])));
    recette.ok("POST", SUPPORT, input).await;
    close(&recette).await;

    let first = acme(&db, &recette).await;
    let ranks = |one: &Value| -> Vec<i64> {
        let ways = one["forced"].as_array().unwrap().iter();
        ways.map(|way| way["transition"].as_i64().unwrap())
            .collect()
    };
    let one = only(&recette, &first).await;
    assert_eq!(ranks(&one), [1, 2, 4]);
    let total = &one["forced"][2]["unmet"]["records"];
    assert_eq!(total["expected"], Value::Null);
    assert_eq!(total["total"]["value"], 100.0);
    assert_eq!(total["total"].get("sum"), None);
    let refused = force(&recette, &one, 0).await;
    assert_eq!(why(&refused), refusal(409, "-", "nothing_to_force"));
    let refused = force(&recette, &one, 9).await;
    assert_eq!(why(&refused), refusal(409, "-", "record_changed"));
    // The roles of a button still say who decides.
    let hers = only(&lea, &first).await;
    assert_eq!(ranks(&hers), [2, 4]);
    let refused = force(&lea, &hers, 1).await;
    assert_eq!(why(&refused), refusal(403, "-", "role_not_allowed"));

    // An archived record stays where it is.
    let path = format!("/accounts/{first}");
    let archive = format!("{path}/archive");
    recette.status("POST", &archive, Value::Null).await;
    let refused = force(&recette, &one, 1).await;
    assert_eq!(why(&refused), refusal(409, "-", "followed_archived"));
    assert_eq!(only(&recette, &first).await["forced"], json!([]));

    // An event that did not come, records that are not ready, and a button.
    for (client, rank) in [(&lea, 2), (&lea, 4), (&recette, 1)] {
        let acme = acme(&db, &recette).await;
        let one = only(client, &acme).await;
        assert_eq!(force(client, &one, rank).await.0, 204);
        assert_eq!(at(&recette, &acme).await, "closed", "{rank}");
        settle(&db).await;
        assert_eq!(kinds(&recette, &acme).await, ["forced", "started"]);
    }

    // Once it is met, the button is enough.
    let other = acme(&db, &recette).await;
    save(&recette, &other, "customer", Some("D-7")).await;
    settle(&db).await;
    let one = only(&recette, &other).await;
    // The event would now lead by its first case: its other one is what is forced.
    assert_eq!(ranks(&one), [3, 4]);
    assert_eq!(one["forced"][0]["lead"], 2);
    assert_eq!(one["forced"][0]["unmet"]["first"]["fr"], "Clôturé");
    let refused = force(&recette, &one, 1).await;
    assert_eq!(why(&refused), refusal(409, "-", "nothing_to_force"));
}

#[sqlx::test(migrations = false)]
async fn an_action_that_fails_keeps_a_forced_record_where_it_is(pool: PgPool) {
    let db = db(&pool).await;
    let recette = prepared(&db).await;
    let mut input = site(by_button(all("closed")));
    input["definition"]["steps"][0]["actions"] = json!([]);
    // The first action goes through, the next one has no folder.
    let first = create(
        "first",
        TICKET,
        "Premier",
        json!({
            "extended.folder": { "mode": "constant", "value": "D-1" },
        }),
    );
    let exits = input["definition"]["steps"][0]["exit_actions"].as_array_mut();
    exits.unwrap().insert(0, first);
    recette.ok("POST", SUPPORT, input).await;
    close(&recette).await;
    let acme = account(&recette, "ACME", None).await;
    settle(&db).await;
    let one = only(&recette, &acme).await;
    let refused = force(&recette, &one, 0).await;
    assert_eq!(why(&refused), refusal(409, "-", "action_failed"));
    assert_eq!(refused.1["error"]["cause"]["reason"], "required");
    assert_eq!(at(&recette, &acme).await, "running");
    assert!(made(&recette, TICKETS).await.is_empty());
    assert_eq!(kinds(&recette, &acme).await, ["started"]);
    save(&recette, &acme, "prospect", Some("D-7")).await;
    settle(&db).await;
    assert_eq!(force(&recette, &one, 0).await.0, 204);
    let tickets = made(&recette, TICKETS).await;
    assert_eq!(names(&tickets), ["Premier", "Review", "Thanks"]);
}

/// « À préparer », that asks for the folder, then the site.
pub fn first_version() -> Value {
    let mut first = site(by_button(all("closed")));
    let mut ready = step("ready", "À préparer", json!([button("Lancer", "running")]));
    ready["fields"] = json!(["extended.folder"]);
    let steps = first["definition"]["steps"].as_array_mut().unwrap();
    steps.insert(0, ready);
    first
}

/// The site without « À préparer », and with « Contrôle » before the end.
fn second_version(ways: Value) -> Value {
    let mut second = site(ways);
    let steps = second["definition"]["steps"].as_array_mut().unwrap();
    steps[0]["transitions"][0]["to"] = "check".into();
    let check = step("check", "Contrôle", json!([button("Terminer", "closed")]));
    steps.insert(1, check);
    second
}

/// ACME at « En cours » in the first version, whose tickets are made, and the second one.
pub async fn behind(db: &Db, recette: &Client, ways: Value) -> String {
    recette.ok("POST", SUPPORT, first_version()).await;
    close(recette).await;
    let acme = acme(db, recette).await;
    assert_eq!(press(recette, &acme, 0).await.0, 204);
    settle(db).await;
    publish(recette, 1, &second_version(ways)).await;
    acme
}

#[sqlx::test(migrations = false)]
async fn a_record_goes_to_the_version_of_today(pool: PgPool) {
    let db = db(&pool).await;
    let recette = prepared(&db).await;
    let sales = json!(["accounts.write", "workflows.force"]);
    let sales = role(&recette, "Ventes", sales).await;
    let hugo = join_as(&recette, "hugo", &sales).await;
    let acme = behind(&db, &recette, by_button(all("closed"))).await;
    finish(&recette, &made(&recette, TICKETS).await[0]).await;
    settle(&db).await;

    // Never by itself, and only by an administrator.
    let one = only(&recette, &acme).await;
    assert_eq!((&one["version"], &one["moves_to"]), (&json!(1), &json!(2)));
    let his = only(&hugo, &acme).await;
    assert_eq!(his["moves_to"], Value::Null);
    let forbidden = refusal(403, "-", "missing_permission");
    assert_eq!(why(&go(&hugo, &his, 2, "running").await), forbidden);
    assert_eq!(why(&choices(&hugo, &his).await), forbidden);

    // The step with the same key is proposed.
    let (status, shown) = choices(&recette, &one).await;
    assert_eq!(status, 200);
    assert_eq!(
        (&shown["version"], &shown["proposed"]),
        (&json!(2), &json!("running"))
    );
    assert_eq!(shown["name"], "ACME");
    let steps: Vec<_> = shown["steps"].as_array().unwrap().iter().collect();
    let keys: Vec<_> = steps
        .iter()
        .map(|step| step["key"].as_str().unwrap())
        .collect();
    assert_eq!(keys, ["running", "check", "closed"]);
    let ends: Vec<_> = steps.iter().map(|step| step["is_end"] == true).collect();
    assert_eq!(ends, [false, false, true]);

    for reason in [None, Some(" ")] {
        let mut more = json!({ "version": 2, "to": "running" });
        if let Some(reason) = reason {
            more["reason"] = reason.into();
        }
        let refused = ask(&recette, &one, "move", more).await;
        assert_eq!(why(&refused), refusal(422, "reason", "required"));
    }
    let refused = go(&recette, &one, 2, "ready").await;
    assert_eq!(why(&refused), refusal(422, "to", "no_such_step"));

    assert_eq!(go(&recette, &one, 2, "running").await.0, 204);
    settle(&db).await;
    let moved = only(&recette, &acme).await;
    assert_eq!(moved["id"], one["id"]);
    assert_eq!(
        (&moved["version"], &moved["step"]),
        (&json!(2), &json!("running"))
    );
    assert_eq!(moved["moves_to"], Value::Null);
    // Nothing was done, neither on leaving nor on entering, and those that were there
    // still count.
    assert_eq!(
        names(&made(&recette, TICKETS).await),
        ["Livrer", "Brancher"]
    );
    assert_eq!(counted(&recette, &acme).await, (1, 2, false));

    // The step that is gone still tells its fields, as they were then.
    let gone = &moved["former"];
    assert_eq!(gone.as_array().unwrap().len(), 1);
    assert_eq!(
        (&gone[0]["key"], &gone[0]["version"]),
        (&json!("ready"), &json!(1))
    );
    assert_eq!(gone[0]["labels"]["fr"], "À préparer");
    assert_eq!(gone[0]["fields"], json!(["extended.folder"]));
    save(&recette, &acme, "prospect", Some("D-8")).await;
    let left = gone[0]["left_at"].as_str().unwrap().replace('+', "%2B");
    let then = format!("/accounts/{acme}?at={left}");
    let then = recette.ok("GET", &then, Value::Null).await;
    assert_eq!(then["extended"]["folder"], "D-7");

    // Both versions, the step, who and why.
    let history = told(&hugo, &format!("/accounts/{acme}")).await;
    assert_eq!(history[0].0, "moved");
    let last = &history[0].1;
    let by = json!({ "kind": "move", "reason": "Condition impossible", "from_version": 1,
                     "to_version": 2, "same_step": true });
    assert_eq!(last["by"], by);
    assert_eq!(
        (&last["from"]["fr"], &last["to"]["fr"]),
        (&json!("En cours"), &json!("En cours"))
    );
    let path = format!("/accounts/{acme}/history");
    let history = recette.ok("GET", &path, Value::Null).await;
    let event = history.as_array().unwrap().iter();
    let mut event = event.filter(|one| one["kind"] == "workflow_instance.moved");
    assert_eq!(event.next().unwrap()["actor_name"], "Claire");

    // It then goes on as the others.
    finish(&recette, &made(&recette, TICKETS).await[1]).await;
    assert_eq!(press(&recette, &acme, 0).await.0, 204);
    assert_eq!(at(&recette, &acme).await, "check");
    assert_eq!(
        names(&made(&recette, TICKETS).await),
        ["Livrer", "Brancher", "Review"]
    );
}

#[sqlx::test(migrations = false)]
async fn moving_to_an_end_finishes_the_workflow(pool: PgPool) {
    let db = db(&pool).await;
    let recette = prepared(&db).await;
    let acme = behind(&db, &recette, by_button(all("closed"))).await;
    let one = only(&recette, &acme).await;

    let path = format!("/accounts/{acme}");
    for (how, reason) in [("archive", "followed_archived"), ("restore", "-")] {
        let turned = recette
            .status("POST", &format!("{path}/{how}"), Value::Null)
            .await;
        assert!(turned < 300);
        settle(&db).await;
        if reason != "-" {
            let refused = go(&recette, &one, 2, "closed").await;
            assert_eq!(why(&refused), refusal(409, "-", reason));
            assert_eq!(only(&recette, &acme).await["moves_to"], Value::Null);
        }
    }

    assert_eq!(go(&recette, &one, 2, "closed").await.0, 204);
    settle(&db).await;
    let ended = only(&recette, &acme).await;
    assert_eq!(ended["step"], "closed");
    assert_eq!(ended["ended_at"], ended["entered_at"]);
    assert_eq!(
        names(&made(&recette, TICKETS).await),
        ["Livrer", "Brancher"]
    );
    let last = &told(&recette, &path).await[0].1;
    assert_eq!(last["by"]["same_step"], false);
    // It is over: there is nothing to move, nor to force.
    let refused = go(&recette, &ended, 2, "running").await;
    assert_eq!(why(&refused), refusal(409, "-", "step_changed"));
    let refused = force(&recette, &ended, 0).await;
    assert_eq!(why(&refused), refusal(409, "-", "step_changed"));
}

#[sqlx::test(migrations = false)]
async fn it_moves_once_and_only_to_what_was_shown(pool: PgPool) {
    let db = db(&pool).await;
    let recette = prepared(&db).await;
    let acme = behind(&db, &recette, by_button(all("closed"))).await;
    let one = only(&recette, &acme).await;

    // Another version came since it was shown.
    let mut third = second_version(by_button(all("closed")));
    third["definition"]["steps"][1]["labels"] = labels("Vérification");
    publish(&recette, 2, &third).await;
    let refused = go(&recette, &one, 2, "check").await;
    assert_eq!(why(&refused), refusal(409, "-", "newer_version"));
    assert_eq!(refused.1["error"]["version"], 3);
    assert_eq!(only(&recette, &acme).await["version"], 1);

    // Two people at the same time: the second one is told.
    let (a, b) = tokio::join!(
        go(&recette, &one, 3, "running"),
        go(&recette, &one, 3, "check")
    );
    let mut answers = [a.0.as_u16(), b.0.as_u16()];
    answers.sort();
    assert_eq!(answers, [204, 409]);
    let lost = if a.0 == 409 { a } else { b };
    assert_eq!(why(&lost), refusal(409, "-", "step_changed"));
    assert_eq!(
        kinds(&recette, &acme).await,
        ["moved", "advanced", "started"]
    );

    let now = only(&recette, &acme).await;
    let latest = refusal(409, "-", "latest_version");
    assert_eq!(why(&choices(&recette, &now).await), latest);
    assert_eq!(why(&go(&recette, &now, 3, "running").await), latest);

    // Without the workflow, there is nowhere to go.
    open(&recette).await;
    recette.ok("DELETE", SITE, Value::Null).await;
    close(&recette).await;
    assert_eq!(go(&recette, &now, 3, "running").await.0, 404);
}

#[sqlx::test(migrations = false)]
async fn a_step_that_goes_on_by_itself_does_after_a_move(pool: PgPool) {
    let db = db(&pool).await;
    let recette = prepared(&db).await;
    let first = behind(&db, &recette, by_itself(all("closed"))).await;

    // The tickets are not ready: it waits for them, as if it had always been there.
    let one = only(&recette, &first).await;
    let goes_on = async |one: &Value| choices(&recette, one).await.1["steps"][0]["goes_on"].clone();
    assert_eq!(goes_on(&one).await, false);
    assert_eq!(go(&recette, &one, 2, "running").await.0, 204);
    settle(&db).await;
    assert_eq!(at(&recette, &first).await, "running");
    for ticket in made(&recette, TICKETS).await {
        finish(&recette, &ticket).await;
    }
    settle(&db).await;
    assert_eq!(at(&recette, &first).await, "check");
    let expected = ["Livrer", "Brancher", "Review"];
    assert_eq!(names(&made(&recette, TICKETS).await), expected);

    // They are ready already, and the button of the former version was not pressed: who
    // moves it is told that it goes on, and it does, once.
    let mut back = first_version();
    back["definition"]["steps"][0]["labels"] = labels("À préparer encore");
    publish(&recette, 2, &back).await;
    let other = acme(&db, &recette).await;
    assert_eq!(press(&recette, &other, 0).await.0, 204);
    let tickets = made(&recette, TICKETS).await.split_off(3);
    assert_eq!(names(&tickets), ["Livrer", "Brancher"]);
    for ticket in &tickets {
        finish(&recette, ticket).await;
    }
    settle(&db).await;
    publish(&recette, 3, &second_version(by_itself(all("closed")))).await;
    let one = only(&recette, &other).await;
    assert_eq!(goes_on(&one).await, true);
    assert_eq!(go(&recette, &one, 4, "running").await.0, 204);
    assert_eq!(at(&recette, &other).await, "running");
    settle(&db).await;
    settle(&db).await;
    assert_eq!(at(&recette, &other).await, "check");
    let kinds = kinds(&recette, &other).await;
    assert_eq!(kinds, ["advanced", "moved", "advanced", "started"]);
    let tickets = made(&recette, TICKETS).await.split_off(3);
    assert_eq!(names(&tickets), expected);
}

#[sqlx::test(migrations = false)]
async fn what_happened_before_a_move_does_not_count_after_it(pool: PgPool) {
    let db = db(&pool).await;
    let recette = prepared(&db).await;
    let ways = json!([{ "event": "account.updated", "to": "check" }]);
    let acme = behind(&db, &recette, ways).await;
    // Not handled yet when the record moves.
    save(&recette, &acme, "customer", Some("D-7")).await;
    let one = only(&recette, &acme).await;
    assert_eq!(go(&recette, &one, 2, "running").await.0, 204);
    settle(&db).await;
    assert_eq!(at(&recette, &acme).await, "running");
    save(&recette, &acme, "prospect", Some("D-7")).await;
    settle(&db).await;
    assert_eq!(at(&recette, &acme).await, "check");
}

#[sqlx::test(migrations = false)]
async fn a_failure_of_the_former_version_goes_away(pool: PgPool) {
    let db = db(&pool).await;
    let recette = prepared(&db).await;
    let mut input = site(json!([{ "event": "account.updated", "to": "closed" }]));
    input["definition"]["steps"][0]["actions"] = json!([]);
    recette.ok("POST", SUPPORT, input.clone()).await;
    close(&recette).await;
    let acme = account(&recette, "ACME", None).await;
    settle(&db).await;
    save(&recette, &acme, "customer", None).await;
    settle(&db).await;
    let shown = followed(&recette, "account", &acme).await;
    assert_eq!(shown["failures"][0]["reason"]["reason"], "action_failed");
    input["definition"]["steps"][0]["exit_actions"] = json!([]);
    publish(&recette, 1, &input).await;
    let one = &shown["workflows"][0];
    assert_eq!(go(&recette, one, 2, "running").await.0, 204);
    let shown = followed(&recette, "account", &acme).await;
    assert_eq!(shown["failures"], json!([]));
}

#[sqlx::test(migrations = false)]
async fn each_version_tells_its_records(pool: PgPool) {
    let db = db(&pool).await;
    let recette = prepared(&db).await;
    // Hugo only sees his accounts, and Lea none.
    let sales = json!({ "name": "Ventes", "permissions": ["accounts.write"],
                        "scopes": { "accounts.read": "own" } });
    let sales = recette.ok("POST", "/roles", sales).await;
    let hugo = join_as(&recette, "hugo", &sales["id"]).await;
    let none = role(&recette, "Contacts", json!(["contacts.read"])).await;
    let lea = join_as(&recette, "lea", &none).await;
    let mut first = first_version();
    first["definition"]["steps"][1]["actions"] = json!([]);
    let made = recette.ok("POST", SUPPORT, first.clone()).await;
    let versions = format!("{WORKFLOWS}/versions/of/{}", id(&made));
    // Nothing followed it yet.
    let shown = recette.ok("GET", &versions, Value::Null).await;
    let expected = json!([{ "id": null, "version": 1, "is_current": true,
        "steps": [labels("À préparer"), labels("En cours"), labels("Clôturé")],
        "records": { "all": 0, "hidden": 0 } }]);
    assert_eq!(shown, expected);
    close(&recette).await;

    for rank in 0..51 {
        account(&recette, &format!("Compte {rank}"), None).await;
    }
    let me = hugo.get("/auth/me").await.1["user"]["id"].clone();
    let his = json!({ "name": "Brasserie du Quai", "status": "prospect",
                      "assigned_user_id": me });
    let his = id(&hugo.ok("POST", "/accounts", his).await).to_owned();
    settle(&db).await;
    publish(&recette, 1, &second_version(by_button(all("closed")))).await;
    account(&recette, "Nouveau", Some("D-7")).await;
    settle(&db).await;

    let shown = recette.ok("GET", &versions, Value::Null).await;
    let brief = |shown: &Value| -> Vec<(i64, bool, Value)> {
        let all = shown.as_array().unwrap().iter();
        let brief = all.map(|one| {
            let current = one["is_current"] == true;
            (
                one["version"].as_i64().unwrap(),
                current,
                one["records"].clone(),
            )
        });
        brief.collect()
    };
    let tally = |all: i64, hidden: i64| json!({ "all": all, "hidden": hidden });
    assert_eq!(
        brief(&shown),
        [(2, true, tally(1, 0)), (1, false, tally(52, 0))]
    );
    let theirs = hugo.ok("GET", &versions, Value::Null).await;
    assert_eq!(
        brief(&theirs),
        [(2, true, tally(1, 1)), (1, false, tally(52, 51))]
    );
    let theirs = lea.ok("GET", &versions, Value::Null).await;
    assert_eq!(
        brief(&theirs),
        [(2, true, Value::Null), (1, false, Value::Null)]
    );

    // The list only has those that the person sees.
    let list = format!("{WORKFLOWS}/versions/{}/records", id(&shown[1]));
    let seen = hugo.ok("GET", &list, Value::Null).await;
    assert_eq!(seen["records"].as_array().unwrap().len(), 1);
    assert_eq!(seen["records"][0]["id"], his);
    assert_eq!(seen["records"][0]["name"], "Brasserie du Quai");
    assert_eq!(seen["records"][0]["step"]["fr"], "À préparer");
    assert_eq!(seen["next"], Value::Null);
    assert_eq!(lea.status("GET", &list, Value::Null).await, 403);
    let page = recette.ok("GET", &list, Value::Null).await;
    assert_eq!(page["records"].as_array().unwrap().len(), 50);
    let next = format!("{list}?after={}", page["next"].as_str().unwrap());
    let page = recette.ok("GET", &next, Value::Null).await;
    let rest = page["records"].as_array().unwrap();
    assert_eq!((rest.len(), &page["next"]), (2, &Value::Null));

    // A record that moves counts in the other one. A version without any goes away.
    let one = only(&recette, &his).await;
    assert_eq!(go(&recette, &one, 2, "running").await.0, 204);
    let shown = recette.ok("GET", &versions, Value::Null).await;
    assert_eq!(
        brief(&shown),
        [(2, true, tally(2, 0)), (1, false, tally(51, 0))]
    );
    let nothing = format!("{WORKFLOWS}/versions/of/{his}");
    assert_eq!(recette.status("GET", &nothing, Value::Null).await, 404);
}

#[sqlx::test(migrations = false)]
async fn records_added_and_archived_count_the_same_after_a_move(pool: PgPool) {
    let db = db(&pool).await;
    let recette = prepared(&db).await;
    let acme = behind(&db, &recette, by_button(all("closed"))).await;
    let added = json!({ "name": "Rappeler", "assigned_user_id": null,
                        "extended": { "folder": "D-1" } });
    let added = recette.ok("POST", TICKETS, added).await;
    let one = only(&recette, &acme).await;
    let path = format!("{WORKFLOWS}/instances/{}/records", id(&one));
    let body = json!({ "object": TICKET, "id": added["id"] });
    recette.ok("POST", &path, body).await;
    turn(&recette, &made(&recette, TICKETS).await[0], "archive").await;
    assert_eq!(counted(&recette, &acme).await, (0, 2, false));
    assert_eq!(go(&recette, &one, 2, "running").await.0, 204);
    assert_eq!(counted(&recette, &acme).await, (0, 2, false));
}
