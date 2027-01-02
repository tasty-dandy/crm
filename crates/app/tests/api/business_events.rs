//! The events that a tenant makes in its modules: how they are set, what sends them, and
//! what the journal keeps. A module of the tests sends them, as a button will.

use std::sync::{Arc, Mutex};

use axum::Router;
use axum::extract::State;
use axum::routing::post;
use crm_kernel::auth::Oidc;
use crm_kernel::culture::{Labels, Names};
use crm_kernel::events::{BoxFuture, Listener, Occurrence};
use crm_kernel::http::Json;
use crm_kernel::uses::{Setting, Usage};
use crm_kernel::{Context, Db, Migration, Module, Permission, Registry, Result, TenantTx};
use crm_schemas::Sending;
use crm_scripts::Runner;
use serde_json::{Map, Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::backups::{BACKUPS, go_back, join_as, put};
use crate::batches::{hold, lines, open, release};
use crate::common::{Client, db_of, fill, inside};
use crate::copies::Company;
use crate::modules::{MODULES, change, files, module, refusal, why};
use crate::objects::{DEAL, DEALS, close, field, id, ready as with_deals};

pub const EVENTS: &str = "/schemas/events";
pub const SEND: &str = "/sender/send";

/// Something that sends an event, and the fields that it fills in.
type Sender = (&'static str, &'static [&'static str]);

#[derive(Default)]
struct Shared {
    senders: Mutex<Vec<Sender>>,
    seen: Mutex<Vec<Occurrence>>,
}

struct Probe(Arc<Shared>);

impl Module for Probe {
    fn name(&self) -> &'static str {
        "sender"
    }
    fn migrations(&self) -> &'static [Migration] {
        &[Migration {
            version: 1,
            sql: "CREATE FUNCTION sender.wants(kind text) RETURNS boolean
                  LANGUAGE sql IMMUTABLE AS $$ SELECT kind LIKE 'event.%' $$;",
        }]
    }
    fn listeners(&self) -> Vec<Arc<dyn Listener>> {
        vec![Arc::new(Ear(self.0.clone()))]
    }
    fn uses<'a>(
        &'a self,
        _: &'a mut TenantTx,
        setting: &'a Setting<'a>,
    ) -> BoxFuture<'a, Result<Vec<Usage>>> {
        let senders = self.0.senders.lock().unwrap().clone();
        let places = senders.into_iter().enumerate();
        let found = places.filter(|(_, (event, fields))| match setting.kind {
            crm_schemas::SENT => setting.key == *event,
            "schema.field" => {
                setting.within.ends_with(&format!(".event:{event}"))
                    && fields.contains(&setting.key)
            }
            _ => false,
        });
        let told = found.map(|(place, _)| Usage {
            object: "widget",
            id: Uuid::from_u128(place as u128 + 1),
            labels: labels(&format!("Bouton {}", place + 1)),
        });
        let told = told.collect();
        Box::pin(async { Ok(told) })
    }
    fn routes(&self) -> Router<Db> {
        Router::new().route("/send", post(send))
    }
}

struct Ear(Arc<Shared>);

impl Listener for Ear {
    fn name(&self) -> &'static str {
        "sender.ear"
    }
    fn names(&self) -> Names {
        Names::new("Oreille", "Ear", "Oído", "Ohr", "Orecchio")
    }
    fn events(&self) -> Vec<&'static str> {
        Vec::new()
    }
    fn chosen_by(&self) -> Option<&'static str> {
        Some("sender.wants")
    }
    fn handle<'a>(
        &'a self,
        _: &'a mut TenantTx,
        event: &'a Occurrence,
    ) -> BoxFuture<'a, Result<()>> {
        self.0.seen.lock().unwrap().push(event.clone());
        Box::pin(async { Ok(()) })
    }
}

async fn send(State(db): State<Db>, ctx: Context, Json(input): Json<Value>) -> Result<Json<Uuid>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let record = input["record"].as_str().map(|record| {
        let object = input["object"].as_str().unwrap();
        (object, record.parse().unwrap())
    });
    let nothing = Map::new();
    let sending = Sending {
        key: input["event"].as_str().unwrap(),
        by: input["by"].as_str().unwrap_or("installation"),
        record,
        values: input["values"].as_object().unwrap_or(&nothing),
        shown: false,
    };
    let sent = crm_schemas::send(&mut tx, sending).await?;
    tx.commit().await?;
    Ok(Json(sent))
}

pub struct Place {
    pub db: Db,
    registry: Registry,
    shared: Arc<Shared>,
    norelia: Company,
    copy: Value,
    /// The copy being changed: « Ventes » has opportunities and needs « Installation ».
    pub recette: Client,
}

impl Place {
    pub async fn settle(&self) -> Vec<Occurrence> {
        let dispatcher = self.registry.dispatcher(self.db.clone());
        dispatcher.run_pending().await.unwrap();
        std::mem::take(&mut self.shared.seen.lock().unwrap())
    }

    fn senders(&self, senders: &[Sender]) {
        *self.shared.senders.lock().unwrap() = senders.to_vec();
    }
}

pub async fn ready(pool: &PgPool) -> Place {
    let shared = Arc::<Shared>::default();
    let mut modules = crm_app::modules();
    modules.push(Box::new(Probe(shared.clone())));
    let runner = Runner::new(env!("CARGO_BIN_EXE_crm"));
    let registry = Registry::new(modules).unwrap().with_scripts(runner);
    let db = db_of(pool, &registry).await;
    let (mut norelia, copy, mut recette) = with_deals(&db).await;
    let app = crm_app::router(&registry, db.clone(), Oidc::disabled());
    norelia.client.app = app.clone();
    recette.app = app;
    let installation = module("installation", "Installation", &[]);
    recette.ok("POST", MODULES, installation).await;
    let sales = format!("{MODULES}/sales");
    let needs = change("Ventes", &["installation"]);
    recette.ok("PUT", &sales, needs).await;
    Place {
        db,
        registry,
        shared,
        norelia,
        copy,
        recette,
    }
}

fn labels(name: &str) -> Labels {
    serde_json::from_value(json!({ "fr": name })).unwrap()
}

fn event(module: &str, key: &str, name: &str) -> Value {
    json!({ "module": module, "key": key, "labels": { "fr": name } })
}

pub fn path(event: &Value) -> String {
    format!("{EVENTS}/{}", id(event))
}

pub fn fields(event: &Value) -> String {
    format!("/schemas/{}/fields", event["schema_id"].as_str().unwrap())
}

/// « Installation demandée », with a date that is required, an e-mail and an urgency.
pub async fn requested(client: &Client) -> Value {
    let made = event(
        "installation",
        "installation_requested",
        "Installation demandée",
    );
    let made = client.ok("POST", EVENTS, made).await;
    let mut date = field("wished_date", "Date souhaitée", "date");
    date["required"] = json!(true);
    let mut email = field("email", "E-mail", "text");
    email["norm"] = json!("schemas.email");
    let mut urgency = field("urgency", "Urgence", "list");
    urgency["new_list"] = json!({ "key": "urgencies", "labels": { "fr": "Urgences" } });
    for one in [date, email] {
        client.ok("POST", &fields(&made), one).await;
    }
    let urgency = client.ok("POST", &fields(&made), urgency).await;
    fill(
        client,
        urgency["list"].as_str().unwrap(),
        &["Forte", "Faible"],
    )
    .await;
    made
}

async fn own(client: &Client) -> Value {
    client.ok("GET", EVENTS, Value::Null).await["own"].clone()
}

async fn journal(client: &Client, query: &str) -> Vec<Value> {
    let read = client
        .ok("GET", &format!("/events{query}"), Value::Null)
        .await;
    read.as_array().unwrap().clone()
}

/// How many events of the tenant were recorded.
async fn recorded(client: &Client) -> usize {
    let all = journal(client, "?limit=100").await.into_iter();
    all.filter(|one| one["event"].as_str().unwrap().starts_with("event."))
        .count()
}

fn used_by(answer: &(axum::http::StatusCode, Value)) -> Vec<&str> {
    let users = answer.1["error"]["used_by"].as_array().unwrap().iter();
    users
        .map(|one| one["labels"]["fr"].as_str().unwrap())
        .collect()
}

#[sqlx::test(migrations = false)]
async fn an_event_is_made_in_a_module(pool: PgPool) {
    let place = ready(&pool).await;
    let recette = &place.recette;
    let all = recette.ok("GET", EVENTS, Value::Null).await;
    assert_eq!(all["own"], json!([]));
    let standard = all["standard"].as_array().unwrap();
    let names: Vec<_> = standard.iter().map(|one| &one["name"]).collect();
    assert_eq!(names[..4], ["created", "updated", "archived", "restored"]);
    let added = standard
        .iter()
        .find(|one| one["name"] == "contact.account_added");
    assert_eq!(added.unwrap()["names"]["fr"], "Ajout d'un compte");
    assert_eq!(added.unwrap()["object"]["fr"], "Contact");
    assert!(!names.iter().any(|name| *name == "account.created"));

    let made = requested(recette).await;
    assert_eq!(made["key"], "installation.installation_requested");
    assert_eq!(
        (&made["sent_by"], &made["heard_by"]),
        (&json!([]), &json!([]))
    );
    assert_eq!(own(recette).await, json!([made]));

    // Each module has its own names: only the same one twice is refused.
    let same = |module| event(module, "installation_requested", "Autre");
    let answer = recette.send("POST", EVENTS, same("installation")).await;
    assert_eq!(why(&answer), refusal(409, "key", "event_key_taken"));
    assert_eq!(answer.1["error"]["module"]["fr"], "Installation");
    for (key, reason) in [
        ("", "required"),
        ("Demandée", "key_format"),
        ("1st", "key_format"),
        // What comes before is added to it.
        ("sales.done", "key_format"),
    ] {
        let answer = recette
            .send("POST", EVENTS, event("sales", key, "Autre"))
            .await;
        assert_eq!(why(&answer), refusal(422, "key", reason), "{key}");
    }
    let answer = recette
        .send("POST", EVENTS, event("nowhere", "done", "Fait"))
        .await;
    assert_eq!(why(&answer), refusal(422, "module", "unknown_module"));
    let answer = recette
        .send("POST", EVENTS, event("sales", "done", " "))
        .await;
    assert_eq!(why(&answer), refusal(422, "labels.fr", "required"));

    // Its name changes, its key does not.
    let renamed = json!({ "labels": { "fr": "Pose demandée", "en": "Fitting requested" } });
    let saved = recette.ok("PUT", &path(&made), renamed.clone()).await;
    assert_eq!(saved["labels"], renamed["labels"]);
    assert_eq!(saved["key"], made["key"]);
    let with_key = json!({ "labels": renamed["labels"], "key": "other" });
    assert_eq!(recette.status("PUT", &path(&made), with_key).await, 422);

    // The fields of a table, but for those that need one.
    let detail = fields(&made);
    let detail = detail.trim_end_matches("/fields");
    let shown = recette.ok("GET", detail, Value::Null).await;
    assert_eq!(shown["name"], "Pose demandée");
    let mut link = field("contact", "Contact", "link");
    link["target"] = json!("contact");
    let answer = recette.send("POST", &fields(&made), link).await;
    assert_eq!(why(&answer).2, "link_not_here");
    let group = field("group", "Groupe", "object");
    let answer = recette.send("POST", &fields(&made), group).await;
    assert_eq!(why(&answer), refusal(422, "type", "group_not_here"));
    assert_eq!(
        recette.status("PUT", detail, json!({ "name": "X" })).await,
        404
    );

    // Whoever sets the fields only does not touch those of an event. Nor does anyone once
    // the changes are closed.
    let role = json!({ "name": "Champs", "permissions": ["schemas.write"] });
    let role = recette.ok("POST", "/roles", role).await;
    let hugo = join_as(recette, "hugo", &role["id"]).await;
    assert_eq!(own(&hugo).await, own(recette).await);
    let changes = [
        ("POST", EVENTS.to_owned(), event("sales", "done", "Fait")),
        ("PUT", path(&made), renamed),
        ("DELETE", path(&made), Value::Null),
        ("POST", fields(&made), field("note", "Note", "text")),
    ];
    for (method, path, body) in &changes {
        let answer = hugo.send(method, path, body.clone()).await;
        assert_eq!(answer.0, 403, "{method} {path}");
    }
    close(recette).await;
    hold(&pool, "Recette").await;
    for (method, path, body) in changes {
        let answer = recette.send(method, &path, body).await;
        assert_eq!(why(&answer).2, "settings_locked", "{method} {path}");
    }

    // That of a module that is put aside prevents nothing in another one.
    release(&pool, "Recette").await;
    open(recette).await;
    let sales = format!("{MODULES}/sales");
    recette.ok("PUT", &sales, change("Ventes", &[])).await;
    sqlx::raw_sql(
        "ALTER TABLE schemas.modules DISABLE TRIGGER USER;
         UPDATE schemas.modules SET archived_at = now(), archived_by = 'test', held = '{}'
         WHERE key = 'installation';
         ALTER TABLE schemas.modules ENABLE TRIGGER USER",
    )
    .execute(&inside(&pool, "Recette").await)
    .await
    .unwrap();
    assert_eq!(own(recette).await, json!([]));
    let other = recette.ok("POST", EVENTS, same("sales")).await;
    assert_eq!(other["key"], "sales.installation_requested");
}

#[sqlx::test(migrations = false)]
async fn only_a_right_one_is_sent(pool: PgPool) {
    let place = ready(&pool).await;
    let recette = &place.recette;
    let made = requested(recette).await;
    let gone = recette
        .ok("POST", EVENTS, event("sales", "deal_won", "Affaire gagnée"))
        .await;
    close(recette).await;
    let deal = json!({ "name": "Usine", "assigned_user_id": null });
    let deal = recette.ok("POST", DEALS, deal).await;
    let asked =
        |values: Value| json!({ "event": "installation.installation_requested", "values": values });

    for (values, field, reason) in [
        (json!({}), "extended.wished_date", "required"),
        (json!({ "wished_date": "" }), "extended.wished_date", ""),
        (
            json!({ "wished_date": "demain" }),
            "extended.wished_date",
            "",
        ),
        (
            json!({ "wished_date": "2027-02-01", "email": "12" }),
            "extended.email",
            "",
        ),
        (
            json!({ "wished_date": "2027-02-01", "urgency": "none" }),
            "extended.urgency",
            "",
        ),
        (
            json!({ "wished_date": "2027-02-01", "other": 1 }),
            "extended.other",
            "",
        ),
    ] {
        let answer = recette.send("POST", SEND, asked(values.clone())).await;
        let (status, named, told) = why(&answer);
        assert_eq!(
            (status, named.as_str()),
            (422, field),
            "{values}: {}",
            answer.1
        );
        assert!(reason.is_empty() || told == reason, "{told}");
    }
    let sending = |event: &str, by: &str| json!({ "event": event, "by": by });
    let answer = recette
        .send("POST", SEND, sending("nothing", "sales"))
        .await;
    assert_eq!(
        why(&answer),
        refusal(422, "event", "unknown_business_event")
    );
    let answer = recette
        .send("POST", SEND, sending("sales.deal_won", "installation"))
        .await;
    assert_eq!(why(&answer), refusal(422, "event", "event_out_of_reach"));
    let mut lost = asked(json!({ "wished_date": "2027-02-01" }));
    lost["object"] = json!(DEAL);
    lost["record"] = made["id"].clone();
    let answer = recette.send("POST", SEND, lost).await;
    assert_eq!(why(&answer), refusal(422, "record", "unknown_record"));
    // Nothing is recorded, and nothing starts.
    assert_eq!(recorded(recette).await, 0);
    assert_eq!(place.settle().await.len(), 0);

    // From a record, by something of another module.
    let values = json!({ "wished_date": "2027-02-01", "urgency": "forte" });
    let mut right = asked(values.clone());
    right["by"] = json!("sales");
    right["object"] = json!(DEAL);
    right["record"] = deal["id"].clone();
    let sent = recette.ok("POST", SEND, right).await;
    // The other is about nothing.
    recette
        .ok("POST", SEND, sending("sales.deal_won", "sales"))
        .await;
    let seen = place.settle().await;
    let [first, second] = &seen[..] else {
        panic!("{seen:?}")
    };
    let (first, second) = match first.name.as_str() {
        "event.sales.deal_won" => (second, first),
        _ => (first, second),
    };
    assert_eq!(first.name, "event.installation.installation_requested");
    assert_eq!(first.object_type, DEAL);
    assert_eq!(first.object_id.unwrap().to_string(), id(&deal));
    assert_eq!(first.state["name"], "Usine");
    assert_eq!(first.data.as_ref().unwrap()["values"], values);
    assert_eq!(second.object_type, "event");
    assert_eq!(second.object_id, None);

    let shown = journal(recette, "?limit=2").await;
    assert_eq!(shown[1]["id"], sent);
    assert_eq!(shown[1]["event_labels"]["fr"], "Installation demandée");
    assert_eq!(shown[1]["title"], "Usine", "{}", shown[1]);
    assert_eq!(shown[1]["actor_name"], "Claire");
    assert_eq!(
        (&shown[0]["object_id"], &shown[0]["object_type"]),
        (&Value::Null, &json!("event"))
    );
    let detail = format!("/events/{}", sent.as_str().unwrap());
    let before = recette.ok("GET", &detail, Value::Null).await;
    let told = &before["sent"];
    assert_eq!(told["values"], values);
    assert_eq!(told["module"]["key"], "installation");
    assert_eq!(told["sent_by"]["labels"]["fr"], "Ventes");
    assert_eq!(told["fields"][0]["labels"]["fr"], "Date souhaitée");
    assert_eq!(told["fields"][2]["chosen"], json!([{ "fr": "Forte" }]));
    let of_deals = journal(recette, &format!("?object={DEAL}")).await;
    assert_eq!(of_deals[0]["id"], sent);
    let named = journal(recette, "?event=event.installation.installation_requested").await;
    assert_eq!(named.len(), 1);
    let history = recette
        .ok(
            "GET",
            &format!("{DEALS}/{}/history", id(&deal)),
            Value::Null,
        )
        .await;
    assert_eq!(
        history[0]["labels"]["fr"], "Installation demandée",
        "{history}"
    );

    // The journal keeps it as it was, once the event is renamed, then deleted.
    open(recette).await;
    let renamed = json!({ "labels": { "fr": "Pose demandée" } });
    recette.ok("PUT", &path(&made), renamed).await;
    recette.ok("DELETE", &path(&made), Value::Null).await;
    recette.ok("DELETE", &path(&gone), Value::Null).await;
    assert_eq!(recette.ok("GET", &detail, Value::Null).await, before);
    let answer = recette.send("POST", SEND, asked(values)).await;
    assert_eq!(
        why(&answer),
        refusal(422, "event", "unknown_business_event")
    );
    // Its key can be taken again.
    let again = event("installation", "installation_requested", "Pose");
    recette.ok("POST", EVENTS, again).await;
}

#[sqlx::test(migrations = false)]
async fn what_uses_an_event_keeps_it(pool: PgPool) {
    let place = ready(&pool).await;
    let recette = &place.recette;
    let made = requested(recette).await;
    let one = &own(recette).await[0];
    let its_fields = fields(one);
    place.senders(&[
        (
            "installation.installation_requested",
            &["wished_date", "email"],
        ),
        ("installation.installation_requested", &["wished_date"]),
    ]);
    let shown = own(recette).await;
    assert_eq!(shown[0]["sent_by"].as_array().unwrap().len(), 2);

    // An optional field is added without a question. A required one tells first what
    // does not fill it in.
    recette
        .ok("POST", &its_fields, field("note", "Remarque", "text"))
        .await;
    let mut address = field("address", "Adresse", "text");
    address["required"] = json!(true);
    let answer = recette.send("POST", &its_fields, address.clone()).await;
    assert_eq!(why(&answer), refusal(409, "required", "event_not_filled"));
    assert_eq!(used_by(&answer), ["Bouton 1", "Bouton 2"]);
    address["confirmed"] = json!(true);
    recette.ok("POST", &its_fields, address).await;

    let detail = recette
        .ok("GET", its_fields.trim_end_matches("/fields"), Value::Null)
        .await;
    let find = |key: &str| {
        let mut all = detail["fields"].as_array().unwrap().iter();
        all.find(|one| one["key"] == key).unwrap().clone()
    };
    let email = find("email");
    let email_path = format!("{its_fields}/{}", id(&email));
    let mut required = json!({ "labels": email["labels"], "multiple": false, "required": true,
        "norm": "schemas.email", "position": email["position"] });
    let answer = recette.send("PUT", &email_path, required.clone()).await;
    assert_eq!(why(&answer), refusal(409, "required", "event_not_filled"));
    assert_eq!(used_by(&answer), ["Bouton 2"]);
    required["confirmed"] = json!(true);
    recette.ok("PUT", &email_path, required.clone()).await;
    // It was required already: nothing to say again.
    required["confirmed"] = json!(false);
    recette.ok("PUT", &email_path, required).await;

    // What is used stays, with its type.
    let answer = recette.send("DELETE", &email_path, Value::Null).await;
    assert_eq!(why(&answer), refusal(409, "-", "setting_used"));
    assert_eq!(used_by(&answer), ["Bouton 1"]);
    let note = format!("{its_fields}/{}", id(&find("note")));
    recette.ok("DELETE", &note, Value::Null).await;
    let answer = recette.send("DELETE", &path(&made), Value::Null).await;
    assert_eq!(why(&answer), refusal(409, "-", "setting_used"));
    assert_eq!(used_by(&answer), ["Bouton 1", "Bouton 2"]);
    let installation = format!("{MODULES}/installation");
    let answer = recette.send("DELETE", &installation, Value::Null).await;
    assert_eq!(why(&answer).2, "module_needed");
    place.senders(&[]);
    recette.ok("DELETE", &path(&made), Value::Null).await;
    assert_eq!(own(recette).await, json!([]));
    let left: i64 =
        sqlx::query_scalar("SELECT count(*) FROM schemas.schemas WHERE target LIKE '%.event:%'")
            .fetch_one(&inside(&pool, "Recette").await)
            .await
            .unwrap();
    assert_eq!(left, 0);
}

/// The version that a record is on goes on hearing it, whatever the workflow says since.
#[sqlx::test(migrations = false)]
async fn a_version_still_followed_keeps_its_event(pool: PgPool) {
    let place = ready(&pool).await;
    let recette = &place.recette;
    let made = requested(recette).await;
    let step = |key: &str, transitions: Value| {
        json!({ "key": key, "labels": { "fr": key },
        "transitions": transitions })
    };
    let waits = |event: &str| {
        json!({ "key": "signature", "labels": { "fr": "Signature" }, "object": DEAL,
            "definition": { "starts": [{ "event": format!("{DEAL}.created") }],
                "steps": [step("draft", json!([{ "event": event, "to": "done" }])),
                          step("done", json!([]))] } })
    };
    let workflows = "/workflows/sales";
    recette
        .ok("POST", workflows, waits(&format!("{DEAL}.updated")))
        .await;
    let all = recette.ok("GET", EVENTS, Value::Null).await;
    for fact in &all["standard"].as_array().unwrap()[..2] {
        assert_eq!(fact["heard_by"][0]["labels"]["fr"], "Signature", "{fact}");
    }
    assert_eq!(all["standard"][2]["heard_by"], json!([]));
    let mut hears = waits("event.installation.installation_requested");
    hears["version"] = json!(1);
    for key in ["key", "object"] {
        hears.as_object_mut().unwrap().remove(key);
    }
    recette
        .ok("PUT", &format!("{workflows}/signature"), hears)
        .await;
    close(recette).await;
    let deal = json!({ "name": "Usine", "assigned_user_id": null });
    recette.ok("POST", DEALS, deal).await;
    place.settle().await;
    open(recette).await;
    assert_eq!(
        own(recette).await[0]["heard_by"][0]["labels"]["fr"],
        "Signature"
    );
    recette
        .ok("DELETE", &format!("{workflows}/signature"), Value::Null)
        .await;
    let answer = recette.send("DELETE", &path(&made), Value::Null).await;
    assert_eq!(why(&answer), refusal(409, "-", "setting_used"));
    assert_eq!(used_by(&answer), ["Signature"]);
    let answer = recette
        .send("DELETE", &format!("{MODULES}/installation"), Value::Null)
        .await;
    assert_eq!(why(&answer).2, "module_needed");
    assert!(answer.1.to_string().contains("Signature"), "{}", answer.1);
    // Even once its module no longer says that it needs the other.
    let answer = recette
        .send("PUT", &format!("{MODULES}/sales"), change("Ventes", &[]))
        .await;
    assert_eq!(answer.0, 409, "{}", answer.1);
}

#[sqlx::test(migrations = false)]
async fn events_go_to_the_other_environments(pool: PgPool) {
    let place = ready(&pool).await;
    let Place {
        norelia,
        copy,
        recette,
        ..
    } = &place;
    let claire = &norelia.client;
    let base = copy["version"]["number"].as_i64().unwrap();
    let made = requested(recette).await;
    let batch = recette.ok("GET", "/environments/batch", Value::Null).await;
    let told = lines(&batch);
    assert!(
        told.contains(&"added Évènement fonctionnel Installation demandée".to_owned()),
        "{told:?}"
    );
    close(recette).await;
    let stored = files(&pool, norelia).await;
    for table in ["events", "schemas", "fields"] {
        let file = &stored[format!("modules/installation/schemas.{table}.json")];
        assert!(file.is_string(), "{table}");
    }
    assert!(stored["settings/schemas.events.json"].is_null());

    put(claire, copy, base + 1).await;
    assert_eq!(own(claire).await, json!([made]));
    let detail = fields(&made).trim_end_matches("/fields").to_owned();
    let expected = recette.ok("GET", &detail, Value::Null).await;
    assert_eq!(claire.ok("GET", &detail, Value::Null).await, expected);
    // It is only read there.
    for (method, path, body) in [
        ("POST", EVENTS.to_owned(), event("sales", "done", "Fait")),
        ("PUT", path(&made), json!({ "labels": { "fr": "Pose" } })),
        ("DELETE", path(&made), Value::Null),
        ("POST", fields(&made), field("note", "Note", "text")),
    ] {
        let answer = claire.send(method, &path, body).await;
        assert_eq!(why(&answer).2, "settings_locked", "{method} {path}");
    }
    // It is sent there too.
    let sent = json!({ "event": "installation.installation_requested",
                       "values": { "wished_date": "2027-02-01" } });
    let sent = claire.ok("POST", SEND, sent).await;

    let essais = norelia.copy(norelia.input("Essais")).await;
    let essais = norelia.within(&essais);
    assert_eq!(own(&essais).await, json!([made]));

    // It goes away with its module, and comes back with the backup.
    open(recette).await;
    let sales = format!("{MODULES}/sales");
    recette.ok("PUT", &sales, change("Ventes", &[])).await;
    let installation = format!("{MODULES}/installation");
    recette.ok("DELETE", &installation, Value::Null).await;
    assert_eq!(own(recette).await, json!([]));
    close(recette).await;
    put(claire, copy, base + 2).await;
    assert_eq!(own(claire).await, json!([]));
    let kept = format!("/events/{}", sent.as_str().unwrap());
    let kept = claire.ok("GET", &kept, Value::Null).await;
    assert_eq!(kept["sent"]["values"]["wished_date"], "2027-02-01");
    let backups = claire.ok("GET", BACKUPS, Value::Null).await;
    go_back(claire, &backups[0]).await;
    assert_eq!(own(claire).await, json!([made]));
}
