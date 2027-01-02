//! The buttons that a tenant sets: the widget that sends an event of its own, and what it
//! has in common with those of a workflow. Who can press them, and what they ask first.

use axum::http::StatusCode;
use crm_kernel::Db;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::actions::{actions, errors, parameters};
use crate::backups::{join_as, put};
use crate::batches::open;
use crate::common::{Client, db, inside};
use crate::copies::Company;
use crate::modules::{MODULES, change, module, refusal, why};
use crate::objects::{DEAL, DEALS, close, field, id, ready as with_deals, schema_of};
use crate::removal::{SALES, apply, delete, record};
use crate::views::{PAGES, arrange, list, program, read};
use crate::workflow_actions::{WORKFLOWS, button, constant, copy, labels, link, settle, step};

const WIDGETS: &str = "/widgets";
const LAYOUT: &str = "/widgets/screens/m_sales:deal/layout";
const REQUESTED: &str = "m_installation.event:installation.installation_requested";

/// A copy being changed: « Ventes » has opportunities with a size and a note, and needs
/// « Installation », that has the event « Installation demandée ». Its date is required.
async fn ready(db: &Db) -> (Company, Value, Client) {
    let (norelia, copy, recette) = with_deals(db).await;
    let installation = module("installation", "Installation", &[]);
    recette.ok("POST", MODULES, installation).await;
    let needs = change("Ventes", &["installation"]);
    recette.ok("PUT", &format!("{MODULES}/sales"), needs).await;
    let deals = schema_of(&recette, "m_sales.deal").await;
    for input in [
        field("size", "Taille", "number"),
        field("note", "Note", "text"),
    ] {
        recette.ok("POST", &deals, input).await;
    }
    let event = json!({ "module": "installation", "key": "installation_requested",
                        "labels": labels("Installation demandée") });
    let event = recette.ok("POST", "/schemas/events", event).await;
    let fields = format!("/schemas/{}/fields", event["schema_id"].as_str().unwrap());
    let mut date = field("wished_date", "Date souhaitée", "date");
    date["required"] = json!(true);
    let mut size = field("size", "Taille", "number");
    size["minimum"] = json!(1);
    for input in [
        date,
        size,
        field("title", "Titre", "text"),
        field("origin", "Origine", "text"),
    ] {
        recette.ok("POST", &fields, input).await;
    }
    (norelia, copy, recette)
}

fn asks() -> Value {
    json!({ "mode": "ask" })
}

fn hole(source: &str) -> Value {
    json!({ "hole": { "source": source, "look": "as_is" } })
}

/// « Demander une installation », that only asks for the date.
fn sends(more: Value) -> Value {
    let mut button = json!({ "event": REQUESTED, "values": { "wished_date": asks() } });
    for (key, value) in more.as_object().unwrap() {
        button[key] = value.clone();
    }
    json!({ "key": "request", "labels": labels("Demander une installation"),
            "component": "button", "object": DEAL, "definition": { "button": button } })
}

/// Makes it, and places it on the screen of an opportunity.
async fn placed(client: &Client, widget: Value) -> Value {
    let made = client.ok("POST", WIDGETS, widget).await;
    let version = client.ok("GET", LAYOUT, Value::Null).await["version"].clone();
    let sections = json!([{ "key": "top", "width": "full", "arrangement": "top", "content": [
        { "type": "widget", "key": "ask", "widget": made["key"], "path": [] }] }]);
    let input = json!({ "version": version, "sections": sections });
    client.ok("PUT", LAYOUT, input).await;
    made
}

/// Sets it again, between two moments when records can change.
async fn reset(client: &Client, widget: &Value, more: Value) -> (StatusCode, Value) {
    let mut input = sends(more);
    input.as_object_mut().unwrap().remove("key");
    let path = format!("{WIDGETS}/{}", id(widget));
    open(client).await;
    let answer = client.send("PUT", &path, input).await;
    close(client).await;
    answer
}

async fn deal(client: &Client, name: &str, extended: Value) -> String {
    let deal = json!({ "name": name, "assigned_user_id": null, "extended": extended });
    id(&client.ok("POST", DEALS, deal).await).to_owned()
}

/// What the page says of the button. Null if it says nothing.
async fn shown(client: &Client, deal: &str) -> Value {
    let path = format!("/widgets/screens/{DEAL}/data/ask?record={deal}");
    let data = client.ok("GET", &path, Value::Null).await;
    assert_eq!(data["type"], "button");
    data["button"].clone()
}

/// Whether the page has it at all.
async fn is_there(client: &Client, deal: &str) -> bool {
    let path = format!("/widgets/screens/{DEAL}/page?record={deal}");
    let page = client.ok("GET", &path, Value::Null).await;
    page.to_string().contains("Demander une installation")
}

async fn press_as(client: &Client, deal: &str, press: Uuid, values: Value) -> (StatusCode, Value) {
    let path = format!("/widgets/screens/{DEAL}/press/ask?record={deal}");
    let input = json!({ "id": press, "values": values });
    client.send("POST", &path, input).await
}

async fn press(client: &Client, deal: &str, values: Value) -> (StatusCode, Value) {
    press_as(client, deal, Uuid::now_v7(), values).await
}

/// The events of the tenant that were sent, the last one first.
async fn sent(client: &Client) -> Vec<Value> {
    let read = client.ok("GET", "/events?limit=100", Value::Null).await;
    let all = read.as_array().unwrap().iter();
    all.filter(|one| one["event"].as_str().unwrap().starts_with("event."))
        .cloned()
        .collect()
}

fn used_by(answer: &(StatusCode, Value)) -> Vec<&str> {
    let users = answer.1["error"]["used_by"].as_array().unwrap().iter();
    users
        .map(|one| one["labels"]["fr"].as_str().unwrap())
        .collect()
}

async fn role(client: &Client, name: &str, permissions: &[&str]) -> Value {
    let role = json!({ "name": name, "permissions": permissions });
    client.ok("POST", "/roles", role).await
}

/// Who can send the event, whatever sends it.
async fn give(client: &Client, roles: &[&Value]) -> (StatusCode, Value) {
    let events = client.ok("GET", "/schemas/events", Value::Null).await;
    let event = &events["own"][0];
    let input = json!({ "labels": event["labels"], "roles": roles });
    open(client).await;
    let path = format!("/schemas/events/{}", id(event));
    let answer = client.send("PUT", &path, input).await;
    close(client).await;
    answer
}

async fn remove(client: &Client, role: &str) -> (StatusCode, Value) {
    open(client).await;
    let answer = client.send("DELETE", role, Value::Null).await;
    close(client).await;
    answer
}

fn role_path(role: &Value) -> String {
    format!("/roles/{}", id(role))
}

#[sqlx::test(migrations = false)]
async fn a_button_sends_its_event_and_nothing_else(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let values = json!({
        "wished_date": asks(),
        "size": copy("record.extended.size"),
        "title": { "mode": "text", "text": [{ "text": "Installer " }, hole("record.fields.name")] },
        "origin": constant(json!("Fiche")),
    });
    placed(&recette, sends(json!({ "values": values }))).await;
    close(&recette).await;
    let usine = deal(&recette, "Usine", json!({ "size": 12 })).await;
    let before = recette
        .ok("GET", &format!("{DEALS}/{usine}"), Value::Null)
        .await;

    let button = shown(&recette, &usine).await;
    assert_eq!(
        (&button["met"], &button["confirm"]),
        (&json!(true), &json!(false))
    );
    let asked = button["asks"].as_array().unwrap();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0]["key"], "wished_date");

    // It only leaves with fields that are right, and says which one is not.
    for (values, field, reason) in [
        (json!({}), "extended.wished_date", "required"),
        (
            json!({ "wished_date": "demain" }),
            "extended.wished_date",
            "date_expected",
        ),
        (
            json!({ "wished_date": "2027-03-01", "origin": "Ailleurs" }),
            "extended.origin",
            "unknown_property",
        ),
    ] {
        let answer = press(&recette, &usine, values).await;
        assert_eq!(why(&answer), refusal(422, field, reason));
    }
    assert_eq!(sent(&recette).await.len(), 0);

    let once = Uuid::now_v7();
    let date = json!({ "wished_date": "2027-03-01" });
    // Two clicks at once, then the same again: the browser did not hear the answer.
    let (first, second) = tokio::join!(
        press_as(&recette, &usine, once, date.clone()),
        press_as(&recette, &usine, once, date.clone()),
    );
    let third = press_as(&recette, &usine, once, date.clone()).await;
    for answer in [first, second, third] {
        assert_eq!(answer.0, StatusCode::NO_CONTENT, "{}", answer.1);
    }
    let all = sent(&recette).await;
    assert_eq!(all.len(), 1, "{all:?}");
    assert_eq!(all[0]["event"], "event.installation.installation_requested");
    let path = format!("/events/{}", id(&all[0]));
    let told = recette.ok("GET", &path, Value::Null).await.to_string();
    for part in [
        usine.as_str(),
        "Installer Usine",
        "Fiche",
        "2027-03-01",
        "Claire",
    ] {
        assert!(told.contains(part), "{part}: {told}");
    }
    let after = recette
        .ok("GET", &format!("{DEALS}/{usine}"), Value::Null)
        .await;
    assert_eq!(after, before);
    // Another click is another request.
    assert_eq!(press(&recette, &usine, date.clone()).await.0, 204);
    assert_eq!(sent(&recette).await.len(), 2);
    // The id of a click is never that of another record.
    let bureau = deal(&recette, "Bureau", json!({})).await;
    let answer = press_as(&recette, &bureau, once, date.clone()).await;
    assert_eq!(why(&answer), refusal(409, "-", "record_changed"));

    // What the settings give can be refused too: the person is told of what.
    let minus = deal(&recette, "Moins", json!({ "size": -3 })).await;
    let answer = press(&recette, &minus, date.clone()).await;
    assert_eq!(why(&answer), refusal(409, "-", "button_value_refused"));
    assert_eq!(answer.1["error"]["name"]["fr"], "Taille");

    // Nobody presses it from an archived record.
    recette
        .ok("POST", &format!("{DEALS}/{usine}/archive"), Value::Null)
        .await;
    assert_eq!(shown(&recette, &usine).await, Value::Null);
    assert_eq!(press(&recette, &usine, date).await.0, 404);
    assert_eq!(sent(&recette).await.len(), 2);
}

#[sqlx::test(migrations = false)]
async fn a_button_asks_and_says_why_it_waits(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let sized = json!({ "type": "field", "field": "extended.size", "is": "filled" });
    let guard = json!({ "labels": labels("Avec une taille"), "object": DEAL,
        "definition": { "matching": "all", "conditions": [sized] } });
    let guard = recette.ok("POST", "/guards", guard).await;
    let question = json!([{ "text": "Demander une installation pour " },
                          hole("record.fields.name"), { "text": " ?" }]);
    let set = json!({ "guard": guard["key"], "otherwise": labels("Il manque une taille."),
        "confirm": true, "question": question, "values": { "wished_date": constant(json!("2027-03-01")) } });
    let made = placed(&recette, sends(set.clone())).await;
    close(&recette).await;
    let usine = deal(&recette, "Usine", json!({})).await;

    let button = shown(&recette, &usine).await;
    assert_eq!(button["met"], false);
    assert_eq!(button["otherwise"]["fr"], "Il manque une taille.");
    let answer = press(&recette, &usine, json!({})).await;
    assert_eq!(why(&answer), refusal(409, "-", "condition_unmet"));
    assert_eq!(
        answer.1["error"]["otherwise"]["fr"],
        "Il manque une taille."
    );

    let atelier = deal(&recette, "Atelier", json!({ "size": 4 })).await;
    let button = shown(&recette, &atelier).await;
    assert_eq!(button["met"], true);
    assert_eq!(button["otherwise"], Value::Null);
    assert_eq!(button["confirm"], true);
    let asked = "Demander une installation pour Atelier ?";
    assert_eq!(button["question"], asked);
    assert_eq!(button["asks"], json!([]));
    // Nothing is told of the question until someone says yes.
    assert_eq!(sent(&recette).await.len(), 0);
    assert_eq!(press(&recette, &atelier, json!({})).await.0, 204);
    assert_eq!(sent(&recette).await.len(), 1);

    // What it relies on stays.
    open(&recette).await;
    let answer = recette
        .send("DELETE", &format!("/guards/{}", id(&guard)), Value::Null)
        .await;
    close(&recette).await;
    assert_eq!(why(&answer).2, "setting_used");
    // Without the confirmation, no question is kept.
    let mut plain = set;
    plain["confirm"] = json!(false);
    let saved = reset(&recette, &made, plain).await.1;
    assert_eq!(saved["definition"]["button"]["question"], Value::Null);
}

#[sqlx::test(migrations = false)]
async fn a_button_is_set_right(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let on = |field: &str| format!("definition.button.{field}");
    for (set, field, reason) in [
        (json!({ "event": "" }), "event", "required"),
        (
            json!({ "event": "m_installation.event:installation.gone" }),
            "event",
            "unknown_business_event",
        ),
        (
            json!({ "values": { "wished_date": asks(), "gone": asks() } }),
            "values.gone",
            "unknown_property",
        ),
        (
            json!({ "values": { "wished_date": constant(json!("demain")) } }),
            "values.wished_date",
            "date_expected",
        ),
        (
            json!({ "values": { "wished_date": copy("record.extended.size") } }),
            "values.wished_date",
            "button_value_unsuited",
        ),
        (
            json!({ "values": { "wished_date": { "mode": "text", "text": [{ "text": "x" }] } } }),
            "values.wished_date",
            "button_value_unsuited",
        ),
        (
            json!({ "confirm": true, "question": [{ "text": "Sûr de " }, hole("record.fields.gone")] }),
            "question[1]",
            "unknown_source",
        ),
    ] {
        let answer = recette.send("POST", WIDGETS, sends(set)).await;
        assert_eq!(
            why(&answer),
            refusal(422, &on(field), reason),
            "{}",
            answer.1
        );
    }
    let mut nothing = sends(json!({}));
    nothing["definition"] = json!({});
    let answer = recette.send("POST", WIDGETS, nothing).await;
    let expected = refusal(422, "definition.button", "button_needed");
    assert_eq!(why(&answer), expected);

    // Its module has to need the one of the event, and to go on needing it.
    let made = placed(&recette, sends(json!({}))).await;
    let events = recette.ok("GET", "/schemas/events", Value::Null).await;
    let event = &events["own"][0];
    assert_eq!(
        event["sent_by"][0]["labels"]["fr"],
        "Demander une installation"
    );
    let sales = format!("{MODULES}/sales");
    let answer = recette.send("PUT", &sales, change("Ventes", &[])).await;
    assert_eq!(answer.0, 409, "{}", answer.1);
    let answer = recette
        .send(
            "DELETE",
            &format!("/schemas/events/{}", id(event)),
            Value::Null,
        )
        .await;
    assert_eq!(why(&answer), refusal(409, "-", "setting_used"));
    assert_eq!(used_by(&answer), ["Demander une installation"]);
    recette
        .ok("PUT", LAYOUT, json!({ "version": recette.ok("GET", LAYOUT, Value::Null).await["version"], "sections": [] }))
        .await;
    recette
        .ok("DELETE", &format!("{WIDGETS}/{}", id(&made)), Value::Null)
        .await;
    recette.ok("PUT", &sales, change("Ventes", &[])).await;
    let answer = recette.send("POST", WIDGETS, sends(json!({}))).await;
    let expected = refusal(422, "definition.button.event", "event_out_of_reach");
    assert_eq!(why(&answer), expected);
}

#[sqlx::test(migrations = false)]
async fn a_button_is_for_the_roles_that_its_event_names(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let (read, write) = ("m_sales:deal.read", "m_sales:deal.write");
    let sellers = role(&recette, "Vendeur", &[read, write]).await;
    let leads = role(&recette, "Responsable", &[read]).await;
    let strangers = role(&recette, "Étranger", &[]).await;
    let seller = join_as(&recette, "hugo", &sellers["id"]).await;
    let lead = join_as(&recette, "lea", &leads["id"]).await;
    let stranger = join_as(&recette, "max", &strangers["id"]).await;
    placed(&recette, sends(json!({}))).await;
    close(&recette).await;
    let usine = deal(&recette, "Usine", json!({})).await;
    let date = json!({ "wished_date": "2027-03-01" });

    // Without any role: whoever can change the record.
    assert!(is_there(&seller, &usine).await && !is_there(&lead, &usine).await);
    assert_eq!(shown(&lead, &usine).await, Value::Null);
    assert_eq!(press(&seller, &usine, date.clone()).await.0, 204);
    assert_eq!(press(&lead, &usine, date.clone()).await.0, 403);

    // With some, they are the ones, even if they change nothing themselves.
    let answer = give(&recette, &[&json!(Uuid::now_v7())]).await;
    assert_eq!(why(&answer), refusal(422, "roles[0]", "unknown_role"));
    let both = [&leads["id"], &strangers["id"]];
    assert_eq!(give(&recette, &both).await.0, 200);
    assert!(!is_there(&seller, &usine).await && is_there(&lead, &usine).await);
    let answer = press(&seller, &usine, date.clone()).await;
    assert_eq!(why(&answer), refusal(403, "-", "role_not_allowed"));
    assert_eq!(press(&lead, &usine, date.clone()).await.0, 204);
    let usine_path = format!("{DEALS}/{usine}");
    let before = lead.ok("GET", &usine_path, Value::Null).await;
    let update = json!({ "version": before["version"], "record": { "name": "Autre" } });
    assert_eq!(lead.status("PUT", &usine_path, update).await, 403);
    // The administrator can always do it.
    assert!(is_there(&recette, &usine).await);
    assert_eq!(press(&recette, &usine, date.clone()).await.0, 204);
    // Whoever does not see the record cannot, whatever their role.
    assert_eq!(press(&stranger, &usine, date.clone()).await.0, 403);
    assert_eq!(sent(&recette).await.len(), 3);

    // A role stays as long as an event names it.
    let answer = remove(&recette, &role_path(&leads)).await;
    assert_eq!(why(&answer), refusal(409, "-", "setting_used"));
    assert_eq!(used_by(&answer), ["Installation demandée"]);
    assert_eq!(give(&recette, &[]).await.0, 200);
    let successor = format!("{}?successor={}", role_path(&leads), id(&sellers));
    assert_eq!(remove(&recette, &successor).await.0, 204);
}

/// « Installation », on the opportunities: « Demandée » then « Faite ».
fn installation(starts: Value, transitions: Value) -> Value {
    json!({ "key": "installation", "labels": labels("Installation"), "object": DEAL,
        "definition": { "starts": starts, "steps": [
            step("asked", "Demandée", transitions), step("done", "Faite", json!([])) ] } })
}

async fn followed(client: &Client, deal: &str) -> Value {
    let path = format!("{WORKFLOWS}/records/{DEAL}/{deal}");
    client.ok("GET", &path, Value::Null).await["workflows"].clone()
}

async fn go(client: &Client, one: &Value) -> (StatusCode, Value) {
    let path = format!("{WORKFLOWS}/instances/{}/press", id(one));
    let body = json!({ "step": one["step"], "entered_at": one["entered_at"], "transition": 0 });
    client.send("POST", &path, body).await
}

#[sqlx::test(migrations = false)]
async fn a_button_of_a_step_asks_and_has_roles_too(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let (read, write) = ("m_sales:deal.read", "m_sales:deal.write");
    let sellers = role(&recette, "Vendeur", &[read, write]).await;
    let leads = role(&recette, "Responsable", &[read]).await;
    let strangers = role(&recette, "Étranger", &[]).await;
    let seller = join_as(&recette, "hugo", &sellers["id"]).await;
    let lead = join_as(&recette, "lea", &leads["id"]).await;
    let stranger = join_as(&recette, "max", &strangers["id"]).await;

    let sales = "/workflows/sales";
    let mut closes = button("Clôturer", "done");
    closes["button"]["confirm"] = json!(true);
    closes["button"]["question"] =
        json!([{ "text": "Clôturer " }, hole("record.fields.name"), { "text": " ?" }]);
    closes["button"]["roles"] = json!([Uuid::now_v7()]);
    let starts = json!([{ "event": format!("{DEAL}.created") }]);
    // The event goes on by itself, whatever the roles of the button.
    let changed = json!({ "event": format!("{DEAL}.updated"), "to": "done" });
    let set = |closes: &Value| installation(starts.clone(), json!([closes, changed]));
    let answer = recette.send("POST", sales, set(&closes)).await;
    let at = "definition.steps[0].transitions[0].button";
    let expected = refusal(422, &format!("{at}.roles[0]"), "unknown_role");
    assert_eq!(why(&answer), expected);
    closes["button"]["roles"] = json!([leads["id"], strangers["id"]]);
    let mut wrong = closes.clone();
    wrong["button"]["question"][1] = hole("record.fields.gone");
    let answer = recette.send("POST", sales, set(&wrong)).await;
    let expected = refusal(422, &format!("{at}.question[1]"), "unknown_source");
    assert_eq!(why(&answer), expected);
    recette.ok("POST", sales, set(&closes)).await;
    close(&recette).await;

    let usine = deal(&recette, "Usine", json!({})).await;
    settle(&db).await;
    let one = followed(&lead, &usine).await[0].clone();
    assert_eq!(one["buttons"][0]["question"], "Clôturer Usine ?");
    let for_seller = followed(&seller, &usine).await[0].clone();
    assert_eq!(for_seller["buttons"], json!([]));
    let answer = go(&seller, &one).await;
    assert_eq!(why(&answer), refusal(403, "-", "role_not_allowed"));
    assert!(!go(&stranger, &one).await.0.is_success());
    assert_eq!(followed(&recette, &usine).await[0]["step"], "asked");
    // Reading is enough for whoever has the role.
    let answer = go(&lead, &one).await;
    assert!(answer.0.is_success(), "{}", answer.1);
    assert_eq!(followed(&recette, &usine).await[0]["step"], "done");

    // Someone without the role still has the record go on by changing it.
    let bureau = deal(&recette, "Bureau", json!({})).await;
    settle(&db).await;
    let path = format!("{DEALS}/{bureau}");
    let before = seller.ok("GET", &path, Value::Null).await;
    let record = json!({ "name": "Bureaux", "assigned_user_id": null, "extended": {} });
    let update = json!({ "version": before["version"], "record": record });
    seller.ok("PUT", &path, update).await;
    settle(&db).await;
    assert_eq!(followed(&recette, &bureau).await[0]["step"], "done");
    // The administrator can too.
    let garage = deal(&recette, "Garage", json!({})).await;
    settle(&db).await;
    let one = followed(&recette, &garage).await[0].clone();
    assert!(go(&recette, &one).await.0.is_success());

    let answer = remove(&recette, &role_path(&leads)).await;
    assert_eq!(why(&answer), refusal(409, "-", "setting_used"));
    assert_eq!(used_by(&answer), ["Installation"]);
}

#[sqlx::test(migrations = false)]
async fn a_workflow_hears_what_a_button_sends(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    placed(&recette, sends(json!({}))).await;
    let events = recette.ok("GET", "/workflows/events", Value::Null).await;
    let mut events = events.as_array().unwrap().iter();
    let own = events.find(|one| one["name"] == "event.installation.installation_requested");
    assert_eq!(own.unwrap()["module"], "installation");
    assert_eq!(own.unwrap()["object"]["fr"], "Installation");

    let own = "event.installation.installation_requested";
    let waits = json!([{ "event": own, "to": "done" }]);
    let input = installation(json!([{ "event": own }]), waits);
    let mut gone = input.clone();
    gone["definition"]["starts"][0]["event"] = json!("event.gone");
    let answer = recette.send("POST", "/workflows/sales", gone).await;
    assert_eq!(answer.0, 422, "{}", answer.1);
    recette.ok("POST", "/workflows/sales", input).await;
    let all = recette.ok("GET", "/schemas/events", Value::Null).await;
    assert_eq!(all["own"][0]["heard_by"][0]["labels"]["fr"], "Installation");
    close(&recette).await;

    let (usine, bureau) = (
        deal(&recette, "Usine", json!({})).await,
        deal(&recette, "Bureau", json!({})).await,
    );
    settle(&db).await;
    assert_eq!(followed(&recette, &usine).await, json!([]));
    let date = json!({ "wished_date": "2027-03-01" });
    for expected in ["asked", "done"] {
        assert_eq!(press(&recette, &usine, date.clone()).await.0, 204);
        settle(&db).await;
        assert_eq!(followed(&recette, &usine).await[0]["step"], expected);
    }
    // Only the record that it was sent from.
    assert_eq!(followed(&recette, &bureau).await, json!([]));
    // The history says what had it go on, in the words of the tenant.
    let path = format!("{DEALS}/{usine}/history");
    let history = recette.ok("GET", &path, Value::Null).await.to_string();
    assert!(history.contains("Installation demandée"), "{history}");
}

/// Has the button placed there wait for its event or not.
async fn wait_for(client: &Client, more: Value) -> (StatusCode, Value) {
    open(client).await;
    let layout = client.ok("GET", LAYOUT, Value::Null).await;
    let mut sections = layout["sections"].clone();
    let placed = &mut sections[0]["content"][0];
    for (key, value) in more.as_object().unwrap() {
        placed[key] = value.clone();
    }
    let input = json!({ "version": layout["version"], "sections": sections });
    let answer = client.send("PUT", LAYOUT, input).await;
    close(client).await;
    answer
}

#[sqlx::test(migrations = false)]
async fn a_button_is_there_when_the_step_waits_for_it(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    placed(&recette, sends(json!({ "values": { "title": asks() } }))).await;
    assert_eq!(wait_for(&recette, json!({ "awaited": true })).await.0, 200);
    let usine = deal(&recette, "Usine", json!({})).await;
    // Nothing listens to it: it is always there. What its event requires is asked by itself.
    assert!(is_there(&recette, &usine).await);
    let button = shown(&recette, &usine).await;
    assert_eq!(button["asks"][0]["key"], "wished_date");
    let answer = press(&recette, &usine, json!({})).await;
    assert_eq!(
        why(&answer),
        refusal(422, "extended.wished_date", "required")
    );

    // What the event says is copied to the record as it goes on.
    let own = "event.installation.installation_requested";
    let sized = json!({ "type": "field", "field": "extended.size", "is": "filled" });
    open(&recette).await;
    let guard = json!({ "labels": labels("Avec une taille"), "object": DEAL,
        "definition": { "matching": "all", "conditions": [sized] } });
    let guard = recette.ok("POST", "/guards", guard).await;
    let waits = json!([{ "event": own, "to": "done", "guard": guard["key"],
                         "otherwise": labels("Il manque une taille.") }]);
    let mut input = installation(json!([{ "event": format!("{DEAL}.created") }]), waits);
    input["definition"]["steps"][1]["actions"] = json!([{ "key": "note",
        "service": "crm:fill_field", "context": { "object": DEAL, "field": "extended.note" },
        "values": { "record": link("record"),
            "value": copy("arrived.installation.installation_requested.extended.title") } }]);
    let made = recette.send("POST", "/workflows/sales", input).await;
    assert!(made.0.is_success(), "{}", made.1);
    close(&recette).await;
    // This one was there before the workflow: nothing waits for its event.
    assert!(!is_there(&recette, &usine).await);
    let date = json!({ "wished_date": "2027-03-01", "title": "Avant l'été" });
    let answer = press(&recette, &usine, date.clone()).await;
    assert_eq!(why(&answer), refusal(409, "-", "not_awaited"));

    let bureau = deal(&recette, "Bureau", json!({})).await;
    settle(&db).await;
    assert!(is_there(&recette, &bureau).await);
    // The workflow would refuse it: nothing leaves, and the person is told why.
    let answer = press(&recette, &bureau, date.clone()).await;
    assert_eq!(why(&answer), refusal(409, "-", "condition_unmet"));
    assert_eq!(
        answer.1["error"]["otherwise"]["fr"],
        "Il manque une taille."
    );
    assert_eq!(sent(&recette).await.len(), 0);

    let atelier = deal(&recette, "Atelier", json!({ "size": 4 })).await;
    settle(&db).await;
    assert_eq!(press(&recette, &atelier, date.clone()).await.0, 204);
    settle(&db).await;
    assert_eq!(followed(&recette, &atelier).await[0]["step"], "done");
    let path = format!("{DEALS}/{atelier}");
    let after = recette.ok("GET", &path, Value::Null).await;
    assert_eq!(after["extended"]["note"], "Avant l'été", "{after}");
    // The last step waits for nothing.
    assert!(!is_there(&recette, &atelier).await);

    // Always there, if the page says so.
    assert_eq!(wait_for(&recette, json!({ "awaited": false })).await.0, 200);
    assert!(is_there(&recette, &atelier).await);
    assert_eq!(press(&recette, &atelier, date).await.0, 204);
    // Who can press it is not for the page to say.
    let roles = json!({ "roles": [Uuid::now_v7()] });
    let answer = wait_for(&recette, roles).await;
    assert_eq!(why(&answer).2, "unsuited_setting");
}

/// Before the right was that of the event, each button had its own.
#[sqlx::test(migrations = false)]
async fn the_roles_of_the_buttons_go_to_their_event(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let (one, two) = (Uuid::now_v7(), Uuid::now_v7());
    placed(&recette, sends(json!({}))).await;
    let other = json!({ "key": "again", "labels": labels("Encore"), "component": "button",
        "object": DEAL, "definition": { "button": { "event": REQUESTED } } });
    recette.ok("POST", WIDGETS, other).await;
    let inside = inside(&pool, "Recette").await;
    let mut tx = inside.begin().await.unwrap();
    sqlx::query(
        "SELECT set_config('app.operation_id', $1, true), set_config('app.actor', 'migration', true)",
    )
    .bind(Uuid::now_v7().to_string())
    .execute(&mut *tx)
    .await
    .unwrap();
    for (key, role) in [("request", one), ("again", two)] {
        sqlx::query(
            "UPDATE widgets.widgets SET definition =
                 jsonb_set(definition, '{button,roles}', jsonb_build_array($2::text))
             WHERE key = $1",
        )
        .bind(key)
        .bind(role)
        .execute(&mut *tx)
        .await
        .unwrap();
    }
    let migration = include_str!("../../../modules/widgets/migrations/0007_rights_of_events.sql");
    sqlx::raw_sql(migration).execute(&mut *tx).await.unwrap();
    tx.commit().await.unwrap();
    let events = recette.ok("GET", "/schemas/events", Value::Null).await;
    assert_eq!(events["own"][0]["roles"], json!([one, two]));
    let widgets = recette.ok("GET", WIDGETS, Value::Null).await.to_string();
    assert!(!widgets.contains(&one.to_string()), "{widgets}");
}

#[sqlx::test(migrations = false)]
async fn a_button_goes_with_its_module(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette) = ready(&db).await;
    let claire = &norelia.client;
    let leads = role(&recette, "Responsable", &["m_sales:deal.read"]).await;
    let set = json!({ "confirm": true, "question": [{ "text": "Vraiment ?" }] });
    let made = placed(&recette, sends(set)).await;
    let mut closes = button("Clôturer", "done");
    closes["button"]["roles"] = json!([leads["id"]]);
    let starts = json!([{ "event": "event.installation.installation_requested" }]);
    let workflow = installation(starts, json!([closes]));
    recette.ok("POST", "/workflows/sales", workflow).await;
    assert_eq!(give(&recette, &[&leads["id"]]).await.0, 200);
    let base = copy["version"]["number"].as_i64().unwrap();
    put(claire, &copy, base + 1).await;
    let path = format!("{WIDGETS}/{}", id(&made));
    let there = claire.ok("GET", &path, Value::Null).await;
    assert_eq!(there["definition"], made["definition"]);
    // The roles go with the versions too.
    let roles = claire.ok("GET", "/roles", Value::Null).await;
    assert!(roles.to_string().contains(id(&leads)), "{roles}");
    let events = claire.ok("GET", "/schemas/events", Value::Null).await;
    assert_eq!(events["own"][0]["roles"], json!([leads["id"]]));
    let workflows = claire.ok("GET", WORKFLOWS, Value::Null).await;
    let button = &workflows[0]["definition"]["steps"][0]["transitions"][0]["button"];
    assert_eq!(button["roles"], json!([leads["id"]]));

    // Put away with its module, it comes back as it was.
    record(claire, "Toiture").await;
    open(&recette).await;
    delete(&recette, SALES).await;
    apply(&norelia, &copy, &recette, "keep").await;
    open(&recette).await;
    let left = recette.ok("GET", WIDGETS, Value::Null).await;
    assert!(!left.to_string().contains(id(&made)), "{left}");
    recette
        .ok("POST", &format!("{SALES}/restore"), Value::Null)
        .await;
    let back = recette.ok("GET", WIDGETS, Value::Null).await;
    let mut back = back.as_array().unwrap().iter();
    let back = back.find(|one| one["key"] == made["key"]).unwrap();
    assert_eq!(back["definition"], made["definition"]);
    let layout = recette.ok("GET", LAYOUT, Value::Null).await;
    assert!(layout.to_string().contains("\"ask\""), "{layout}");
}

/// Settings that come from elsewhere can name a role that is not there: the button opens
/// for nobody else.
#[sqlx::test(migrations = false)]
async fn a_role_that_is_missing_opens_nothing(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let (read, write) = ("m_sales:deal.read", "m_sales:deal.write");
    let sellers = role(&recette, "Vendeur", &[read, write]).await;
    let leads = role(&recette, "Responsable", &[read]).await;
    let seller = join_as(&recette, "hugo", &sellers["id"]).await;
    placed(&recette, sends(json!({}))).await;
    assert_eq!(give(&recette, &[&leads["id"]]).await.0, 200);
    let usine = deal(&recette, "Usine", json!({})).await;
    let inside = inside(&pool, "Recette").await;
    for sql in [
        "ALTER TABLE kernel.roles DISABLE TRIGGER USER".to_owned(),
        format!("DELETE FROM kernel.roles WHERE id = '{}'", id(&leads)),
        "ALTER TABLE kernel.roles ENABLE TRIGGER USER".to_owned(),
    ] {
        sqlx::query(sqlx::AssertSqlSafe(sql))
            .execute(&inside)
            .await
            .unwrap();
    }
    let date = json!({ "wished_date": "2027-03-01" });
    assert!(!is_there(&seller, &usine).await);
    assert_eq!(press(&seller, &usine, date.clone()).await.0, 403);
    assert_eq!(press(&recette, &usine, date).await.0, 204);
}

#[sqlx::test(migrations = false)]
async fn an_agent_presses_it_like_the_person(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let condition =
        json!({ "type": "field", "field": "extended.size", "is": "above", "value": 10 });
    let guard = json!({ "labels": { "fr": "Grande" }, "object": DEAL, "key": "large",
        "definition": { "matching": "all", "conditions": [condition] } });
    recette.ok("POST", "/guards", guard).await;
    let more = json!({ "guard": "large", "otherwise": labels("Trop petite pour une installation"),
        "confirm": true, "question": [{ "text": "Installer " }, hole("record.fields.name")] });
    placed(&recette, sends(more)).await;
    let page = json!({ "key": "follow_up", "labels": { "fr": "Suivi" } });
    recette.ok("POST", PAGES, page).await;
    let list = json!([list("list", None)]);
    arrange(&recette, "follow_up", json!({ "in_menu": true }), list).await;
    let page = "m_sales:page:follow_up.read";
    let agent = program(&recette, &["m_sales:deal.write", page]).await;
    close(&recette).await;
    let usine = deal(&recette, "Usine", json!({ "size": 12 })).await;
    let kiosque = deal(&recette, "Kiosque", json!({ "size": 2 })).await;
    let views = read(&agent, "").await;
    let view = views["views"][0]["name"].as_str().unwrap();
    let record = |id: &str| format!("/v1/views/{view}/records/{id}");

    let opened = agent.ok("GET", &record(&usine), Value::Null).await;
    assert_eq!(actions(&opened), ["edit", "button_ask"]);
    assert_eq!(opened["actions"][1]["label"], "Demander une installation");
    let ask = format!("{}/actions/button_ask", record(&usine));
    let told = agent.ok("GET", &ask, Value::Null).await;
    assert_eq!(told["confirmation"], "Installer Usine");
    assert_eq!(parameters(&told), json!({ "extended.wished_date*": null }));
    let doing = json!({ "values": { "extended.origin": "Ailleurs" } });
    let (_, answer) = agent.send("POST", &ask, doing).await;
    let wrong = [
        "extended.origin: unknown_parameter",
        "extended.wished_date: required",
    ];
    assert_eq!(errors(&answer["error"]), wrong);
    assert_eq!(sent(&recette).await.len(), 0);

    let doing = json!({ "values": { "extended.wished_date": "2027-03-01" },
        "request": told["request"] });
    let done = agent.ok("POST", &ask, doing.clone()).await;
    assert_eq!((&done["view"], &done["key"]), (&json!(view), &json!(usine)));
    assert_eq!(agent.ok("POST", &ask, doing.clone()).await, done);
    assert_eq!(sent(&recette).await.len(), 1);

    // The same sentence as on the screen.
    let opened = agent.ok("GET", &record(&kiosque), Value::Null).await;
    assert_eq!(actions(&opened), ["edit", "!button_ask"]);
    let why = &opened["actions"][1]["unavailable"];
    assert_eq!(why["reason"], "condition_unmet");
    assert_eq!(why["text"], "Trop petite pour une installation");
    let ask = format!("{}/actions/button_ask", record(&kiosque));
    let (status, answer) = agent
        .send("POST", &ask, json!({ "values": doing["values"] }))
        .await;
    assert_eq!(
        (status.as_u16(), &answer["error"]["reason"]),
        (409, &why["reason"])
    );
    assert_eq!(sent(&recette).await.len(), 1);
}
