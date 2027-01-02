//! A step that waits for the records of its workflow: those that it made, and those that
//! people added there.

use crm_kernel::Db;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::backups::join_as;
use crate::common::{Client, db, inside};
use crate::modules::{refusal, why};
use crate::objects::{close, field, id, schema_of};
use crate::workflow_actions::{
    DELIVERIES, DELIVERY, SUPPORT, TICKET, TICKETS, WORKFLOWS, account, at, button, copy, create,
    detail, followed, labels, made, names, press, ready, save, settle, step,
};

/// A guard on the tickets, met when this field compares so.
async fn guard(client: &Client, name: &str, object: &str, field: &str, is: &str, value: Value) {
    let condition = json!({ "type": "field", "field": field, "is": is, "value": value });
    let guard = json!({ "labels": { "fr": name, "en": name }, "object": object,
        "key": name.to_lowercase(),
        "definition": { "matching": "all", "conditions": [condition] } });
    client.ok("POST", "/guards", guard).await;
}

/// With what tells that a ticket is closed, and how much it costs.
pub async fn prepared(db: &Db) -> Client {
    let (_, recette) = ready(db).await;
    let tickets = schema_of(&recette, "m_support.ticket").await;
    for input in [
        field("closed", "Clôturé", "boolean"),
        field("cost", "Coût", "number"),
    ] {
        recette.ok("POST", &tickets, input).await;
    }
    let is_closed = "extended.closed";
    guard(&recette, "Closed", TICKET, is_closed, "is", json!(true)).await;
    let gravity = "extended.gravity";
    guard(&recette, "Grave", TICKET, gravity, "above", json!(3)).await;
    recette
}

pub fn all(guard: &str) -> Value {
    json!({ "object": TICKET, "count": { "quantity": "all", "guard": guard } })
}

fn total(is: &str, value: f64) -> Value {
    json!({ "object": TICKET, "total": { "field": "extended.cost", "is": is, "value": value } })
}

fn ticket(key: &str) -> Value {
    let folder = json!({ "extended.folder": copy("record.extended.folder") });
    create(key, TICKET, key, folder)
}

/// Goes from « En cours », where so many tickets are made, to « Clôturé ».
pub fn installation(key: &str, count: usize, ways: Value) -> Value {
    let mut running = step("running", "En cours", ways);
    let tickets = ["Livrer", "Brancher", "Former"].into_iter().take(count);
    let tickets = tickets.enumerate().map(|(rank, name)| {
        let mut ticket = ticket(&format!("ticket_{rank}"));
        ticket["values"]["name"]["value"] = name.into();
        ticket
    });
    running["actions"] = tickets.collect();
    json!({ "key": key, "labels": labels(key), "object": "account", "definition": {
        "starts": [{ "event": "account.created" }],
        "steps": [running, step("closed", "Clôturé", json!([]))],
    } })
}

pub fn by_button(records: Value) -> Value {
    let mut way = button("Clôturer", "closed");
    way["records"] = records;
    json!([way])
}

pub fn by_itself(records: Value) -> Value {
    json!([{ "records": records, "to": "closed" }])
}

/// ACME, once it has started.
pub async fn acme(db: &Db, client: &Client) -> String {
    let acme = account(client, "ACME", Some("D-7")).await;
    settle(db).await;
    acme
}

async fn change(client: &Client, ticket: &Value, values: Value) {
    let before = detail(client, TICKETS, ticket).await;
    let mut extended = before["extended"].clone();
    for (key, value) in values.as_object().unwrap() {
        extended[key] = value.clone();
    }
    let record = json!({ "name": before["name"], "extended": extended,
                         "assigned_user_id": before["assigned_user_id"] });
    let body = json!({ "version": before["version"], "record": record });
    let path = format!("{TICKETS}/{}", id(ticket));
    client.ok("PUT", &path, body).await;
}

pub async fn finish(client: &Client, ticket: &Value) {
    change(client, ticket, json!({ "closed": true })).await;
}

pub async fn turn(client: &Client, ticket: &Value, how: &str) {
    let path = format!("{TICKETS}/{}/{how}", id(ticket));
    let status = client.status("POST", &path, Value::Null).await;
    assert!(status < 300, "{how}: {status}");
}

/// What the only way out of the step expects.
async fn expected(client: &Client, account: &str) -> Value {
    let shown = followed(client, "account", account).await;
    shown["workflows"][0]["records"][0].clone()
}

/// « 2 sur 3 », and whether it is enough.
pub async fn counted(client: &Client, account: &str) -> (i64, i64, bool) {
    let one = expected(client, account).await;
    let number = |key: &str| one[key].as_i64().unwrap();
    (
        number("met"),
        number("all"),
        one["is_met"].as_bool().unwrap(),
    )
}

/// Those that are not as expected.
async fn left(client: &Client, account: &str) -> Vec<String> {
    let one = expected(client, account).await;
    let records = one["records"].as_array().unwrap().iter();
    let left = records.filter(|one| one["met"] == false);
    left.map(|one| one["name"].as_str().unwrap().to_owned())
        .collect()
}

async fn new_ticket(client: &Client, name: &str) -> Value {
    let ticket = json!({ "name": name, "assigned_user_id": null,
                         "extended": { "folder": "D-1" } });
    client.ok("POST", TICKETS, ticket).await
}

/// Adds a record to those of the first workflow of an account.
async fn add(
    client: &Client,
    account: &str,
    object: &str,
    record: &str,
) -> (axum::http::StatusCode, Value) {
    let shown = followed(client, "account", account).await;
    let path = format!(
        "{WORKFLOWS}/instances/{}/records",
        id(&shown["workflows"][0])
    );
    let body = json!({ "object": object, "id": record });
    client.send("POST", &path, body).await
}

/// The kinds of events of the workflows in a history, with what the instance had then.
pub async fn told(client: &Client, path: &str) -> Vec<(String, Value)> {
    let path = format!("{path}/history");
    let history = client.ok("GET", &path, Value::Null).await;
    let events = history.as_array().unwrap().iter();
    let events = events.filter_map(|event| {
        let kind = event["kind"].as_str()?.strip_prefix("workflow_instance.")?;
        let last = event["changes"][0]["after"]["last"].clone();
        Some((kind.to_owned(), last))
    });
    events.collect()
}

#[sqlx::test(migrations = false)]
async fn a_button_waits_until_all_are_closed(pool: PgPool) {
    let db = db(&pool).await;
    let recette = prepared(&db).await;
    let ways = by_button(all("closed"));
    recette
        .ok("POST", SUPPORT, installation("site", 3, ways))
        .await;
    close(&recette).await;
    let acme = acme(&db, &recette).await;
    let tickets = made(&recette, TICKETS).await;
    assert_eq!(counted(&recette, &acme).await, (0, 3, false));
    finish(&recette, &tickets[0]).await;
    finish(&recette, &tickets[2]).await;
    // 2 out of 3, and the button does nothing.
    assert_eq!(counted(&recette, &acme).await, (2, 3, false));
    assert_eq!(left(&recette, &acme).await, ["Brancher"]);
    let shown = followed(&recette, "account", &acme).await;
    let one = &shown["workflows"][0];
    assert_eq!(one["buttons"][0]["met"], false);
    // What is left comes first.
    assert_eq!(one["records"][0]["records"][0]["name"], "Brancher");
    assert_eq!(one["records"][0]["expected"]["guard"]["fr"], "Closed");
    assert_eq!(one["records"][0]["one"]["fr"], "Ticket");
    assert_eq!(one["records"][0]["hidden"], 0);
    let refused = press(&recette, &acme, 0).await;
    assert_eq!(why(&refused), refusal(409, "-", "condition_unmet"));

    // Once archived it does not count, then does again.
    turn(&recette, &tickets[1], "archive").await;
    assert_eq!(counted(&recette, &acme).await, (2, 2, true));
    turn(&recette, &tickets[1], "restore").await;
    assert_eq!(counted(&recette, &acme).await, (2, 3, false));

    finish(&recette, &tickets[1]).await;
    let shown = followed(&recette, "account", &acme).await;
    assert_eq!(shown["workflows"][0]["buttons"][0]["met"], true);
    // Nothing happens before it is pressed.
    settle(&db).await;
    assert_eq!(at(&recette, &acme).await, "running");
    assert_eq!(press(&recette, &acme, 0).await.0, 204);
    assert_eq!(at(&recette, &acme).await, "closed");
}

#[sqlx::test(migrations = false)]
async fn a_record_added_by_hand_counts_like_the_others(pool: PgPool) {
    let db = db(&pool).await;
    let recette = prepared(&db).await;
    let ways = by_button(all("closed"));
    recette
        .ok("POST", SUPPORT, installation("site", 3, ways))
        .await;
    // Hugo changes the accounts, and sees no ticket. Lea only reads.
    let role = |name: &str, permissions: Value| json!({ "name": name, "permissions": permissions });
    let sales = role("Ventes", json!(["accounts.write"]));
    let sales = recette.ok("POST", "/roles", sales).await;
    let hugo = join_as(&recette, "hugo", &sales["id"]).await;
    let reads = json!(["accounts.read", "m_support:ticket.write"]);
    let reads = recette.ok("POST", "/roles", role("Lecture", reads)).await;
    let lea = join_as(&recette, "lea", &reads["id"]).await;
    close(&recette).await;
    let acme = acme(&db, &recette).await;
    for ticket in made(&recette, TICKETS).await {
        finish(&recette, &ticket).await;
    }
    assert_eq!(counted(&recette, &acme).await, (3, 3, true));
    assert!(expected(&recette, &acme).await["add"]["off"].is_null());
    assert!(expected(&recette, &acme).await["add"].is_object());
    assert_eq!(expected(&hugo, &acme).await["add"], Value::Null);
    assert_eq!(expected(&lea, &acme).await["add"], Value::Null);

    let fourth = new_ticket(&recette, "Rappeler").await;
    let status = |answer: (axum::http::StatusCode, Value)| answer.0.as_u16();
    assert_eq!(status(add(&hugo, &acme, TICKET, id(&fourth)).await), 403);
    assert_eq!(status(add(&lea, &acme, TICKET, id(&fourth)).await), 403);
    assert_eq!(counted(&recette, &acme).await, (3, 3, true));
    assert_eq!(status(add(&recette, &acme, TICKET, id(&fourth)).await), 204);
    // Only once.
    assert_eq!(status(add(&recette, &acme, TICKET, id(&fourth)).await), 204);
    assert_eq!(counted(&recette, &acme).await, (3, 4, false));
    assert_eq!(left(&recette, &acme).await, ["Rappeler"]);

    // Both histories tell it, once, and who did it is the person.
    let history = told(&recette, &format!("/accounts/{acme}")).await;
    let kinds: Vec<_> = history.iter().map(|(kind, _)| kind.as_str()).collect();
    assert_eq!(kinds, ["record_added", "started"]);
    let last = &history[0].1;
    assert_eq!(last["made"][0]["id"], fourth["id"]);
    assert_eq!(last["to"]["fr"], "En cours");
    let history = told(&recette, &format!("{TICKETS}/{}", id(&fourth))).await;
    assert_eq!(history.len(), 1);

    // Nothing else is expected there.
    let nowhere = add(&recette, &acme, TICKET, &acme).await;
    assert_eq!(status(nowhere), 404);
    let account = add(&recette, &acme, "account", &acme).await;
    assert_eq!(why(&account), refusal(422, "object", "record_not_counted"));
    finish(&recette, &fourth).await;
    assert_eq!(press(&recette, &acme, 0).await.0, 204);
    let late = add(&recette, &acme, TICKET, id(&fourth)).await;
    assert_eq!(why(&late), refusal(409, "-", "step_changed"));
}

#[sqlx::test(migrations = false)]
async fn it_goes_on_by_itself_once_the_last_one_is_closed(pool: PgPool) {
    let db = db(&pool).await;
    let recette = prepared(&db).await;
    let mut ways = by_itself(all("closed"));
    ways[0]["guard"] = "client".into();
    recette
        .ok("POST", SUPPORT, installation("site", 2, ways))
        .await;
    close(&recette).await;
    let first = acme(&db, &recette).await;
    let tickets = made(&recette, TICKETS).await;
    for ticket in &tickets {
        assert_eq!(at(&recette, &first).await, "running");
        finish(&recette, ticket).await;
        settle(&db).await;
    }
    // The account has a condition too: it goes on once it changes.
    assert_eq!(counted(&recette, &first).await, (2, 2, true));
    assert_eq!(at(&recette, &first).await, "running");
    save(&recette, &first, "customer", Some("D-7")).await;
    settle(&db).await;
    assert_eq!(at(&recette, &first).await, "closed");
    let history = told(&recette, &format!("/accounts/{first}")).await;
    let kinds: Vec<_> = history.iter().map(|(kind, _)| kind.as_str()).collect();
    assert_eq!(kinds, ["advanced", "started"]);
    let by = json!({ "kind": "records",
        "object": history[0].1["by"]["object"].clone() });
    assert_eq!(history[0].1["by"], by);
    assert_eq!(by["object"]["fr"], "Ticket");

    // The last one is archived instead: nothing holds it back any more. An archived
    // account waits until it is restored.
    let other = acme_as_customer(&db, &recette).await;
    let tickets = made(&recette, TICKETS).await.split_off(2);
    finish(&recette, &tickets[0]).await;
    settle(&db).await;
    assert_eq!(at(&recette, &other).await, "running");
    let archive = |how: &str| format!("/accounts/{other}/{how}");
    recette
        .status("POST", &archive("archive"), Value::Null)
        .await;
    turn(&recette, &tickets[1], "archive").await;
    settle(&db).await;
    assert_eq!(at(&recette, &other).await, "running");
    recette
        .status("POST", &archive("restore"), Value::Null)
        .await;
    settle(&db).await;
    assert_eq!(at(&recette, &other).await, "closed");
}

async fn acme_as_customer(db: &Db, client: &Client) -> String {
    let acme = acme(db, client).await;
    save(client, &acme, "customer", Some("D-7")).await;
    settle(db).await;
    acme
}

#[sqlx::test(migrations = false)]
async fn two_closed_at_the_same_time_have_it_go_on_once(pool: PgPool) {
    let db = db(&pool).await;
    let recette = prepared(&db).await;
    let mut input = installation("site", 2, by_itself(all("closed")));
    input["definition"]["steps"][1]["actions"] = json!([ticket("thanks")]);
    recette.ok("POST", SUPPORT, input).await;
    close(&recette).await;
    for round in 1..=4 {
        let acme = acme(&db, &recette).await;
        let all = made(&recette, TICKETS).await;
        let [.., first, second] = &all[..] else {
            panic!("no ticket")
        };
        tokio::join!(finish(&recette, first), finish(&recette, second));
        tokio::join!(settle(&db), settle(&db), settle(&db));
        settle(&db).await;
        assert_eq!(at(&recette, &acme).await, "closed");
        // What is done on entering is done once.
        assert_eq!(made(&recette, TICKETS).await.len(), 3 * round);
    }
}

#[sqlx::test(migrations = false)]
async fn all_of_nothing_is_not_enough(pool: PgPool) {
    let db = db(&pool).await;
    let recette = prepared(&db).await;
    recette
        .ok(
            "POST",
            SUPPORT,
            installation("some", 0, by_itself(all("closed"))),
        )
        .await;
    let mut none = all("closed");
    none["count"]["quantity"] = "none".into();
    recette
        .ok("POST", SUPPORT, installation("none", 0, by_itself(none)))
        .await;
    // Two grave ones, whatever the others.
    let mut two = all("closed");
    two["count"] = json!({ "quantity": "at_least", "least": 1, "guard": "closed" });
    two["filter"] = "grave".into();
    recette
        .ok("POST", SUPPORT, installation("one", 2, by_itself(two)))
        .await;
    close(&recette).await;
    let acme = acme(&db, &recette).await;
    let steps = async || {
        let shown = followed(&recette, "account", &acme).await;
        let mut all: Vec<_> = shown["workflows"].as_array().unwrap().clone();
        all.sort_by_key(|one| one["labels"]["fr"].to_string());
        all.iter()
            .map(|one| one["step"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    // « none », « one », « some ».
    assert_eq!(steps().await, ["closed", "running", "running"]);
    let shown = followed(&recette, "account", &acme).await;
    let some = shown["workflows"].as_array().unwrap().iter();
    let some = some.filter(|one| one["labels"]["fr"] == "some");
    let some = some.map(|one| &one["records"][0]).next().unwrap();
    assert_eq!((&some["all"], &some["is_met"]), (&json!(0), &json!(false)));

    let tickets = made(&recette, TICKETS).await;
    finish(&recette, &tickets[0]).await;
    settle(&db).await;
    assert_eq!(steps().await[1], "running", "it is not a grave one");
    change(&recette, &tickets[0], json!({ "gravity": 4 })).await;
    settle(&db).await;
    assert_eq!(steps().await, ["closed", "closed", "running"]);
}

#[sqlx::test(migrations = false)]
async fn one_that_is_not_seen_counts_without_its_name(pool: PgPool) {
    let db = db(&pool).await;
    let recette = prepared(&db).await;
    let mut records = all("closed");
    records["total"] = total("at_least", 100.0)["total"].clone();
    recette
        .ok("POST", SUPPORT, installation("site", 3, by_button(records)))
        .await;
    let role = |name: &str, permissions: Value, scopes: Value| json!({ "name": name, "permissions": permissions, "scopes": scopes });
    // Hugo sees no ticket, and Lea only hers.
    let sales = role("Ventes", json!(["accounts.write"]), json!({}));
    let sales = recette.ok("POST", "/roles", sales).await;
    let hugo = join_as(&recette, "hugo", &sales["id"]).await;
    let permissions = json!(["accounts.write", "m_support:ticket.write"]);
    let scopes = json!({ "m_support:ticket.read": "own" });
    let hers = role("Support", permissions, scopes);
    let hers = recette.ok("POST", "/roles", hers).await;
    let lea = join_as(&recette, "lea", &hers["id"]).await;
    let me = lea.ok("GET", "/auth/me", Value::Null).await;
    let me = me["user"]["id"].clone();
    close(&recette).await;
    let acme = acme(&db, &recette).await;
    let tickets = made(&recette, TICKETS).await;
    let before = detail(&recette, TICKETS, &tickets[0]).await;
    let record = json!({ "name": before["name"], "assigned_user_id": me,
        "extended": { "folder": "D-7", "cost": 100, "closed": true } });
    let body = json!({ "version": before["version"], "record": record });
    let path = format!("{TICKETS}/{}", id(&tickets[0]));
    recette.ok("PUT", &path, body).await;

    let all = expected(&recette, &acme).await;
    assert_eq!(all["total"]["sum"], 100.0);
    assert_eq!(all["records"].as_array().unwrap().len(), 3);
    for (client, seen, hidden) in [(&hugo, 0, 3), (&lea, 1, 2)] {
        let one = expected(client, &acme).await;
        assert_eq!((&one["met"], &one["all"]), (&json!(1), &json!(3)));
        assert_eq!(one["records"].as_array().unwrap().len(), seen);
        assert_eq!(one["hidden"], hidden);
        // It would tell what the others are like.
        assert_eq!(one["total"]["sum"], Value::Null);
        assert_eq!(one["total"]["is_met"], true);
        let text = one.to_string();
        assert!(!text.contains("Brancher"), "{text}");
    }
    // The button works for whoever does not see them.
    for ticket in &tickets[1..] {
        finish(&recette, ticket).await;
    }
    assert_eq!(press(&hugo, &acme, 0).await.0, 204);
}

#[sqlx::test(migrations = false)]
async fn a_total_is_compared(pool: PgPool) {
    let db = db(&pool).await;
    let recette = prepared(&db).await;
    let ways = by_itself(total("at_least", 1000.1));
    recette
        .ok("POST", SUPPORT, installation("site", 3, ways))
        .await;
    close(&recette).await;
    let acme = acme(&db, &recette).await;
    let sum = async || expected(&recette, &acme).await["total"].clone();
    assert_eq!(sum().await["sum"], 0.0);
    let tickets = made(&recette, TICKETS).await;
    change(&recette, &tickets[0], json!({ "cost": 600.1 })).await;
    change(&recette, &tickets[1], json!({ "cost": 400 })).await;
    // One is empty: it adds nothing. The others are enough, but one goes away.
    turn(&recette, &tickets[1], "archive").await;
    settle(&db).await;
    let shown = sum().await;
    assert_eq!(
        (&shown["sum"], &shown["is_met"]),
        (&json!(600.1), &json!(false))
    );
    assert_eq!(shown["field"]["fr"], "Coût");
    assert_eq!(expected(&recette, &acme).await["expected"], Value::Null);
    assert_eq!(at(&recette, &acme).await, "running");
    turn(&recette, &tickets[1], "restore").await;
    settle(&db).await;
    assert_eq!(at(&recette, &acme).await, "closed");
}

#[sqlx::test(migrations = false)]
async fn one_that_goes_round_by_itself_is_stopped(pool: PgPool) {
    let db = db(&pool).await;
    let recette = prepared(&db).await;
    let mut none = all("closed");
    none["count"]["quantity"] = "none".into();
    let mut input = installation("site", 0, by_itself(none.clone()));
    input["definition"]["steps"][1]["transitions"] = json!([{ "records": none, "to": "running" }]);
    recette.ok("POST", SUPPORT, input).await;
    close(&recette).await;
    let acme = acme(&db, &recette).await;
    let shown = followed(&recette, "account", &acme).await;
    let failure = &shown["failures"][0];
    assert_eq!(failure["reason"]["reason"], "workflow_loop");
    assert_eq!(failure["by"]["kind"], "records");
    let count = told(&recette, &format!("/accounts/{acme}")).await.len();
    settle(&db).await;
    let after = told(&recette, &format!("/accounts/{acme}")).await.len();
    assert_eq!(count, after);
    // Someone who wants one more round has it.
    let step = at(&recette, &acme).await;
    let retry = format!("{WORKFLOWS}/failures/{}/retry", id(failure));
    recette.ok("POST", &retry, Value::Null).await;
    assert_ne!(at(&recette, &acme).await, step);
}

#[sqlx::test(migrations = false)]
async fn what_is_expected_is_checked(pool: PgPool) {
    let db = db(&pool).await;
    let recette = prepared(&db).await;
    let place = "definition.steps[0].transitions[0].records";
    let with = |change: &dyn Fn(&mut Value)| {
        let mut records = all("closed");
        records["filter"] = "grave".into();
        change(&mut records);
        installation("site", 1, by_itself(records))
    };
    for (change, field, reason) in [
        (
            &(|one: &mut Value| one["object"] = "nothing".into()) as &dyn Fn(&mut Value),
            "object",
            "unknown_record_type",
        ),
        // On the accounts.
        (
            &|one| one["count"]["guard"] = "client".into(),
            "count.guard",
            "unknown_guard",
        ),
        (
            &|one| one["filter"] = "nothing".into(),
            "filter",
            "unknown_guard",
        ),
        (
            &|one| one["total"] = json!({ "field": "extended.folder", "is": "above", "value": 1 }),
            "total.field",
            "unknown_field",
        ),
        (&|one| one["count"]["least"] = json!(0), "count.guard", "-"),
    ] {
        let answer = recette.send("POST", SUPPORT, with(change)).await;
        if reason == "-" {
            // It says nothing for all of them.
            assert_eq!(answer.0, 201, "{answer:?}");
            continue;
        }
        let expected = refusal(422, &format!("{place}.{field}"), reason);
        assert_eq!(why(&answer), expected);
    }

    // A record still waits for them: neither its guards nor what it adds up go away.
    let ways = by_itself(total("above", 5.0));
    recette
        .ok("POST", SUPPORT, installation("sum", 1, ways))
        .await;
    let guards = recette.ok("GET", "/guards", Value::Null).await;
    for guard in guards.as_array().unwrap() {
        if guard["object"] == TICKET {
            let path = format!("/guards/{}", id(guard));
            let answer = recette.send("DELETE", &path, Value::Null).await;
            assert_eq!(why(&answer), refusal(409, "-", "setting_used"));
        }
    }
    let used = guards.as_array().unwrap().iter();
    let used = used.filter(|one| one["key"] == "closed").count();
    assert_eq!(used, 1);
}

#[sqlx::test(migrations = false)]
async fn records_made_before_are_known(pool: PgPool) {
    let db = db(&pool).await;
    let recette = prepared(&db).await;
    let mut input = installation("site", 2, by_button(all("closed")));
    let delivery = create("delivery", DELIVERY, "Livraison", json!({}));
    input["definition"]["steps"][0]["actions"]
        .as_array_mut()
        .unwrap()
        .push(delivery);
    recette.ok("POST", SUPPORT, input).await;
    close(&recette).await;
    let acme = acme(&db, &recette).await;
    assert_eq!(names(&made(&recette, DELIVERIES).await), ["Livraison"]);
    let within = inside(&pool, "Recette").await;
    let known = "SELECT object, record_id FROM workflows.records ORDER BY record_id";
    let known = || sqlx::query_as::<_, (String, uuid::Uuid)>(known).fetch_all(&within);
    let before = known().await.unwrap();
    assert_eq!(before.len(), 3);

    // As the update finds them.
    let sql = include_str!("../../../modules/workflows/migrations/0003_records.sql");
    let start = sql.find("INSERT INTO workflows.records").unwrap();
    let sql = &sql[start..][..sql[start..].find(';').unwrap()];
    let mut tx = within.begin().await.unwrap();
    sqlx::query(
        "SELECT set_config('app.actor', 'migration', true),
                set_config('app.operation_id', gen_random_uuid()::text, true)",
    )
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query("DELETE FROM workflows.records")
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query(sqlx::AssertSqlSafe(sql.to_owned()))
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(known().await.unwrap(), before);
    assert_eq!(counted(&recette, &acme).await, (0, 2, false));
}
