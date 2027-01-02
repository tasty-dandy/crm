//! Which record follows a workflow when an event of the tenant starts it, and what stays
//! known of this event and of the record that it was sent from.

use crm_kernel::auth::{Oidc, OidcConfig};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::backups::join_as;
use crate::batches::open;
use crate::business_events::{Place, SEND, fields, path as event_path, ready, requested};
use crate::common::{Client, app_with, secret_key};
use crate::modules::{MODULES, change, module, refusal, why};
use crate::objects::{DEAL, DEALS, add, close, field, id, object, schema_of};
use crate::services::{KEY, Site, sms};
use crate::workflow_actions::{
    SUPPORT, TICKET, TICKETS, WORKFLOWS, at, button, copy, create, detail, followed, labels, link,
    made, names, passages, press, step,
};
use crate::workflow_services::{SMS, bodies, settle as call_services};

pub const EVENT: &str = "event.installation.installation_requested";
pub const ON_EVENT: &str = "m_installation.event:installation.installation_requested";
const DAY: &str = "started.installation.installation_requested.extended.wished_date";
pub const MAIN: &str = "record.extended.main_account";

/// « Support » has tickets, and a contact has a main account. The event has a date.
pub async fn support(pool: &PgPool) -> (Place, Value) {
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
pub fn call_back(key: &str) -> Value {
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

pub async fn contact(client: &Client, first: &str, last: &str, account: Option<&str>) -> String {
    let contact = json!({ "first_name": first, "last_name": last,
                          "extended": { "main_account": account } });
    let made = client
        .ok("POST", "/contacts", json!({ "contact": contact }))
        .await;
    id(&made).to_owned()
}

pub async fn send(client: &Client, from: Option<(&str, &str)>) {
    let mut input = json!({ "event": "installation.installation_requested",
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
    let input = json!({ "event": "installation.installation_requested", "object": "account", "record": acme,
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

/// A guard that only Claire Morvan meets, on the record that the event was sent from.
async fn is_claire(recette: &Client) {
    let is = json!({ "type": "field", "field": "last_name", "is": "is", "value": "Morvan" });
    let guard = json!({ "key": "expected", "labels": labels("Contact attendu"), "object": "contact",
        "definition": { "matching": "all", "conditions": [is] } });
    recette.ok("POST", "/guards", guard).await;
}

/// An account for each contact, that follows the workflow since this contact sent the event.
async fn called(place: &Place, first: &str, last: &str) -> (String, String) {
    let recette = &place.recette;
    let account = recette.create(&format!("Chez {first}"), None).await;
    let from = contact(recette, first, last, Some(&account)).await;
    send(recette, Some(("contact", &from))).await;
    place.settle().await;
    (account, from)
}

async fn only(client: &Client, account: &str) -> Value {
    followed(client, "account", account).await["workflows"][0].clone()
}

/// Asks for something about where a record is, as it was shown.
async fn ask(client: &Client, one: &Value, how: &str, more: Value) -> (u16, Value) {
    let mut body = json!({ "step": one["step"], "entered_at": one["entered_at"],
                           "reason": "Le client attend" });
    for (key, value) in more.as_object().unwrap() {
        body[key] = value.clone();
    }
    let path = format!("{WORKFLOWS}/instances/{}/{how}", id(one));
    let (status, answer) = client.send("POST", &path, body).await;
    (status.as_u16(), answer)
}

#[sqlx::test(migrations = false)]
async fn a_forced_step_knows_the_click_and_tells_nothing_of_who_sent_it(pool: PgPool) {
    let (place, _) = support(&pool).await;
    let recette = &place.recette;
    is_claire(recette).await;
    let mut input = installation(start(json!({ "contact": MAIN })));
    let steps = &mut input["definition"]["steps"];
    steps[0]["transitions"][0]["guard"] = json!("expected");
    steps[0]["transitions"][0]["otherwise"] = labels("Pas maintenant.");
    steps[1]["actions"] = json!([call_back("call")]);
    recette.ok("POST", SUPPORT, input).await;
    let permissions = ["accounts.read", "accounts.write", "workflows.force"];
    let role = json!({ "name": "Secours", "permissions": permissions });
    let role = recette.ok("POST", "/roles", role).await;
    let hugo = join_as(recette, "hugo", &role["id"]).await;
    close(recette).await;
    let (hers, claire) = called(&place, "Claire", "Morvan").await;
    let (his, paul) = called(&place, "Paul", "Riou").await;

    // Whoever sees the contacts knows which one is expected, and only forces the other.
    let one = only(recette, &hers).await;
    assert_eq!(one["buttons"][0]["met"], true);
    assert_eq!(one["forced"], json!([]));
    let refused = ask(recette, &one, "force", json!({ "transition": 0 })).await;
    assert_eq!(
        (refused.0, &refused.1["error"]["reason"]),
        (409, &json!("nothing_to_force"))
    );
    let unmet = &only(recette, &his).await["forced"][0]["unmet"];
    assert_eq!(unmet["guard"]["fr"], "Contact attendu");

    // Hugo does not: both are the same for him, before and after.
    let (one, other) = (only(&hugo, &hers).await, only(&hugo, &his).await);
    assert_eq!(one["forced"].as_array().unwrap().len(), 1);
    // Their actions only differ by what they are about.
    let same = |one: &Value, key: &str| {
        let told = one[key].to_string();
        told.replace(&id(one).replace('-', ""), "-")
    };
    for key in ["forced", "buttons"] {
        assert_eq!(same(&one, key), same(&other, key));
    }
    for one in [&one, &other] {
        let done = ask(&hugo, one, "force", json!({ "transition": 0 })).await;
        assert_eq!(done.0, 204, "{}", done.1);
    }
    let mut told = Vec::new();
    for account in [&hers, &his] {
        let path = format!("/accounts/{account}/history");
        let history = hugo.ok("GET", &path, Value::Null).await;
        assert_eq!(history[0]["kind"], "workflow_instance.forced");
        let all = history.to_string();
        for secret in ["Morvan", "Riou", &claire, &paul] {
            assert!(!all.contains(secret), "{secret}");
        }
        let mut changes = history[0]["changes"].as_array().unwrap().iter();
        let row = changes.find(|one| one["table_name"] == "workflows.instances");
        told.push(row.unwrap()["after"]["last"]["by"].clone());
    }
    assert_eq!(told[0], told[1]);

    // The action has all that the click said.
    let tickets = made(recette, TICKETS).await;
    let expected = [
        "Rappeler Claire Morvan 01/03/2027",
        "Rappeler Paul Riou 01/03/2027",
    ];
    assert_eq!(names(&tickets), expected);
    let shown = detail(recette, TICKETS, &tickets[0]).await;
    assert_eq!(shown["extended"]["day"], "2027-03-01");
    assert_eq!(shown["extended"]["contact"], claire);
}

#[sqlx::test(migrations = false)]
async fn a_record_moved_to_a_new_version_still_knows_the_click(pool: PgPool) {
    let (place, _) = support(&pool).await;
    let recette = &place.recette;
    is_claire(recette).await;
    let named = json!({ "type": "field", "field": "name", "is": "filled" });
    let guard = json!({ "key": "named", "labels": labels("Nommé"), "object": TICKET,
        "definition": { "matching": "all", "conditions": [named] } });
    recette.ok("POST", "/guards", guard).await;
    let mut first = installation(start(json!({ "contact": MAIN })));
    first["definition"]["steps"][0]["actions"] = json!([create("one", TICKET, "Un", json!({}))]);
    let saved = recette.ok("POST", SUPPORT, first.clone()).await;
    close(recette).await;
    let (hers, claire) = called(&place, "Claire", "Morvan").await;
    let (his, _) = called(&place, "Paul", "Riou").await;

    // In the next version, « Planifiée » goes on by itself, for the contact expected only.
    open(recette).await;
    let steps = &mut first["definition"]["steps"];
    steps[1]["transitions"] = json!([
        button("Poser", "done"),
        { "records": { "object": TICKET, "count": { "quantity": "all", "guard": "named" } },
          "guard": "expected", "otherwise": labels("Pas elle."), "to": "done" },
    ]);
    steps[2]["actions"] = json!([call_back("call")]);
    let body = json!({ "version": saved["version"], "labels": first["labels"],
                       "definition": first["definition"] });
    let path = format!("{SUPPORT}/installation");
    recette.ok("PUT", &path, body).await;
    close(recette).await;
    let goes_on = async |account: &str| {
        let one = only(recette, account).await;
        let path = format!("{WORKFLOWS}/instances/{}/move", id(&one));
        let shown = recette.ok("GET", &path, Value::Null).await;
        let planned = &shown["steps"][1];
        assert_eq!(planned["key"], "planned");
        let move_ = json!({ "version": shown["version"], "to": "planned" });
        let done = ask(recette, &one, "move", move_).await;
        assert_eq!(done.0, 204, "{}", done.1);
        planned["goes_on"].clone()
    };
    assert_eq!(goes_on(&hers).await, true);
    assert_eq!(goes_on(&his).await, false);
    place.settle().await;
    assert_eq!(at(recette, &hers).await, "done");
    assert_eq!(at(recette, &his).await, "planned");
    // The other one waits for its button. Both know their own click.
    assert_eq!(press(recette, &his, 0).await.0, 204);
    let tickets = made(recette, TICKETS).await;
    let expected = [
        "Un",
        "Un",
        "Rappeler Claire Morvan 01/03/2027",
        "Rappeler Paul Riou 01/03/2027",
    ];
    assert_eq!(names(&tickets), expected);
    let shown = detail(recette, TICKETS, &tickets[2]).await;
    assert_eq!(shown["extended"]["after"], "2027-03-04");
    assert_eq!(shown["extended"]["contact"], claire);
}

#[sqlx::test(migrations = false)]
async fn an_outside_service_is_given_what_the_click_said(pool: PgPool) {
    let (place, _) = support(&pool).await;
    let recette = &place.recette;
    let site = Site::start(&pool).await;
    let postal = module("postal", "Adresses postales", &["base"]);
    recette.ok("POST", MODULES, postal).await;
    // The site is on this machine.
    let config = OidcConfig {
        public_url: "https://crm.example.com".to_owned(),
        secret_key: secret_key(),
        allow_private_network: true,
    };
    let near = Client {
        app: app_with(&place.db, Oidc::new(config).unwrap()),
        token: recette.token.clone(),
        tenant: recette.tenant.clone(),
    };
    site.contract(&near, "postal", "Site", &site.url).await;
    let service = near.ok("POST", "/services", sms()).await;
    let path = format!("/services/{}", id(&service));
    let key = json!({ "access_key": KEY });
    near.ok("PUT", &format!("{path}/key"), key).await;
    let live = json!({ "live": true });
    near.ok("PUT", &format!("{path}/live"), live).await;
    let needs = change("Support", &["base", "installation", "postal"]);
    recette
        .ok("PUT", &format!("{MODULES}/support"), needs)
        .await;
    let message = json!({ "mode": "text", "text": [
        { "text": "Pose le " }, hole(DAY), { "text": " pour " },
        hole("origin.contact.fields.first_name")] });
    let mut input = installation(start(json!({ "contact": MAIN })));
    input["definition"]["steps"][1]["actions"] = json!([{ "key": "tell", "service": SMS,
        "context": {}, "values": { "number": copy("origin.contact.fields.last_name"),
                                   "message": message } }]);
    recette.ok("POST", SUPPORT, input).await;
    close(recette).await;

    let (account, claire) = called(&place, "Claire", "Morvan").await;
    assert_eq!(press(recette, &account, 0).await.0, 204);
    // What it is given is what was true at the passage.
    let path = format!("/contacts/{claire}/archive");
    recette.ok("POST", &path, Value::Null).await;
    call_services(&place.db).await;
    let sent = json!({ "to": "Morvan", "text": "Pose le 01/03/2027 pour Claire" });
    assert_eq!(bodies(&site), [sent]);
}

/// An action of a workflow that sends an event from the record that follows it.
fn sends(object: &str, event: &str, others: Value) -> Value {
    let mut values = others;
    values["record"] = link("record");
    json!({ "key": "send", "service": "crm:send_event", "values": values,
            "context": { "object": object, "event": format!("m_installation.event:installation.{event}") } })
}

/// A workflow with a single step, that this has start.
fn single(key: &str, name: &str, object: &str, starts: Value, actions: Value) -> Value {
    let mut only = step("only", &format!("Étape de {name}"), json!([]));
    only["actions"] = actions;
    json!({ "key": key, "labels": labels(name), "object": object,
        "definition": { "multiple": true, "starts": starts, "steps": [only] } })
}

/// An event of the tenant, with these fields.
async fn event_with(client: &Client, key: &str, name: &str, inputs: &[Value]) {
    let input = json!({ "module": "installation", "key": key, "labels": labels(name) });
    let made = client.ok("POST", "/schemas/events", input).await;
    for input in inputs {
        client.ok("POST", &fields(&made), input.clone()).await;
    }
}

/// A contact sends an event by a workflow: its account follows another one, that sends
/// what the first event and the contact said, and starts a third one on this account.
#[sqlx::test(migrations = false)]
async fn what_a_workflow_sends_is_followed_from_record_to_record(pool: PgPool) {
    let (place, _) = support(&pool).await;
    let recette = &place.recette;
    let given = [
        field("day", "Jour", "date"),
        field("after", "Relance", "date"),
        field("who", "Contact", "text"),
        field("title", "Titre", "text"),
    ];
    event_with(recette, "installed", "Installation posée", &given).await;
    let wished = json!({ "extended.wished_date": { "mode": "constant", "value": "2027-03-01" } });
    let first = single(
        "request",
        "Demande",
        "contact",
        json!([{ "event": "contact.created" }]),
        json!([sends("contact", "installation_requested", wished)]),
    );
    recette.ok("POST", SUPPORT, first).await;
    let mut second = installation(start(json!({ "contact": MAIN })));
    let said = json!({
        "extended.day": copy(DAY),
        "extended.after": { "mode": "days_after", "days": 3, "source": DAY },
        "extended.who": copy("origin.contact.fields.last_name"),
        "extended.title": { "mode": "text", "text": [
            { "text": "Pour " }, hole("origin.contact.fields.first_name"),
            { "text": " le " }, hole(DAY) ] },
    });
    second["definition"]["steps"][1]["actions"] = json!([sends("account", "installed", said)]);
    recette.ok("POST", SUPPORT, second).await;
    let third = single(
        "customer",
        "Suivi client",
        "account",
        json!([{ "event": "event.installation.installed" }]),
        json!([]),
    );
    recette.ok("POST", SUPPORT, third).await;
    close(recette).await;

    let acme = recette.create("ACME", None).await;
    let claire = contact(recette, "Claire", "Morvan", Some(&acme)).await;
    place.settle().await;
    let path = format!("/accounts/{acme}");
    let told = passages(recette, &path).await;
    assert_eq!(told.len(), 1, "{told:?}");
    // The account says that the workflow of the contact had it start.
    let from = |workflow: &str, to: &str| json!({ "workflow": labels(workflow), "to": labels(to) });
    assert_eq!(told[0].1["workflow"]["fr"], "Installation");
    assert_eq!(told[0].1["by"]["from"], from("Demande", "Étape de Demande"));
    let sent = passages(recette, &format!("/contacts/{claire}")).await;
    let labels_of = |passage: &Value| passage["sent_events"][0]["labels"]["fr"].clone();
    assert_eq!(labels_of(&sent[0].1), "Installation demandée");

    assert_eq!(press(recette, &acme, 0).await.0, 204);
    place.settle().await;
    let told = passages(recette, &path).await;
    assert_eq!(told.len(), 3, "{told:?}");
    assert_eq!(told[0].1["workflow"]["fr"], "Suivi client");
    assert_eq!(told[0].1["by"]["from"], from("Installation", "Planifiée"));
    assert_eq!(labels_of(&told[1].1), "Installation posée");
    let event = told[1].1["sent_events"][0]["id"].as_str().unwrap();
    let kept = recette
        .ok("GET", &format!("/events/{event}"), Value::Null)
        .await
        .to_string();
    for value in [
        "\"day\":\"2027-03-01\"",
        "\"after\":\"2027-03-04\"",
        "\"who\":\"Morvan\"",
        "Pour Claire le 01/03/2027",
    ] {
        assert!(kept.contains(value), "{value}: {kept}");
    }
}

/// The key of an event that is made for a workflow has three parts. All that names it follows.
#[sqlx::test(migrations = false)]
async fn an_event_made_for_a_workflow_says_so_everywhere(pool: PgPool) {
    let (place, _) = support(&pool).await;
    let recette = &place.recette;
    let made_for = |workflow: &str| {
        json!({ "module": "support", "workflow": workflow, "key": "ready",
                "labels": labels("Chantier prêt") })
    };
    let first = installation(json!({ "event": "account.created" }));
    recette.ok("POST", SUPPORT, first).await;
    for (input, field) in [
        (made_for("nothing"), "workflow"),
        // It is in another module.
        (
            json!({ "module": "installation", "workflow": "installation", "key": "ready",
                    "labels": labels("Chantier prêt") }),
            "workflow",
        ),
    ] {
        let answer = recette.send("POST", "/schemas/events", input).await;
        assert_eq!(why(&answer), refusal(422, field, "unknown_workflow"));
    }
    let event = made_for("installation");
    let event = recette.ok("POST", "/schemas/events", event).await;
    assert_eq!(event["key"], "support.installation.ready");
    let day = field("wished_date", "Date souhaitée", "date");
    recette.ok("POST", &fields(&event), day).await;

    let source = "started.support.installation.ready.extended.wished_date";
    let guard = json!({ "key": "dated", "labels": labels("Date connue"),
        "object": "m_support.event:support.installation.ready",
        "definition": { "matching": "all", "conditions": [
            { "type": "field", "field": "extended.wished_date", "is": "filled" }] } });
    recette.ok("POST", "/guards", guard).await;
    let start = json!({ "event": "event.support.installation.ready", "guard": "dated",
                        "follows": { "contact": MAIN } });
    let mut second = installation(start);
    second["key"] = json!("visit");
    second["labels"] = labels("Visite");
    let ticket = json!({ "extended.day": copy(source), "extended.account": link("record") });
    second["definition"]["steps"][0]["actions"] = json!([create("call", TICKET, "-", ticket)]);
    let name = json!({ "mode": "text", "text": [{ "text": "Le " }, hole(source)] });
    second["definition"]["steps"][0]["actions"][0]["values"]["name"] = name;
    recette.ok("POST", SUPPORT, second).await;
    close(recette).await;

    let acme = recette.create("ACME", None).await;
    let claire = contact(recette, "Claire", "Morvan", Some(&acme)).await;
    let input = json!({ "event": "support.installation.ready", "by": "support",
        "values": { "wished_date": "2027-03-01" }, "object": "contact", "record": claire });
    recette.ok("POST", SEND, input).await;
    place.settle().await;
    let tickets = made(recette, TICKETS).await;
    assert_eq!(names(&tickets), ["Le 01/03/2027"]);
    let own = recette.ok("GET", "/schemas/events", Value::Null).await["own"].clone();
    let own = own.as_array().unwrap().iter();
    let own = own.clone().find(|one| one["key"] == event["key"]).unwrap();
    assert_eq!(own["heard_by"][0]["labels"]["fr"], "Visite");
}

/// From a contact to its account, and back.
#[sqlx::test(migrations = false)]
async fn a_loop_through_a_linked_record_stops(pool: PgPool) {
    let (place, _) = support(&pool).await;
    let recette = &place.recette;
    event_with(recette, "there", "Aller", &[]).await;
    event_with(recette, "back", "Retour", &[]).await;
    let mut main = field("main_contact", "Contact principal", "link");
    main["target"] = json!("contacts");
    let accounts = schema_of(recette, "accounts").await;
    recette.ok("POST", &accounts, main).await;
    let back = json!({ "event": "event.installation.back",
                       "follows": { "account": "record.extended.main_contact" } });
    let first = single(
        "people",
        "Personnes",
        "contact",
        json!([{ "event": "contact.created" }, back]),
        json!([sends("contact", "there", json!({}))]),
    );
    recette.ok("POST", SUPPORT, first).await;
    let second = single(
        "companies",
        "Sociétés",
        "account",
        json!([{ "event": "event.installation.there", "follows": { "contact": MAIN } }]),
        json!([sends("account", "back", json!({}))]),
    );
    recette.ok("POST", SUPPORT, second).await;
    close(recette).await;

    let acme = recette.create("ACME", None).await;
    let claire = contact(recette, "Claire", "Morvan", Some(&acme)).await;
    let path = format!("/accounts/{acme}");
    let shown = recette.ok("GET", &path, Value::Null).await;
    let input = json!({ "version": shown["version"], "account": { "name": "ACME",
        "status": shown["status"], "extended": { "main_contact": claire } } });
    recette.ok("PUT", &path, input).await;
    place.settle().await;

    // Each went through its step three times.
    let person = format!("/contacts/{claire}");
    assert_eq!(passages(recette, &person).await.len(), 3);
    assert_eq!(passages(recette, &path).await.len(), 3);
    let shown = followed(recette, "contact", &claire).await;
    let failures = shown["failures"].as_array().unwrap();
    assert_eq!(failures.len(), 1, "{shown}");
    let reason = &failures[0]["reason"];
    assert_eq!(reason["reason"], "workflow_loop");
    assert_eq!(reason["to"]["fr"], "Étape de Personnes");
    assert_eq!(reason["with"], json!([labels("Sociétés")]));
    // The account that sent the last event says that nothing came of it.
    let history = recette
        .ok("GET", &format!("{path}/history"), Value::Null)
        .await;
    assert!(history.to_string().contains("action_refused"), "{history}");
    let aside = recette.ok("GET", "/events/failures", Value::Null).await;
    assert_eq!(aside, json!([]));
}

/// A record chosen as an example says nothing of the event, nor of who sent it.
#[sqlx::test(migrations = false)]
async fn a_text_by_case_is_tried_without_the_event(pool: PgPool) {
    let (place, _) = support(&pool).await;
    let recette = &place.recette;
    for (name, object, field, is, value) in [
        ("Morvan", "contact", "last_name", "is", "Morvan"),
        (
            "Tard",
            ON_EVENT,
            "extended.wished_date",
            "above",
            "2028-01-01",
        ),
        ("Acme", "account", "name", "is", "ACME"),
    ] {
        let one = json!({ "type": "field", "field": field, "is": is, "value": value });
        let guard = json!({ "labels": labels(name), "object": object,
                            "definition": { "matching": "all", "conditions": [one] } });
        recette.ok("POST", "/guards", guard).await;
    }
    close(recette).await;
    let case = |guard: &str| json!({ "guard": guard, "text": [{ "text": guard }] });
    let compose = async |cases: Value, name: &str| {
        let account = recette.create(name, None).await;
        let fill = json!({ "mode": "cases", "cases": cases, "otherwise": [{ "text": "Sinon" }] });
        let path = format!("{WORKFLOWS}/compose/account/{account}");
        recette.send("POST", &path, json!({ "fill": fill })).await
    };
    let (status, tried) =
        compose(json!([case("tard"), case("morvan"), case("acme")]), "ACME").await;
    assert_eq!(status, 200, "{tried}");
    assert_eq!(tried["unsure"], json!([0, 1]));
    assert_eq!(tried["case"], 2);
    assert_eq!(tried["parts"], json!([{ "text": "acme" }]));
    // What comes after the one that is met does not matter.
    let (_, tried) = compose(json!([case("acme"), case("tard")]), "ACME").await;
    assert_eq!((&tried["unsure"], &tried["case"]), (&json!([]), &json!(0)));
    let (_, tried) = compose(json!([case("acme"), case("tard")]), "Quai").await;
    assert_eq!(tried["unsure"], json!([1]));
    assert_eq!(tried["parts"], json!([{ "text": "Sinon" }]));
    // A guard that is not there is still refused.
    let answer = compose(json!([case("none")]), "Quai").await;
    assert_eq!(why(&answer).2, "unknown_guard");
}
