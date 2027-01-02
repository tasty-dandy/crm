//! The forms that anyone can fill in: what a visitor can do, what is told to them, and what
//! their answers make. Nobody waits here: the pages are sealed straight with the time that
//! they would have.

use std::time::{Duration, Instant};

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{HeaderMap, Request};
use chrono::Utc;
use crm_kernel::Db;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

use crate::common::{Client, app, db, inside};
use crate::copies::Company;
use crate::merging::merge;
use crate::modules::{MODULES, module, refusal, why};
use crate::modules_building::parameter;
use crate::modules_fields::given;
use crate::modules_lists::{act, wrongs};
use crate::modules_menus::{element, menu};
use crate::modules_view::{column, found, section, value};
use crate::objects::{add, close, field, id, object, ready as with_deals, schema_of};
use crate::removal::apply;
use crate::views::program;
use crate::workflow_actions::{constant, labels, link, settle};

pub const FORMS: &str = "/public_forms/forms";
pub const LEAD: &str = "m_sales:lead";
/// Its name in the schemas.
const TARGET: &str = "m_sales.lead";
const LEADS: &str = "/records/sales/lead";
const TASKS: &str = "/records/sales/task";
const SUBMITTED: &str = "event.sales.contact_submitted";

/// « Ventes » has leads, found by their e-mail, and tasks.
pub async fn leads(db: &Db) -> (Company, Value, Client) {
    let (norelia, copy, recette) = with_deals(db).await;
    add(&recette, "sales", object("lead", "Lead", "Leads")).await;
    add(&recette, "sales", object("task", "Tâche", "Tâches")).await;
    let fields = schema_of(&recette, TARGET).await;
    let mut email = field("email", "E-mail", "text");
    email["norm"] = json!("schemas.email");
    let mut status = field("status", "Statut", "list");
    status["new_list"] = json!({ "labels": { "fr": "Statuts" }, "tree": false });
    let mut message = field("message", "Message", "text");
    message["format"] = json!("multiline");
    let mut secret = field("secret", "Secret", "text");
    secret["masked"] = json!(true);
    let mut owner = field("owner", "Opportunité", "link");
    owner["target"] = json!("m_sales.deal");
    for one in [
        email,
        field("city", "Ville", "text"),
        field("size", "Effectif", "number"),
        status,
        message,
        secret,
        owner,
    ] {
        recette.ok("POST", &fields, one).await;
    }
    let lists = recette.ok("GET", "/schemas/lists", Value::Null).await;
    let mut lists = lists.as_array().unwrap().iter();
    let statuses = lists.find(|list| list["labels"]["fr"] == "Statuts");
    let statuses = statuses.unwrap()["key"].as_str().unwrap();
    for (key, name) in [("cold", "Froid"), ("hot", "Chaud"), ("lost", "Perdu")] {
        let value = json!({ "key": key, "labels": { "fr": name }, "parent_id": null });
        let path = format!("/schemas/lists/{statuses}/values");
        recette.ok("POST", &path, value).await;
    }
    let rule = json!({ "key": "email", "labels": { "fr": "E-mail identique" },
        "fields": ["extended.email"], "loose": false });
    let path = format!("/schemas/tables/{TARGET}/duplicate_rules");
    recette.ok("POST", &path, rule).await;
    (norelia, copy, recette)
}

pub fn question(field: &str, required: bool) -> Value {
    json!({ "field": field, "required": required })
}

/// « Contact », that asks for a name, an e-mail, a city and a message.
pub fn contact(changes: Value) -> Value {
    let mut form = json!({ "labels": { "fr": "Contact", "en": "Contact us" }, "object": LEAD,
        "rule": "email",
        "questions": [question("name", true), question("extended.email", true),
                      question("extended.city", false), question("extended.message", false)],
        "presets": { "extended.status": "cold" } });
    for (key, value) in changes.as_object().unwrap() {
        form[key] = value.clone();
    }
    form
}

pub async fn make(client: &Client, form: Value) -> Value {
    let input = json!({ "module": "sales", "key": "contact", "form": form });
    client.ok("POST", FORMS, input).await
}

pub fn at(form: &Value, what: &str) -> String {
    format!("{FORMS}/{}{what}", id(form))
}

pub async fn set_open(client: &Client, form: &Value, open: bool) -> Value {
    client
        .ok("PUT", &at(form, "/opening"), json!({ "open": open }))
        .await
}

/// Someone who knows the address of a form, and nothing else.
pub struct Visitor {
    db: Db,
    app: Router,
    form: Uuid,
    token: String,
}

pub struct Answer {
    pub status: u16,
    headers: HeaderMap,
    pub body: Value,
}

impl Visitor {
    pub async fn of(db: &Db, client: &Client, form: &Value) -> Self {
        let address = client.ok("GET", &at(form, "/address"), Value::Null).await;
        Self {
            db: db.clone(),
            app: app(db),
            form: id(form).parse().unwrap(),
            token: address["token"].as_str().unwrap().to_owned(),
        }
    }

    async fn ask(&self, method: &str, body: impl Into<Body>) -> Answer {
        let uri = format!("/api/incoming/public_forms/{}", self.token);
        let request = Request::builder().method(method).uri(uri);
        let request = request.body(body.into()).unwrap();
        let response = self.app.clone().oneshot(request).await.unwrap();
        let (status, headers) = (response.status().as_u16(), response.headers().clone());
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        Answer {
            status,
            headers,
            body,
        }
    }

    pub async fn read(&self) -> Value {
        let answer = self.ask("GET", Body::empty()).await;
        assert_eq!(answer.status, 200, "{}", answer.body);
        answer.body
    }

    /// As the page was given this long ago.
    fn seal(&self, age: chrono::Duration) -> String {
        let at = (Utc::now() - age).timestamp_millis();
        let seal = json!({ "id": Uuid::now_v7(), "at": at });
        self.db.seal(self.form, &seal.to_string()).unwrap()
    }

    pub fn page(&self, answers: Value) -> Value {
        json!({ "seal": self.seal(chrono::Duration::minutes(1)), "answers": answers,
                "language": "fr", "page": "https://www.example.com/contact?who=claire" })
    }

    pub async fn send(&self, page: &Value) -> Answer {
        self.ask("POST", page.to_string()).await
    }

    /// Answers, and everything that follows is done.
    pub async fn sends(&self, answers: Value) {
        let answer = self.send(&self.page(answers)).await;
        assert_eq!(
            (answer.status, &answer.body),
            (200, &json!({ "sent": true }))
        );
        settle(&self.db).await;
    }
}

pub async fn records(client: &Client, path: &str) -> Vec<Value> {
    let page = client.ok("GET", path, Value::Null).await;
    let mut all = Vec::new();
    for item in page["items"].as_array().unwrap() {
        let path = format!("{path}/{}", id(item));
        all.push(client.ok("GET", &path, Value::Null).await);
    }
    all
}

/// What the history of a record says of the event of a form, the last one first.
pub async fn submitted(client: &Client, lead: &Value) -> Vec<Value> {
    let path = format!("{LEADS}/{}/history", id(lead));
    let history = client.ok("GET", &path, Value::Null).await;
    let events = history.as_array().unwrap().iter();
    events
        .filter(|one| one["kind"] == SUBMITTED)
        .cloned()
        .collect()
}

pub async fn deposits(client: &Client, form: &Value) -> Vec<Value> {
    let page = client.ok("GET", &at(form, "/deposits"), Value::Null).await;
    page["items"].as_array().unwrap().clone()
}

async fn refused(client: &Client, form: &Value) -> Value {
    let address = client.ok("GET", &at(form, "/address"), Value::Null).await;
    address["refused"].clone()
}

fn claire() -> Value {
    json!({ "name": "Claire Morvan", "extended.email": "claire@example.com" })
}

#[sqlx::test(migrations = false)]
async fn a_visitor_makes_a_record_then_completes_it(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = leads(&db).await;
    for target in [TARGET, "m_sales.task"] {
        let fields = schema_of(&recette, target).await;
        let mut code = field("code", "Code", "text");
        code["numbered"] = json!(true);
        recette.ok("POST", &fields, code).await;
    }
    // Nobody is asked for what the CRM gives.
    let asked = contact(json!({ "questions": [question("name", true),
        question("extended.email", true), question("extended.code", false)] }));
    let input = json!({ "module": "sales", "key": "contact", "form": asked });
    let answer = recette.send("POST", FORMS, input).await;
    assert!(answer.0.is_client_error(), "{answer:?}");
    let form = make(&recette, contact(json!({}))).await;
    assert_eq!((&form["open"], &form["lacks"]), (&json!(false), &json!([])));
    set_open(&recette, &form, true).await;
    // « Froid » becomes « Chaud », and someone has something to do.
    let guard = json!({ "labels": labels("Froid"), "object": LEAD, "definition": {
        "matching": "all", "conditions": [
            { "type": "field", "field": "extended.status", "is": "is", "value": "cold" }] } });
    recette.ok("POST", "/guards", guard).await;
    let heat = json!({ "key": "heat", "service": "crm:fill_field",
        "context": { "object": LEAD, "field": "extended.status" },
        "values": { "record": link("record"), "value": constant(json!("hot")) },
        "succeeded": { "to": "call" } });
    let call = json!({ "key": "call", "service": "crm:create_record",
        "context": { "object": "m_sales:task" },
        "values": { "name": constant(json!("Rappeler")) } });
    let automation = json!({ "key": "warm", "labels": labels("Réchauffer"), "object": LEAD,
        "definition": { "starts": [{ "event": SUBMITTED, "guard": "froid" }],
                        "boxes": [heat, call] } });
    let path = "/workflows/module-automations/sales";
    recette.ok("POST", path, automation).await;
    // The form knows what listens to it.
    let all = recette.ok("GET", FORMS, Value::Null).await;
    assert_eq!(all[0]["heard_by"][0]["labels"]["fr"], "Réchauffer");

    close(&recette).await;
    let visitor = Visitor::of(&db, &recette, &form).await;
    visitor.sends(claire()).await;
    let found = records(&recette, LEADS).await;
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["name"], "Claire Morvan");
    assert_eq!(found[0]["extended"]["email"], "claire@example.com");
    assert_eq!(found[0]["extended"]["status"], "hot");
    assert_eq!(found[0]["extended"]["code"], "L-00001");
    let task = &records(&recette, TASKS).await[0];
    assert_eq!(task["name"], "Rappeler");
    assert_eq!(task["extended"]["code"], "T-00001");
    assert_eq!(submitted(&recette, &found[0]).await.len(), 1);

    // Back again: what is there stays, what is empty is filled in.
    let again = json!({ "name": "C. Morvan", "extended.email": " Claire@Example.com ",
                        "extended.city": "Lyon", "extended.message": "Bonjour\nEncore" });
    visitor.sends(again).await;
    let found = records(&recette, LEADS).await;
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["name"], "Claire Morvan");
    assert_eq!(found[0]["extended"]["city"], "Lyon");
    assert_eq!(found[0]["extended"]["message"], "Bonjour\nEncore");
    // « Chaud » is neither put back to « Froid », nor does it have anything else done.
    assert_eq!(found[0]["extended"]["status"], "hot");
    assert_eq!(records(&recette, TASKS).await.len(), 1);

    // Each time, all that was answered is told, even what changed nothing.
    let events = submitted(&recette, &found[0]).await;
    assert_eq!(events.len(), 2);
    let told = events[0]["sent"].to_string();
    for word in ["C. Morvan", "Lyon", "https://www.example.com/contact"] {
        assert!(told.contains(word), "{word}: {told}");
    }
    assert!(!told.contains("who=claire"), "{told}");

    let came = deposits(&recette, &form).await;
    let states: Vec<_> = came.iter().map(|one| &one["state"]).collect();
    assert_eq!(states, ["found", "created"]);
    assert_eq!(
        (&came[0]["filled"], &came[1]["filled"]),
        (&json!(2), &json!(0))
    );
    assert_eq!(came[0]["from"], "C. Morvan");
    assert_eq!(came[0]["record"]["name"], "Claire Morvan");
}

#[sqlx::test(migrations = false)]
async fn a_form_tells_nothing_but_its_questions(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = leads(&db).await;
    let changes = json!({
        "questions": [
            { "field": "name", "labels": { "fr": "Votre nom" }, "help": { "fr": "Complet" },
              "required": true },
            question("extended.email", true), question("extended.status", false)],
        "presets": { "extended.city": "Une ville secrète" },
        "languages": ["en"], "closed": { "fr": "Revenez lundi" },
        "consent": { "text": { "fr": "J'accepte", "en": "I agree" }, "required": true } });
    let form = make(&recette, contact(changes)).await;
    let visitor = Visitor::of(&db, &recette, &form).await;
    let closed = visitor.read().await;
    assert_eq!(
        (&closed["open"], &closed["seal"]),
        (&json!(false), &Value::Null)
    );
    assert_eq!(closed["closed"]["fr"], "Revenez lundi");
    assert_eq!(closed["questions"], json!([]));
    let answer = visitor.send(&visitor.page(claire())).await;
    assert_eq!(
        (answer.status, &answer.body["error"]["code"]),
        (409, &json!("closed"))
    );

    set_open(&recette, &form, true).await;
    let shown = visitor.read().await;
    assert_eq!(shown["languages"], json!(["fr", "en"]));
    assert_eq!(shown["questions"][0]["labels"]["fr"], "Votre nom");
    assert_eq!(shown["questions"][0]["help"]["fr"], "Complet");
    assert_eq!(shown["questions"][1]["format"], "email");
    let choices = shown["questions"][2]["choices"].as_array().unwrap();
    let keys: Vec<_> = choices.iter().map(|one| &one["key"]).collect();
    assert_eq!(keys, ["cold", "hot", "lost"]);
    // Neither where it goes, nor what it gives, nor what the rule is.
    let text = shown.to_string();
    for secret in ["sales", "secrète", "rule", "event", "Norelia", "sites"] {
        assert!(!text.contains(secret), "{secret}: {text}");
    }
    assert!(shown["seal"].is_string());

    // Everything that is wrong is told at once, each with its question, and nothing is kept.
    let wrong = json!({ "name": " ", "extended.email": "claire", "extended.status": "other" });
    let answer = visitor.send(&visitor.page(wrong)).await;
    assert_eq!(answer.status, 422);
    let fields = answer.body["error"]["fields"].as_object().unwrap();
    assert_eq!(fields["name"]["reason"], "required");
    assert_eq!(fields["extended.status"]["reason"], "unknown_value");
    assert_eq!(fields["consent"]["reason"], "required");
    assert!(fields.contains_key("extended.email"));
    // What is not asked is not listened to.
    close(&recette).await;
    let mut page = visitor.page(claire());
    page["consent"] = json!(true);
    page["language"] = json!("en");
    page["answers"]["extended.size"] = json!(3);
    page["answers"]["extended.secret"] = json!("x");
    assert_eq!(visitor.send(&page).await.status, 200);
    settle(&db).await;
    let found = records(&recette, LEADS).await;
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["extended"]["size"], Value::Null);
    assert_eq!(found[0]["extended"]["city"], "Une ville secrète");
    // What they agreed to, as they read it.
    let told = submitted(&recette, &found[0]).await[0]["sent"].to_string();
    assert!(told.contains("I agree"), "{told}");
}

#[sqlx::test(migrations = false)]
async fn whoever_sends_learns_nothing_of_the_records(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = leads(&db).await;
    let form = make(&recette, contact(json!({}))).await;
    set_open(&recette, &form, true).await;
    close(&recette).await;
    let visitor = Visitor::of(&db, &recette, &form).await;
    visitor.sends(claire()).await;

    // Someone known, someone new, a robot and a page sent twice: the same words.
    let mut new = claire();
    new["extended.email"] = json!("paul@example.com");
    let mut robot = visitor.page(claire());
    robot["fax"] = json!("0102030405");
    let mut fast = visitor.page(claire());
    fast["seal"] = json!(visitor.seal(chrono::Duration::milliseconds(500)));
    let mut forged = visitor.page(claire());
    forged["seal"] = json!("00".repeat(60));
    let twice = visitor.page(new.clone());
    let mut times = Vec::new();
    for page in [
        &visitor.page(claire()),
        &twice,
        &twice,
        &robot,
        &fast,
        &forged,
    ] {
        let start = Instant::now();
        let answer = visitor.send(page).await;
        times.push(start.elapsed());
        assert_eq!((answer.status, answer.body), (200, json!({ "sent": true })));
        assert_eq!(answer.headers["cache-control"], "no-store");
    }
    // Never sooner than the end of a step, whatever was done.
    assert!(
        times.iter().all(|time| *time >= Duration::from_millis(250)),
        "{times:?}"
    );
    settle(&db).await;
    assert_eq!(records(&recette, LEADS).await.len(), 2);
    assert_eq!(deposits(&recette, &form).await.len(), 3);
    let robots = refused(&recette, &form).await;
    assert_eq!(
        (&robots["lately"], &robots["last_reason"]),
        (&json!(3), &json!("robot"))
    );

    // The page is too old: it asks for another one, and its text stays there.
    let mut old = visitor.page(claire());
    old["seal"] = json!(visitor.seal(chrono::Duration::days(8)));
    let answer = visitor.send(&old).await;
    assert_eq!(
        (answer.status, &answer.body["error"]["code"]),
        (409, &json!("expired"))
    );

    // An address that leads nowhere, and that of something else.
    let nowhere = Visitor {
        token: "whk_nothing".to_owned(),
        ..visitor
    };
    for method in ["GET", "POST"] {
        let page = nowhere.page(claire()).to_string();
        let answer = nowhere.ask(method, page).await;
        assert_eq!(answer.status, 404);
        assert_eq!(answer.body, json!({ "error": { "code": "not_found" } }));
    }
}

#[sqlx::test(migrations = false)]
async fn too_much_is_refused_and_text_stays_text(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = leads(&db).await;
    let form = make(&recette, contact(json!({}))).await;
    set_open(&recette, &form, true).await;
    close(&recette).await;
    let visitor = Visitor::of(&db, &recette, &form).await;
    let text = "<script>alert(1)</script> {{name}} =1+1";
    let mut answers = claire();
    answers["extended.message"] = json!(text);
    visitor.sends(answers).await;
    let found = records(&recette, LEADS).await;
    assert_eq!(found[0]["extended"]["message"], text);

    let answer = visitor.ask("POST", "x".repeat(300 * 1024)).await;
    assert_eq!(answer.status, 413);
    for body in ["", "[]", "{", r#"{ "seal": 3 }"#] {
        assert_eq!(visitor.ask("POST", body).await.status, 400, "{body}");
    }
    let mut long = claire();
    long["extended.message"] = json!("x".repeat(20_000));
    let answer = visitor.send(&visitor.page(long)).await;
    let wrong = &answer.body["error"]["fields"]["extended.message"];
    assert_eq!((answer.status, &wrong["reason"]), (422, &json!("too_long")));
    let mut null = claire();
    null["extended.city"] = json!("a\u{0}b");
    assert_eq!(visitor.send(&visitor.page(null)).await.status, 422);
    assert_eq!(records(&recette, LEADS).await.len(), 1);
}

#[sqlx::test(migrations = false)]
async fn what_cannot_be_done_waits_and_is_asked_again(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = leads(&db).await;
    let form = make(&recette, contact(json!({}))).await;
    set_open(&recette, &form, true).await;
    let visitor = Visitor::of(&db, &recette, &form).await;
    // A new lead needs something that the form does not ask.
    let fields = schema_of(&recette, TARGET).await;
    let mut source = field("source", "Origine", "text");
    source["required"] = json!(true);
    let source = recette.ok("POST", &fields, source).await;
    let all = recette.ok("GET", FORMS, Value::Null).await;
    assert_eq!(all[0]["lacks"], json!([{ "fr": "Origine" }]));
    // Changing the settings holds nothing: what comes is told with those of the moment.
    visitor.sends(claire()).await;
    assert_eq!(records(&recette, LEADS).await.len(), 0);
    let came = deposits(&recette, &form).await;
    assert_eq!(came[0]["state"], "waiting");
    assert_eq!(came[0]["from"], "Claire Morvan");
    assert_eq!(came[0]["error"]["failure"]["field"], "source");
    // It is among all that waits.
    let blockages = recette.ok("GET", "/events/blockages", Value::Null).await;
    assert_eq!(blockages["blockages"][0]["id"], came[0]["id"]);

    source_optional(&recette, &fields, &source).await;
    close(&recette).await;
    let again = json!({ "ids": [came[0]["id"]] });
    recette.ok("POST", "/events/blockages/replay", again).await;
    settle(&db).await;
    assert_eq!(records(&recette, LEADS).await.len(), 1);
    assert_eq!(deposits(&recette, &form).await[0]["state"], "created");

    // The one that is the same is archived: another one is made, and it is told.
    let lead = records(&recette, LEADS).await.remove(0);
    let archive = format!("{LEADS}/{}/archive", id(&lead));
    recette.ok("POST", &archive, Value::Null).await;
    visitor.sends(claire()).await;
    let came = deposits(&recette, &form).await;
    assert_eq!(
        (&came[0]["state"], &came[0]["alike"]),
        (&json!("created"), &json!(1))
    );
}

#[sqlx::test(migrations = false)]
async fn what_came_follows_a_record_that_is_merged(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = leads(&db).await;
    let form = make(&recette, contact(json!({}))).await;
    set_open(&recette, &form, true).await;
    close(&recette).await;
    let visitor = Visitor::of(&db, &recette, &form).await;
    visitor.sends(claire()).await;
    let other = json!({ "name": "C. Morvan", "extended.email": "c.morvan@example.com" });
    visitor.sends(other).await;
    let came = deposits(&recette, &form).await;
    let (other, kept) = (&came[0]["record"]["id"], &came[1]["record"]["id"]);
    assert_ne!(other, kept);
    let given = json!({ "with": other, "kept": kept });
    let answer = merge(&recette, LEAD, kept.as_str().unwrap(), &given).await;
    assert!(answer.0.is_success(), "{}", answer.1);
    for one in deposits(&recette, &form).await {
        assert_eq!(one["record"]["id"], *kept);
    }
}

async fn source_optional(client: &Client, fields: &str, source: &Value) {
    let path = format!("{fields}/{}", id(source));
    let mut change = json!({ "labels": source["labels"], "multiple": false, "required": false });
    change["position"] = source["position"].clone();
    client.ok("PUT", &path, change).await;
}

#[sqlx::test(migrations = false)]
async fn a_form_is_set_with_what_is_there(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = leads(&db).await;
    let offered = "/public_forms/modules/sales/objects";
    let offered = recette.ok("GET", offered, Value::Null).await;
    let lead = offered.as_array().unwrap().iter();
    let lead = lead.clone().find(|one| one["object"] == LEAD).unwrap();
    assert_eq!(lead["rules"][0]["key"], "email");
    let fields = lead["fields"].as_array().unwrap().iter();
    let fields: Vec<_> = fields.map(|one| one["field"].as_str().unwrap()).collect();
    // Neither a link, nor what is hidden, nor a member.
    assert_eq!(
        fields,
        [
            "name",
            "extended.email",
            "extended.city",
            "extended.size",
            "extended.status",
            "extended.message"
        ]
    );
    // The accounts are for the modules that need them.
    assert!(!offered.to_string().contains("\"account\""));

    for (changes, place, reason) in [
        (
            json!({ "questions": [] }),
            "form.questions",
            "nothing_asked",
        ),
        (
            json!({ "rule": "phone" }),
            "form.rule",
            "unknown_duplicate_rule",
        ),
        (
            json!({ "object": "account" }),
            "form.object",
            "records_out_of_reach",
        ),
        (
            json!({ "questions": [question("extended.secret", false)] }),
            "form.questions[0].field",
            "field_not_asked",
        ),
        (
            json!({ "questions": [question("extended.owner", false)] }),
            "form.questions[0].field",
            "field_not_asked",
        ),
        (
            json!({ "presets": { "extended.status": "other" } }),
            "form.presets.extended.status",
            "unknown_value",
        ),
        (
            json!({ "page": "javascript:alert(1)" }),
            "form.page",
            "page_format",
        ),
    ] {
        let input = json!({ "module": "sales", "key": "contact", "form": contact(changes) });
        let answer = recette.send("POST", FORMS, input).await;
        let place = place.strip_prefix("form.").unwrap();
        let (status, field, why) = why(&answer);
        assert_eq!((field.as_str(), why.as_str()), (place, reason), "{status}");
    }

    let form = make(&recette, contact(json!({}))).await;
    // Its event has the name of the form and a field for each question.
    let events = recette.ok("GET", "/schemas/events", Value::Null).await;
    let event = &events["own"][0];
    assert_eq!(event["key"], "sales.contact_submitted");
    assert_eq!(event["labels"]["fr"], "Formulaire « Contact » déposé");
    assert_eq!(event["sent_by"][0]["object"], "public_form");
    let again = json!({ "module": "sales", "key": "contact", "form": contact(json!({})) });
    let answer = recette.send("POST", FORMS, again).await;
    assert_eq!(why(&answer), refusal(409, "key", "public_form_key_taken"));

    // Changed: so is its event. Two people never do it over each other.
    let other = contact(json!({ "labels": { "fr": "Devis" }, "campaign": true,
        "questions": [question("name", true), question("extended.size", false)],
        "rule": null }));
    let saved = json!({ "version": 1, "form": other });
    let changed = recette.ok("PUT", &at(&form, ""), saved.clone()).await;
    assert_eq!(changed["version"], 2);
    let answer = recette.send("PUT", &at(&form, ""), saved).await;
    assert_eq!(why(&answer), refusal(409, "-", "public_form_changed"));
    let events = recette.ok("GET", "/schemas/events", Value::Null).await;
    assert_eq!(
        events["own"][0]["labels"]["fr"],
        "Formulaire « Devis » déposé"
    );
    let schema = events["own"][0]["schema_id"].as_str().unwrap();
    let fields = format!("/schemas/{schema}");
    let fields = recette.ok("GET", &fields, Value::Null).await;
    let fields = fields["fields"].as_array().unwrap().iter();
    let active = fields.filter(|one| one["archived_at"].is_null());
    let keys: Vec<_> = active.map(|one| one["key"].as_str().unwrap()).collect();
    assert_eq!(
        keys,
        [
            "name",
            "size",
            "form_page",
            "form_version",
            "form_utm_source",
            "form_utm_medium",
            "form_utm_campaign"
        ]
    );
    // The rule is free again, and comes back with the form.
    recette
        .ok(
            "PUT",
            &at(&form, ""),
            json!({ "version": 2, "form": contact(json!({})) }),
        )
        .await;
    let rules = recette
        .ok("GET", "/schemas/duplicate_rules", Value::Null)
        .await;
    let rule = rules.as_array().unwrap().iter();
    let rule = rule.clone().find(|one| one["key"] == "email").unwrap();
    let path = format!("/schemas/duplicate_rules/{}", id(rule));
    let answer = recette.send("DELETE", &path, Value::Null).await;
    assert_eq!(why(&answer), refusal(409, "-", "setting_used"));
    assert_eq!(answer.1["error"]["used_by"][0]["object"], "public_form");

    recette.ok("DELETE", &at(&form, ""), Value::Null).await;
    assert_eq!(recette.ok("GET", FORMS, Value::Null).await, json!([]));
    let events = recette.ok("GET", "/schemas/events", Value::Null).await;
    assert_eq!(events["own"], json!([]));
    recette.ok("DELETE", &path, Value::Null).await;
}

#[sqlx::test(migrations = false)]
async fn each_environment_has_its_own_address(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette) = leads(&db).await;
    let form = make(&recette, contact(json!({}))).await;
    set_open(&recette, &form, true).await;
    let sites = json!({ "sites": ["https://WWW.example.com/", "https://www.example.com"] });
    let set = recette.ok("PUT", &at(&form, "/sites"), sites).await;
    assert_eq!(set["sites"], json!(["https://www.example.com"]));
    let wrong = json!({ "sites": ["https://a.example", "https://*.example.com"] });
    let answer = recette.send("PUT", &at(&form, "/sites"), wrong).await;
    assert_eq!(why(&answer), refusal(422, "sites[1]", "site_format"));
    let tried = Visitor::of(&db, &recette, &form).await;
    // What is tried here waits for the end of the batch, that goes to production.
    tried.sends(claire()).await;
    apply(&norelia, &copy, &recette, "erase").await;

    // It comes closed, without any site, and with another address.
    let all = norelia.client.ok("GET", FORMS, Value::Null).await;
    assert_eq!(
        (&all[0]["open"], &all[0]["sites"]),
        (&json!(false), &json!([]))
    );
    let visitor = Visitor::of(&db, &norelia.client, &form).await;
    assert_ne!(visitor.token, tried.token);
    assert_eq!(visitor.read().await["open"], false);
    assert_eq!(records(&norelia.client, LEADS).await.len(), 0);
    // A production opens it without changing its settings.
    set_open(&norelia.client, &form, true).await;
    visitor.sends(claire()).await;
    assert_eq!(records(&norelia.client, LEADS).await.len(), 1);
    assert_eq!(records(&recette, LEADS).await.len(), 1);
    // And closes it at once.
    set_open(&norelia.client, &form, false).await;
    assert_eq!(visitor.send(&visitor.page(claire())).await.status, 409);
}

#[sqlx::test(migrations = false)]
async fn answers_go_with_their_message(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = leads(&db).await;
    let consent = json!({ "consent": { "text": { "fr": "J'accepte" }, "required": true } });
    let form = make(&recette, contact(consent)).await;
    set_open(&recette, &form, true).await;
    let visitor = Visitor::of(&db, &recette, &form).await;
    close(&recette).await;
    let mut page = visitor.page(claire());
    page["consent"] = json!(true);
    assert_eq!(visitor.send(&page).await.status, 200);
    settle(&db).await;
    let lead = records(&recette, LEADS).await.remove(0);
    assert!(
        submitted(&recette, &lead).await[0]["sent"]
            .to_string()
            .contains("claire@example.com")
    );

    let company = inside(&pool, "Recette").await;
    sqlx::query("UPDATE kernel.incoming_retention SET due_at = now() - interval '1 day'")
        .execute(&company)
        .await
        .unwrap();
    for _ in 0..3 {
        settle(&db).await;
    }
    let told = submitted(&recette, &lead).await[0]["sent"].to_string();
    assert!(!told.contains("claire@example.com"), "{told}");
    // What the company has to be able to show stays.
    assert!(told.contains("J'accepte"), "{told}");
    let came = deposits(&recette, &form).await;
    assert_eq!(
        (&came[0]["from"], &came[0]["state"]),
        (&Value::Null, &json!("created"))
    );
    // The record is not touched.
    let lead = records(&recette, LEADS).await.remove(0);
    assert_eq!(lead["extended"]["email"], "claire@example.com");
}

/// An account, and a contact: the records of the program.
#[sqlx::test(migrations = false)]
async fn the_records_of_the_program_have_forms_too(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = with_deals(&db).await;
    let made = module("site", "Site", &["base"]);
    recette.ok("POST", MODULES, made).await;
    let rule = json!({ "key": "vat", "labels": { "fr": "TVA identique" },
        "fields": ["vat_number"], "loose": false });
    let path = "/schemas/tables/accounts/duplicate_rules";
    recette.ok("POST", path, rule).await;
    let form = json!({ "labels": { "fr": "Devenir client" }, "object": "account", "rule": "vat",
        "questions": [question("name", true), question("vat_number", true),
                      question("country", true), question("website", false)] });
    let input = json!({ "module": "site", "key": "join", "form": form });
    let form = recette.ok("POST", FORMS, input).await;
    set_open(&recette, &form, true).await;
    let visitor = Visitor::of(&db, &recette, &form).await;
    let wrong = json!({ "name": "Acme", "vat_number": "FR1", "country": "FR" });
    let answer = visitor.send(&visitor.page(wrong)).await;
    assert_eq!(answer.status, 422, "{}", answer.body);
    assert!(answer.body["error"]["fields"]["vat_number"].is_object());
    close(&recette).await;
    let acme = json!({ "name": "Acme", "vat_number": "FR40303265045", "country": "FR" });
    visitor.sends(acme.clone()).await;
    let mut again = acme;
    again["name"] = json!("Acme SA");
    again["website"] = json!("https://acme.example");
    visitor.sends(again).await;
    let came = deposits(&recette, &form).await;
    assert_eq!(came[0]["state"], "found", "{came:?}");
    let all = recette.ok("GET", "/accounts", Value::Null).await;
    let all = all["items"].as_array().unwrap();
    assert_eq!(all.len(), 1);
    assert_eq!(
        (&all[0]["name"], &all[0]["website"]),
        (&json!("Acme"), &json!("https://acme.example"))
    );
}

#[sqlx::test(migrations = false)]
async fn nothing_is_left_of_someone_anonymised(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = with_deals(&db).await;
    let made = module("site", "Site", &["base"]);
    recette.ok("POST", MODULES, made).await;
    let form = json!({ "labels": { "fr": "Lettre" }, "object": "contact",
        "questions": [question("last_name", true), question("first_name", false)] });
    let input = json!({ "module": "site", "key": "letter", "form": form });
    let form = recette.ok("POST", FORMS, input).await;
    set_open(&recette, &form, true).await;
    close(&recette).await;
    let visitor = Visitor::of(&db, &recette, &form).await;
    visitor
        .sends(json!({ "last_name": "Morvanec", "first_name": "Clairette" }))
        .await;
    let all = recette.ok("GET", "/contacts", Value::Null).await;
    let path = format!("/contacts/{}", id(&all["items"][0]));
    let history = format!("{path}/history");
    let before = recette.ok("GET", &history, Value::Null).await;
    assert!(before.to_string().contains("Morvanec"), "{before}");

    let sure = json!({ "version": all["items"][0]["version"] });
    recette.ok("POST", &format!("{path}/anonymise"), sure).await;
    settle(&db).await;
    let after = recette.ok("GET", &history, Value::Null).await;
    assert!(!after.to_string().contains("Morvanec"), "{after}");
    let came = deposits(&recette, &form).await;
    let told = json!(came).to_string();
    assert!(!told.contains("Morvanec"), "{told}");
    let message = came[0]["id"].as_str().unwrap();
    let message = recette
        .ok("GET", &format!("/events/{message}"), Value::Null)
        .await;
    assert!(!message.to_string().contains("Morvanec"), "{message}");
}

/// Too many at once from one place: they are slowed, then refused. The other forms go on.
#[sqlx::test(migrations = false)]
async fn whoever_insists_is_refused_for_a_while(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = leads(&db).await;
    let form = make(&recette, contact(json!({}))).await;
    set_open(&recette, &form, true).await;
    let input = json!({ "module": "sales", "key": "other", "form": contact(json!({})) });
    let other = recette.ok("POST", FORMS, input).await;
    set_open(&recette, &other, true).await;
    let visitor = Visitor::of(&db, &recette, &form).await;
    let mut next = Visitor::of(&db, &recette, &other).await;
    next.app = visitor.app.clone();
    let pages: Vec<_> = (0..45).map(|_| visitor.page(claire())).collect();
    let all = futures_util::future::join_all(pages.iter().map(|page| visitor.send(page))).await;
    let count = |status| all.iter().filter(|answer| answer.status == status).count();
    assert_eq!((count(200), count(429)), (40, 5));
    let refusal = all.iter().find(|answer| answer.status == 429).unwrap();
    assert_eq!(refusal.body["error"]["code"], "too_many_attempts");
    assert!(refusal.headers.contains_key("retry-after"));
    assert_eq!(next.send(&next.page(claire())).await.status, 200);
    let refused = refused(&recette, &form).await;
    assert_eq!(
        (&refused["lately"], &refused["last_reason"]),
        (&json!(5), &json!("too_many"))
    );
}

/// A program makes one, changes it and takes it away. It never opens it to the public.
#[sqlx::test(migrations = false)]
async fn a_program_makes_a_form(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = leads(&db).await;
    let claude = program(&recette, &["schemas.write", "schemas.create_modules"]).await;
    let sales = found(&claude, "", "Ventes").await["key"].clone();
    let asked = given(
        &claude,
        &sales,
        "add_public_form",
        json!({ "object": LEAD, "labels.en": "Contact" }),
    )
    .await;
    let rules = parameter(&asked, "rule").to_string();
    assert!(rules.contains("E-mail identique"), "{rules}");
    let values = json!({
        "labels.fr": "Contact", "labels.en": "Contact", "object": LEAD, "rule": "email",
        "questions": [{ "field": "name", "required": true },
                      { "field": "extended.email", "labels.fr": "Votre e-mail", "required": true },
                      { "field": "extended.size" }],
        "presets": [{ "field": "extended.status", "value": "cold" }],
        "thanks.fr": "À bientôt", "consent.fr": "J'accepte", "consent_required": true });
    let mut wrong = values.clone();
    wrong["presets"][0]["value"] = json!("other");
    let answer = act(&claude, &sales, "add_public_form", wrong).await;
    let wrong = ("presets[0].value".to_owned(), "unknown_value".to_owned());
    assert_eq!(wrongs(&answer), [wrong]);
    let (status, made) = act(&claude, &sales, "add_public_form", values).await;
    assert_eq!(status, 200, "{made}");
    let all = recette.ok("GET", FORMS, Value::Null).await;
    assert_eq!(all[0]["open"], false);
    assert_eq!(all[0]["key"], "contact");
    assert_eq!(all[0]["questions"][1]["labels"]["fr"], "Votre e-mail");
    assert_eq!(all[0]["presets"], json!({ "extended.status": "cold" }));
    assert_eq!(all[0]["consent"]["required"], true);

    let whole = element(&claude, "Ventes", "public_form", "Contact").await;
    assert_eq!(menu(&whole), ["update", "delete"]);
    assert_eq!(value(&whole, "event"), "event.sales.contact_submitted");
    assert_eq!(
        column(section(&whole, "questions"), "field"),
        "name extended.email extended.size"
    );
    // What is not said again stays.
    let twice = json!({ "presets": [{ "field": "extended.size", "value": "3" }] });
    let answer = act(&claude, &whole["key"], "update", twice).await;
    let wrong = ("questions[2].field".to_owned(), "field_repeated".to_owned());
    assert_eq!(wrongs(&answer), [wrong]);
    let change = json!({ "campaign": true, "presets": [{ "field": "extended.status" },
        { "field": "extended.city", "value": "Lyon" }] });
    let (status, saved) = act(&claude, &whole["key"], "update", change).await;
    assert_eq!(status, 200, "{saved}");
    let all = recette.ok("GET", FORMS, Value::Null).await;
    assert_eq!(all[0]["campaign"], true);
    assert_eq!(all[0]["presets"], json!({ "extended.city": "Lyon" }));
    assert_eq!(all[0]["thanks"]["fr"], "À bientôt");
    assert_eq!(all[0]["questions"].as_array().unwrap().len(), 3);
    let (status, gone) = act(&claude, &whole["key"], "delete", json!({})).await;
    assert_eq!(status, 200, "{gone}");
    assert_eq!(recette.ok("GET", FORMS, Value::Null).await, json!([]));
}

/// Who can show a page in theirs, as the browser is told.
async fn shown_by(visitor: &Visitor, path: &str) -> String {
    let request = Request::get(path).body(Body::empty()).unwrap();
    let response = visitor.app.clone().oneshot(request).await.unwrap();
    let all = response.headers().get_all("content-security-policy");
    let all: Vec<_> = all.iter().map(|one| one.to_str().unwrap()).collect();
    assert_eq!(all.len(), 1, "{path}: {all:?}");
    let (_, sites) = all[0].split_once("frame-ancestors ").unwrap();
    sites.to_owned()
}

#[sqlx::test(migrations = false)]
async fn only_the_chosen_sites_show_it(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = leads(&db).await;
    let form = make(&recette, contact(json!({}))).await;
    set_open(&recette, &form, true).await;
    let visitor = Visitor::of(&db, &recette, &form).await;
    let page = format!("/f/{}", visitor.token);
    assert_eq!(shown_by(&visitor, &page).await, "'none'");
    let sites = json!({ "sites": ["https://www.example.com", "https://shop.example"] });
    recette.ok("PUT", &at(&form, "/sites"), sites).await;
    let chosen = "https://www.example.com https://shop.example";
    assert_eq!(shown_by(&visitor, &page).await, chosen);
    // Neither another address, nor anything else of the CRM.
    assert_eq!(shown_by(&visitor, "/f/unknown").await, "'none'");
    assert_eq!(shown_by(&visitor, "/f/").await, "'none'");
    for path in ["/index.html", "/sales", "/public-form.html"] {
        let request = Request::get(path).body(Body::empty()).unwrap();
        let response = visitor.app.clone().oneshot(request).await.unwrap();
        // Without the screens, there is no page at all.
        if response.status() == 200 {
            assert_eq!(shown_by(&visitor, path).await, "'none'");
        }
    }
    recette
        .ok("PUT", &at(&form, "/sites"), json!({ "sites": [] }))
        .await;
    assert_eq!(shown_by(&visitor, &page).await, "'none'");
}
