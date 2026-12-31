//! Which record follows a workflow when an event of the tenant starts it, and what stays
//! known of this event and of the record that it was sent from.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::backups::join_as;
use crate::batches::open;
use crate::business_events::{Place, SEND, fields, path as event_path, ready, requested};
use crate::common::Client;
use crate::modules::{MODULES, module, refusal, why};
use crate::objects::{DEAL, DEALS, add, close, field, id, object, schema_of};
use crate::workflow_actions::{
    SUPPORT, TICKET, TICKETS, at, button, copy, create, detail, followed, labels, link, made,
    names, press, step,
};

const EVENT: &str = "event.installation_requested";
const ON_EVENT: &str = "m_installation.event:installation_requested";
const DAY: &str = "started.installation_requested.extended.wished_date";
const MAIN: &str = "record.extended.main_account";

/// « Support » has tickets, and a contact has a main account. The event has a date.
async fn support(pool: &PgPool) -> (Place, Value) {
    let place = ready(pool).await;
    let recette = &place.recette;
    let event = requested(recette).await;
    let made = module("support", "Support", &["base", "installation"]);
    recette.ok("POST", MODULES, made).await;
    add(recette, "support", object("ticket", "Ticket", "Tickets")).await;
    let link = |key: &str, label: &str, target: &str| {
        let mut link = field(key, label, "link");
        link["target"] = json!(target);
        link
    };
    let tickets = schema_of(recette, "m_support.ticket").await;
    for input in [
        field("day", "Jour", "date"),
        field("after", "Relance", "date"),
        link("contact", "Contact", "contacts"),
        link("account", "Compte", "accounts"),
    ] {
        recette.ok("POST", &tickets, input).await;
    }
    let contacts = schema_of(recette, "contacts").await;
    let main = link("main_account", "Compte principal", "accounts");
    recette.ok("POST", &contacts, main).await;
    (place, event)
}

fn start(follows: Value) -> Value {
    let mut start = json!({ "event": EVENT });
    if follows != json!({}) {
        start["follows"] = follows;
    }
    start
}

/// « Installation », that accounts follow. Three buttons lead to its end.
fn installation(start: Value) -> Value {
    json!({ "key": "installation", "labels": labels("Installation"), "object": "account",
        "definition": { "starts": [start], "steps": [
            step("asked", "Demandée", json!([button("Planifier", "planned")])),
            step("planned", "Planifiée", json!([button("Poser", "done")])),
            step("done", "Posée", json!([button("Clôturer", "closed")])),
            step("closed", "Clôturée", json!([])),
        ] } })
}

fn hole(source: &str) -> Value {
    json!({ "hole": { "source": source } })
}

/// « Rappeler Claire Morvan »: the ticket keeps what the click said.
fn call_back(key: &str) -> Value {
    let mut action = create(
        key,
        TICKET,
        "-",
        json!({
            "extended.day": copy(DAY),
            "extended.after": { "mode": "days_after", "days": 3, "source": DAY },
            "extended.contact": link("origin.contact"),
            "extended.account": link("record"),
        }),
    );
    action["values"]["name"] = json!({ "mode": "text", "text": [
        { "text": "Rappeler " }, hole("origin.contact.fields.first_name"), { "text": " " },
        hole("origin.contact.fields.last_name"), { "text": " " }, hole(DAY)] });
    action
}

async fn contact(client: &Client, first: &str, last: &str, account: Option<&str>) -> String {
    let contact = json!({ "first_name": first, "last_name": last,
                          "extended": { "main_account": account } });
    let made = client
        .ok("POST", "/contacts", json!({ "contact": contact }))
        .await;
    id(&made).to_owned()
}

async fn send(client: &Client, from: Option<(&str, &str)>) {
    let mut input = json!({ "event": "installation_requested",
                            "values": { "wished_date": "2027-03-01" } });
    if let Some((object, record)) = from {
        input["object"] = json!(object);
        input["record"] = json!(record);
    }
    client.ok("POST", SEND, input).await;
}

/// Why nothing started, each time that a history tells it, the last one first.
async fn whys(client: &Client, record: &str) -> Vec<Value> {
    let path = format!("{record}/history");
    let history = client.ok("GET", &path, Value::Null).await;
    let events = history.as_array().unwrap().iter();
    let events = events.filter(|event| event["kind"] == "workflow_refusal.created");
    let told = events.map(|event| {
        let mut changes = event["changes"].as_array().unwrap().iter();
        let row = changes.find(|change| {
            change["table_name"] == "workflows.refusals" && !change["after"].is_null()
        });
        let row = &row.unwrap()["after"];
        assert_eq!(row["labels"]["fr"], "Installation");
        assert_eq!(row["by"]["labels"]["fr"], "Installation demandée");
        row["why"].clone()
    });
    told.collect()
}

#[sqlx::test(migrations = false)]
async fn the_record_that_sends_the_event_is_followed(pool: PgPool) {
    let (place, _) = support(&pool).await;
    let recette = &place.recette;
    let mut other = installation(json!({ "event": "account.created" }));
    other["key"] = json!("signature");
    other["labels"] = labels("Signature");
    let steps = &mut other["definition"]["steps"];
    steps[0]["transitions"] = json!([{ "event": EVENT, "to": "planned" }]);
    close(recette).await;
    let acme = recette.create("ACME", None).await;
    place.settle().await;
    open(recette).await;
    recette.ok("POST", SUPPORT, other).await;
    close(recette).await;
    let quai = recette.create("Quai", None).await;
    place.settle().await;
    open(recette).await;
    recette
        .ok("POST", SUPPORT, installation(start(json!({}))))
        .await;
    close(recette).await;

    // Nothing had to be set. The same event has another workflow go on.
    send(recette, Some(("account", &quai))).await;
    place.settle().await;
    let shown = followed(recette, "account", &quai).await;
    let steps = shown["workflows"].as_array().unwrap().iter();
    let mut steps: Vec<_> = steps
        .map(|one| (one["labels"]["fr"].clone(), one["step"].clone()))
        .collect();
    steps.sort_by_key(|(name, _)| name.to_string());
    let expected = [("Installation", "asked"), ("Signature", "planned")];
    assert_eq!(
        steps,
        expected.map(|(name, step)| (json!(name), json!(step)))
    );
    assert_eq!(whys(recette, &format!("/accounts/{quai}")).await.len(), 0);
    // Created before the other one, this account follows nothing yet.
    assert_eq!(at(recette, &acme).await, "-");
}

#[sqlx::test(migrations = false)]
async fn a_linked_record_is_followed_and_the_click_stays_known(pool: PgPool) {
    let (place, event) = support(&pool).await;
    let recette = &place.recette;
    let mut first = installation(start(json!({ "contact": MAIN })));
    let steps = &mut first["definition"]["steps"];
    steps[0]["actions"] = json!([call_back("call")]);
    steps[3]["actions"] = json!([call_back("again")]);
    let saved = recette.ok("POST", SUPPORT, first).await;
    close(recette).await;

    let acme = recette.create("ACME", None).await;
    let claire = contact(recette, "Claire", "Morvan", Some(&acme)).await;
    send(recette, Some(("contact", &claire))).await;
    place.settle().await;
    assert_eq!(at(recette, &acme).await, "asked");
    let shown = followed(recette, "contact", &claire).await;
    assert_eq!(shown["workflows"], json!([]));
    let tickets = made(recette, TICKETS).await;
    assert_eq!(names(&tickets), ["Rappeler Claire Morvan 01/03/2027"]);

    // A new version forgets everything, and the event is sent again with another date.
    open(recette).await;
    let mut update = installation(json!({ "event": "account.created" }));
    update["version"] = saved["version"].clone();
    for key in ["key", "object"] {
        update.as_object_mut().unwrap().remove(key);
    }
    recette
        .ok("PUT", &format!("{SUPPORT}/installation"), update)
        .await;
    // What the version that is still followed uses stays.
    let answer = recette
        .send("DELETE", &event_path(&event), Value::Null)
        .await;
    assert_eq!(why(&answer).2, "setting_used");
    for (schema, key) in [
        (fields(&event), "wished_date"),
        (schema_of(recette, "contacts").await, "main_account"),
    ] {
        let all = recette.ok("GET", "/schemas", Value::Null).await;
        let mut all = all.as_array().unwrap().iter();
        let whole = all.find(|one| schema.contains(id(one))).unwrap();
        let mut known = whole["fields"].as_array().unwrap().iter();
        let one = known.find(|field| field["key"] == key).unwrap();
        let answer = recette
            .send("DELETE", &format!("{schema}/{}", id(one)), Value::Null)
            .await;
        assert_eq!(why(&answer).2, "setting_used", "{key}: {}", answer.1);
    }
    close(recette).await;
    let input = json!({ "event": "installation_requested", "object": "account", "record": acme,
                        "values": { "wished_date": "2030-01-01" } });
    recette.ok("POST", SEND, input).await;
    place.settle().await;

    // Three steps later, it is still the first click.
    for _ in 0..3 {
        assert_eq!(press(recette, &acme, 0).await.0, 204);
    }
    let tickets = made(recette, TICKETS).await;
    assert_eq!(tickets.len(), 2);
    for ticket in &tickets {
        let shown = detail(recette, TICKETS, ticket).await;
        assert_eq!(shown["name"], "Rappeler Claire Morvan 01/03/2027");
        let extended = &shown["extended"];
        assert_eq!(extended["day"], "2027-03-01");
        assert_eq!(extended["after"], "2027-03-04");
        assert_eq!(extended["contact"], claire);
        assert_eq!(extended["account"], acme);
    }
}

#[sqlx::test(migrations = false)]
async fn when_nothing_starts_the_history_says_why(pool: PgPool) {
    let (place, _) = support(&pool).await;
    let recette = &place.recette;
    let input = installation(start(json!({ "contact": MAIN })));
    recette.ok("POST", SUPPORT, input).await;
    let role = json!({ "name": "Contacts", "permissions": ["contacts.read"] });
    let role = recette.ok("POST", "/roles", role).await;
    let hugo = join_as(recette, "hugo", &role["id"]).await;
    close(recette).await;

    // A contact without any account.
    let paul = contact(recette, "Paul", "Riou", None).await;
    send(recette, Some(("contact", &paul))).await;
    // A type of record that the start does not name.
    let deal = json!({ "name": "Usine", "assigned_user_id": null });
    let deal = id(&recette.ok("POST", DEALS, deal).await).to_owned();
    send(recette, Some((DEAL, &deal))).await;
    // No record at all.
    send(recette, None).await;
    place.settle().await;
    let told = whys(recette, &format!("/contacts/{paul}")).await;
    let link = json!({ "fr": "Compte principal" });
    assert_eq!(told, [json!({ "reason": "no_linked", "link": link })]);
    let told = whys(recette, &format!("{DEALS}/{deal}")).await;
    assert_eq!(told.len(), 1);
    assert_eq!(told[0]["reason"], "not_foreseen");
    assert_eq!(told[0]["object"]["fr"], "Opportunité");
    let all = recette.ok("GET", "/events?limit=100", Value::Null).await;
    let mut told = Vec::new();
    for one in all.as_array().unwrap() {
        if one["event"] == "workflow_refusal.created" {
            let path = format!("/events/{}", id(one));
            told.push(recette.ok("GET", &path, Value::Null).await.to_string());
        }
    }
    let none = told.iter().filter(|one| one.contains("no_record"));
    assert_eq!(none.count(), 1, "{told:#?}");

    // The account is archived, then follows the workflow already: whoever only sees the
    // contacts learns nothing of it.
    let secret = recette.create("Compte secret", None).await;
    let claire = contact(recette, "Claire", "Morvan", Some(&secret)).await;
    let archive = |to: &str| format!("/accounts/{secret}/{to}");
    recette.ok("POST", &archive("archive"), Value::Null).await;
    send(recette, Some(("contact", &claire))).await;
    place.settle().await;
    assert_eq!(at(recette, &secret).await, "-");
    recette.ok("POST", &archive("restore"), Value::Null).await;
    for _ in 0..2 {
        send(recette, Some(("contact", &claire))).await;
        place.settle().await;
    }
    assert_eq!(at(recette, &secret).await, "asked");
    let path = format!("/contacts/{claire}");
    let told = whys(&hugo, &path).await;
    assert_eq!(
        told,
        [
            json!({ "reason": "already_followed" }),
            json!({ "reason": "archived", "link": link }),
        ]
    );
    let history = hugo
        .ok("GET", &format!("{path}/history"), Value::Null)
        .await;
    let events = history.as_array().unwrap().iter();
    let events = events.filter(|event| event["kind"] == "workflow_refusal.created");
    for event in events {
        let event = event.to_string();
        assert!(
            !event.contains("secret") && !event.contains(&secret),
            "{event}"
        );
    }
}

#[sqlx::test(migrations = false)]
async fn a_start_that_could_not_choose_is_refused(pool: PgPool) {
    let (place, _) = support(&pool).await;
    let recette = &place.recette;
    let on = "definition.starts[0].follows.contact";
    for (link, reason) in [
        ("record.accounts", "follows_several"),
        ("record.nothing", "unknown_source"),
        ("record", "follows_another"),
        ("", "required"),
    ] {
        let input = installation(start(json!({ "contact": link })));
        let answer = recette.send("POST", SUPPORT, input).await;
        assert_eq!(why(&answer), refusal(422, on, reason), "{link}");
        if reason == "follows_several" {
            let instead = &answer.1["error"]["instead"];
            assert_eq!(*instead, json!([{ "fr": "Compte principal" }]));
        }
    }
    // What an action reads has to be told by a start, too.
    for source in ["origin.contact", "started.other"] {
        let mut input = installation(start(json!({})));
        let mut action = create("one", TICKET, "Un", json!({}));
        action["values"]["name"] = copy(&format!("{source}.fields.last_name"));
        input["definition"]["steps"][0]["actions"] = json!([action]);
        let answer = recette.send("POST", SUPPORT, input).await;
        assert_eq!(why(&answer).2, "unknown_source", "{source}");
    }
    let mut input = installation(start(json!({})));
    let mut action = create("one", TICKET, "Un", json!({}));
    action["values"]["extended.day"] =
        json!({ "mode": "days_after", "days": 1, "source": "record.fields.name" });
    input["definition"]["steps"][0]["actions"] = json!([action]);
    let answer = recette.send("POST", SUPPORT, input).await;
    assert_eq!(why(&answer).2, "unsuited_source");
    // Nor can the module leave out the one of a record that it names.
    let answer = recette
        .send(
            "POST",
            SUPPORT,
            installation(start(json!({ DEAL: "record.extended.x" }))),
        )
        .await;
    assert_eq!(answer.0, 422, "{}", answer.1);
}

#[sqlx::test(migrations = false)]
async fn guards_look_at_the_click_and_at_who_sent_it(pool: PgPool) {
    let (place, _) = support(&pool).await;
    let recette = &place.recette;
    let guard = |name: &str, object: &str, field: &str, is: &str, value: &str| {
        let one = json!({ "type": "field", "field": field, "is": is, "value": value });
        json!({ "labels": labels(name), "object": object,
                "definition": { "matching": "all", "conditions": [one] } })
    };
    for input in [
        guard("Morvan", "contact", "last_name", "is", "Morvan"),
        guard(
            "Tard",
            ON_EVENT,
            "extended.wished_date",
            "above",
            "2028-01-01",
        ),
        guard(
            "Tôt",
            ON_EVENT,
            "extended.wished_date",
            "below",
            "2028-01-01",
        ),
    ] {
        recette.ok("POST", "/guards", input).await;
    }
    let known = recette.ok("GET", "/guards/objects", Value::Null).await;
    assert!(known.to_string().contains(ON_EVENT));
    // Only a start says what sends it.
    let mut lost = installation(start(json!({})));
    lost["definition"]["starts"][0]["guard"] = json!("morvan");
    let answer = recette.send("POST", SUPPORT, lost).await;
    assert_eq!(
        why(&answer),
        refusal(422, "definition.starts[0].guard", "unknown_guard")
    );

    let mut input = installation(start(json!({ "contact": MAIN })));
    input["definition"]["starts"][0]["guard"] = json!("morvan");
    let steps = &mut input["definition"]["steps"];
    let action = |key: &str, name: &str, guard: &str| {
        let mut action = create(key, TICKET, name, json!({}));
        action["guard"] = json!(guard);
        action
    };
    steps[1]["actions"] = json!([
        action("late", "Tard", "tard"),
        action("early", "Tôt", "tot"),
        action("known", "Morvan", "morvan"),
    ]);
    steps[1]["actions"][2]["values"]["name"] = json!({ "mode": "cases",
        "cases": [{ "guard": "tard", "text": [{ "text": "Plus tard" }] },
                  { "guard": "tot", "text": [{ "text": "Bientôt" }] }],
        "otherwise": [{ "text": "Un jour" }] });
    steps[1]["transitions"][0]["guard"] = json!("tard");
    steps[1]["transitions"][0]["otherwise"] = labels("Pas maintenant.");
    recette.ok("POST", SUPPORT, input).await;
    close(recette).await;
    let guards = recette.ok("GET", "/guards", Value::Null).await;
    let late = guards.as_array().unwrap().iter();
    let late = late.filter(|one| one["key"] == "tard").map(id).next();
    let late = format!("/guards/{}", late.unwrap());

    let acme = recette.create("ACME", None).await;
    let paul = contact(recette, "Paul", "Riou", Some(&acme)).await;
    send(recette, Some(("contact", &paul))).await;
    place.settle().await;
    assert_eq!(at(recette, &acme).await, "-");
    let told = whys(recette, &format!("/contacts/{paul}")).await;
    assert_eq!(told, [json!({ "reason": "condition_unmet" })]);
    let claire = contact(recette, "Claire", "Morvan", Some(&acme)).await;
    send(recette, Some(("contact", &claire))).await;
    place.settle().await;
    assert_eq!(press(recette, &acme, 0).await.0, 204);
    let tickets = made(recette, TICKETS).await;
    assert_eq!(names(&tickets), ["Tôt", "Bientôt"]);
    let refused = press(recette, &acme, 0).await;
    assert_eq!(why(&refused).2, "condition_unmet");
    open(recette).await;
    let answer = recette.send("DELETE", &late, Value::Null).await;
    assert_eq!(why(&answer).2, "setting_used");
    close(recette).await;
}

#[sqlx::test(migrations = false)]
async fn an_origin_that_goes_away_breaks_nothing(pool: PgPool) {
    let (place, _) = support(&pool).await;
    let recette = &place.recette;
    let mut input = installation(start(json!({ "contact": MAIN })));
    let steps = &mut input["definition"]["steps"];
    steps[1]["actions"] = json!([call_back("call")]);
    // A button that only someone who sees the contact could find ready.
    steps[1]["transitions"][0]["guard"] = json!("morvan");
    steps[1]["transitions"][0]["otherwise"] = labels("Pas maintenant.");
    let is = json!({ "type": "field", "field": "last_name", "is": "is", "value": "Morvan" });
    let guard = json!({ "labels": labels("Morvan"), "object": "contact",
        "definition": { "matching": "all", "conditions": [is] } });
    recette.ok("POST", "/guards", guard).await;
    recette.ok("POST", SUPPORT, input).await;
    let role = json!({ "name": "Comptes", "permissions": ["accounts.read", "accounts.write"] });
    let role = recette.ok("POST", "/roles", role).await;
    let hugo = join_as(recette, "hugo", &role["id"]).await;
    close(recette).await;

    let acme = recette.create("ACME", None).await;
    let claire = contact(recette, "Claire", "Morvan", Some(&acme)).await;
    send(recette, Some(("contact", &claire))).await;
    // Archived before it is even handled: its account is there all the same.
    let path = format!("/contacts/{claire}/archive");
    recette.ok("POST", &path, Value::Null).await;
    place.settle().await;
    assert_eq!(at(&hugo, &acme).await, "asked");
    let answer = press(&hugo, &acme, 0).await;
    assert_eq!(answer.0, 204, "{}", answer.1);
    let tickets = made(recette, TICKETS).await;
    let shown = detail(recette, TICKETS, &tickets[0]).await;
    assert_eq!(shown["name"], "Rappeler Claire Morvan 01/03/2027");
    // Nothing leads to an archived record.
    assert_eq!(shown["extended"]["contact"], Value::Null);
    // Hugo does not see the contact: nothing tells him what it is.
    let shown = followed(&hugo, "account", &acme).await;
    assert_eq!(shown["workflows"][0]["buttons"][0]["met"], false);
    let path = format!("/accounts/{acme}/history");
    let history = hugo.ok("GET", &path, Value::Null).await.to_string();
    assert!(!history.contains("Morvan") && !history.contains(&claire));
}
