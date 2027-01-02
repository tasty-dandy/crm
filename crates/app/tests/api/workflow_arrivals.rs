//! An event that comes from elsewhere has a record advance: the one that it leads to by a
//! link, or the one that has the value that it gives.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::business_events::{Place, SEND, fields};
use crate::common::{Client, inside};
use crate::modules::{refusal, why};
use crate::objects::{close, field, id};
use crate::workflow_actions::{
    SUPPORT, TICKET, TICKETS, at, followed, labels, passages, press, step,
};
use crate::workflow_origins::{EVENT, MAIN, ON_EVENT, contact, send, support};

const TO_ACCOUNT: &str = "record.extended.account";
const MADE: &str = "m_support:ticket.created";

/// « Suivi », that accounts follow from their creation.
fn follow_up(ways: Value) -> Value {
    json!({ "key": "follow_up", "labels": labels("Suivi"), "object": "account",
        "definition": { "starts": [{ "event": "account.created" }], "steps": [
            step("waiting", "En attente", ways),
            step("running", "En cours", json!([
                { "button": { "labels": labels("Attendre") }, "to": "waiting" },
            ])),
            step("urgent", "Urgent", json!([])),
        ] } })
}

/// A way out by an event, and another one for the last step to be reached.
fn by(way: Value) -> Value {
    json!([way, { "button": { "labels": labels("Presser") }, "to": "urgent" }])
}

async fn ticket(client: &Client, name: &str, account: Option<&str>) -> String {
    let ticket = json!({ "name": name, "extended": { "account": account } });
    id(&client.ok("POST", TICKETS, ticket).await).to_owned()
}

/// Why no record advanced, each time that a history tells it, the last one first.
async fn stayed(client: &Client, record: &str) -> Vec<Value> {
    let path = format!("{record}/history");
    let history = client.ok("GET", &path, Value::Null).await;
    let events = history.as_array().unwrap().iter();
    let events = events.filter(|event| event["kind"] == "workflow_refusal.stayed");
    let told = events.map(|event| {
        let mut changes = event["changes"].as_array().unwrap().iter();
        let row = changes.find(|one| !one["after"].is_null()).unwrap();
        assert_eq!(row["after"]["labels"]["fr"], "Suivi");
        row["after"]["why"].clone()
    });
    told.collect()
}

async fn account(place: &Place, name: &str) -> String {
    let made = place.recette.create(name, None).await;
    place.settle().await;
    made
}

#[sqlx::test(migrations = false)]
async fn a_linked_record_has_it_advance(pool: PgPool) {
    let (place, _) = support(&pool).await;
    let recette = &place.recette;
    let way = json!({ "event": MADE, "follows": { TICKET: TO_ACCOUNT }, "to": "running" });
    recette.ok("POST", SUPPORT, follow_up(by(way))).await;
    close(recette).await;
    let (acme, other) = (account(&place, "ACME").await, account(&place, "Quai").await);

    let first = ticket(recette, "Panne", Some(&acme)).await;
    place.settle().await;
    assert_eq!(at(recette, &acme).await, "running");
    assert_eq!(at(recette, &other).await, "waiting");
    let path = format!("/accounts/{acme}");
    let (kind, last, _) = passages(recette, &path).await.remove(0);
    assert_eq!(kind, "advanced");
    assert_eq!(last["by"]["object"]["fr"], "Ticket");
    assert_eq!(last["by"]["record"]["id"], first);
    assert_eq!(last["by"]["record"]["object"], TICKET);

    // The same event at a step that does not wait for it does nothing, and says nothing.
    let again = ticket(recette, "Encore", Some(&acme)).await;
    place.settle().await;
    assert_eq!(at(recette, &acme).await, "running");
    assert_eq!(passages(recette, &path).await.len(), 2);
    let again = format!("{TICKETS}/{again}");
    assert_eq!(stayed(recette, &again).await, [] as [Value; 0]);

    // Back there, it waits for the next one: the former ones are over.
    assert_eq!(press(recette, &acme, 0).await.0, 204);
    place.settle().await;
    assert_eq!(at(recette, &acme).await, "waiting");

    // No account, then one that is archived.
    let alone = ticket(recette, "Seul", None).await;
    let late = ticket(recette, "Tard", Some(&acme)).await;
    let archive = format!("/accounts/{acme}/archive");
    recette.ok("POST", &archive, Value::Null).await;
    place.settle().await;
    assert_eq!(at(recette, &acme).await, "waiting");
    let link = labels("Compte");
    for (one, reason) in [(alone, "no_linked"), (late, "archived")] {
        let told = stayed(recette, &format!("{TICKETS}/{one}")).await;
        assert_eq!(told, [json!({ "reason": reason, "link": link })]);
    }
}

#[sqlx::test(migrations = false)]
async fn a_change_and_a_guard_look_at_where_the_event_comes_from(pool: PgPool) {
    let (place, _) = support(&pool).await;
    let recette = &place.recette;
    let is = json!({ "type": "field", "field": "name", "is": "is", "value": "Urgent" });
    let guard = json!({ "labels": labels("Ticket urgent"), "key": "pressing", "object": TICKET,
        "definition": { "matching": "all", "conditions": [is] } });
    recette.ok("POST", "/guards", guard).await;
    let case = |more: Value, to: &str| {
        let mut case = json!({ "event": "m_support:ticket.updated", "to": to,
            "follows": { TICKET: TO_ACCOUNT }, "change": { "field": "extended.day" } });
        for (key, value) in more.as_object().unwrap() {
            case[key] = value.clone();
        }
        case
    };
    let cases = json!([
        case(
            json!({ "guard": "pressing", "otherwise": labels("Pas encore.") }),
            "urgent"
        ),
        case(json!({}), "running"),
    ]);
    recette.ok("POST", SUPPORT, follow_up(cases)).await;
    close(recette).await;
    let (acme, quai) = (account(&place, "ACME").await, account(&place, "Quai").await);

    // Nobody knows what the next ticket will be: nothing is told as missing.
    let shown = followed(recette, "account", &acme).await;
    assert_eq!(shown["workflows"][0]["waits_for"], json!([]));

    let save = async |one: &str, name: &str, account: &str, day: Option<&str>| {
        let path = format!("{TICKETS}/{one}");
        let before = recette.ok("GET", &path, Value::Null).await;
        let record = json!({ "name": name, "extended": { "account": account, "day": day } });
        let body = json!({ "version": before["version"], "record": record });
        recette.ok("PUT", &path, body).await;
        place.settle().await;
    };
    let hers = ticket(recette, "Urgent", Some(&acme)).await;
    let his = ticket(recette, "Simple", Some(&quai)).await;
    place.settle().await;
    save(&his, "Plus simple", &quai, None).await;
    assert_eq!(at(recette, &quai).await, "waiting");
    save(&his, "Plus simple", &quai, Some("2027-02-01")).await;
    assert_eq!(at(recette, &quai).await, "running");
    save(&hers, "Urgent", &acme, Some("2027-02-01")).await;
    assert_eq!(at(recette, &acme).await, "urgent");
}

#[sqlx::test(migrations = false)]
async fn an_event_of_the_company_advances_what_its_sender_leads_to(pool: PgPool) {
    let (place, _) = support(&pool).await;
    let recette = &place.recette;
    let above = json!({ "type": "field", "field": "extended.wished_date", "is": "above",
                        "value": "2028-01-01" });
    let guard = json!({ "labels": labels("Tard"), "key": "late", "object": ON_EVENT,
        "definition": { "matching": "all", "conditions": [above] } });
    recette.ok("POST", "/guards", guard).await;
    let on = "definition.steps[0].transitions[0].follows.contact";
    for (link, reason) in [
        ("record.accounts", "follows_several"),
        ("record", "follows_another"),
        ("", "required"),
    ] {
        let way = json!({ "event": EVENT, "follows": { "contact": link }, "to": "running" });
        let answer = recette.send("POST", SUPPORT, follow_up(by(way))).await;
        assert_eq!(why(&answer), refusal(422, on, reason), "{link}");
    }
    let case = |guard: Value, to: &str| json!({ "event": EVENT, "follows": { "contact": MAIN }, "guard": guard, "to": to });
    let cases = json!([case(json!("late"), "urgent"), case(Value::Null, "running")]);
    recette.ok("POST", SUPPORT, follow_up(cases)).await;
    close(recette).await;
    let acme = account(&place, "ACME").await;
    let claire = contact(recette, "Claire", "Morvan", Some(&acme)).await;
    let paul = contact(recette, "Paul", "Riou", None).await;

    send(recette, Some(("contact", &paul))).await;
    send(recette, None).await;
    place.settle().await;
    assert_eq!(at(recette, &acme).await, "waiting");
    let told = stayed(recette, &format!("/contacts/{paul}")).await;
    let link = labels("Compte principal");
    assert_eq!(told, [json!({ "reason": "no_linked", "link": link })]);
    send(recette, Some(("contact", &claire))).await;
    place.settle().await;
    assert_eq!(at(recette, &acme).await, "running");

    // Sent from the account itself, nothing has to be set. What it says chooses the case.
    assert_eq!(press(recette, &acme, 0).await.0, 204);
    let input = json!({ "event": "installation.installation_requested", "object": "account", "record": acme,
                        "values": { "wished_date": "2029-01-01" } });
    recette.ok("POST", SEND, input).await;
    place.settle().await;
    assert_eq!(at(recette, &acme).await, "urgent");
}

#[sqlx::test(migrations = false)]
async fn a_value_finds_the_only_record_that_has_it(pool: PgPool) {
    let (place, event) = support(&pool).await;
    let recette = &place.recette;
    let number = field("number", "Numéro", "text");
    recette.ok("POST", &fields(&event), number).await;
    let way = |field: &str, to: &str| {
        let matches = json!({ "field": field, "to": to });
        by(json!({ "event": EVENT, "matches": matches, "to": "running" }))
    };
    let on = "definition.steps[0].transitions[0].matches";
    for (field, to, place, reason) in [
        ("", "name", "field", "required"),
        ("extended.nothing", "name", "field", "unknown_field"),
        ("extended.number", "nothing", "to", "unknown_field"),
        // Two accounts can have the same name.
        ("extended.number", "name", "to", "not_single"),
    ] {
        let answer = recette
            .send("POST", SUPPORT, follow_up(way(field, to)))
            .await;
        let expected = refusal(422, &format!("{on}.{place}"), reason);
        assert_eq!(why(&answer), expected, "{field} {to}");
    }
    let single = "/workflows/single/account";
    let none = recette.ok("GET", single, Value::Null).await;
    assert_eq!(none, json!([]));

    let database = inside(&pool, "Recette").await;
    sqlx::query("CREATE UNIQUE INDEX ON accounts.accounts (name)")
        .execute(&database)
        .await
        .unwrap();
    let all = recette.ok("GET", single, Value::Null).await;
    assert_eq!(all[0]["key"], "name");
    let input = follow_up(way("extended.number", "name"));
    recette.ok("POST", SUPPORT, input).await;
    close(recette).await;
    let (acme, quai) = (
        account(&place, "T-1042").await,
        account(&place, "T-1043").await,
    );

    let say = async |number: Option<&str>, from: Option<&str>| {
        let mut input = json!({ "event": "installation.installation_requested",
            "values": { "wished_date": "2027-03-01", "number": number } });
        if let Some(from) = from {
            (input["object"], input["record"]) = (json!("contact"), json!(from));
        }
        recette.ok("POST", SEND, input).await;
        place.settle().await;
    };
    let claire = contact(recette, "Claire", "Morvan", None).await;
    say(Some("T-9"), Some(&claire)).await;
    say(None, Some(&claire)).await;
    let told = stayed(recette, &format!("/contacts/{claire}")).await;
    assert_eq!(told.len(), 2);
    assert!(told.iter().all(|one| one["reason"] == "no_match"));
    // It comes from no record: another software sends it.
    say(Some("T-1042"), None).await;
    assert_eq!(at(recette, &acme).await, "running");
    assert_eq!(at(recette, &quai).await, "waiting");
}

#[sqlx::test(migrations = false)]
async fn a_field_that_leads_there_stays(pool: PgPool) {
    let (place, _) = support(&pool).await;
    let recette = &place.recette;
    let way = json!({ "event": MADE, "follows": { TICKET: TO_ACCOUNT }, "to": "running" });
    recette.ok("POST", SUPPORT, follow_up(by(way))).await;
    let all = recette.ok("GET", "/schemas", Value::Null).await;
    let mut all = all.as_array().unwrap().iter();
    let tickets = all.find(|one| one["target"] == "m_support.ticket").unwrap();
    let mut known = tickets["fields"].as_array().unwrap().iter();
    let link = known.find(|one| one["key"] == "account").unwrap();
    let path = format!("/schemas/{}/fields/{}", id(tickets), id(link));
    let answer = recette.send("DELETE", &path, Value::Null).await;
    assert_eq!(why(&answer).2, "setting_used", "{}", answer.1);
}
