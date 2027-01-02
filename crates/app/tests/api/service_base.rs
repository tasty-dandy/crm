//! What all services have, seen by something that calls them and only knows that, with
//! those that the CRM proposes on its records.

use axum::extract::{Extension, State};
use axum::routing::post;
use axum::{Router, http::StatusCode};
use crm_kernel::auth::{Oidc, OidcConfig};
use crm_kernel::http::Json;
use crm_kernel::services::Caller;
use crm_kernel::{Context, Db, Error, Migration, Module, Permission, Registry, Result};
use crm_scripts::Runner;
use crm_services::{Found, Given, Inputs, find};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::backups::join_as;
use crate::batches::{norelia, open};
use crate::common::{Client, db_of, inside, secret_key};
use crate::copies::{Company, count};
use crate::modules::{MODULES, module, refusal, why};
use crate::objects::{add, close, field, id, object, schema_of};

const CREATE: &str = "crm:create_record";
const FILL: &str = "crm:fill_field";
const ASSIGN: &str = "crm:assign_owner";
const TICKET: &str = "m_support:ticket";
const TICKETS: &str = "/records/support/ticket";

/// A module that calls services, as the workflows will.
struct Calling;

impl Module for Calling {
    fn name(&self) -> &'static str {
        "calling"
    }
    fn dependencies(&self) -> &'static [&'static str] {
        &["services"]
    }
    fn migrations(&self) -> &'static [Migration] {
        &[]
    }
    fn routes(&self) -> Router<Db> {
        Router::new().route("/", post(call))
    }
}

#[derive(Deserialize)]
struct Asked {
    service: String,
    #[serde(default)]
    context: Given,
    values: Inputs,
    /// The person has to have the right to do the same by hand.
    #[serde(default)]
    by_hand: bool,
}

/// Whatever comes of the service, the transaction is kept: another caller could have
/// done something else in it.
async fn call(
    State(db): State<Db>,
    ctx: Context,
    Extension(caller): Extension<Caller>,
    Json(asked): Json<Asked>,
) -> Result<Json<Vec<Found>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let offer = find(&mut tx, &asked.service).await?;
    let call = offer
        .prepare(&mut tx, &asked.context, &asked.values)
        .await?;
    assert_eq!(call.undoable(), offer.undoable);
    if asked.by_hand {
        ctx.require(
            call.needs()
                .ok_or_else(|| Error::Internal("no right".into()))?,
        )?;
    }
    if !call.undoable() {
        drop(tx);
        return Ok(Json(call.send(&db, &caller, &ctx).await?));
    }
    let found = call.run(&mut tx).await;
    tx.commit().await?;
    Ok(Json(found?))
}

/// The CRM, with something that calls services.
pub async fn calling(pool: &PgPool) -> (Db, Router) {
    let mut modules = crm_app::modules();
    modules.push(Box::new(Calling));
    let registry = Registry::new(modules).unwrap();
    let registry = registry.with_scripts(Runner::new(env!("CARGO_BIN_EXE_crm")));
    let db = db_of(pool, &registry).await;
    // The sites of the tests are on this machine.
    let config = OidcConfig {
        public_url: "https://crm.example.com".to_owned(),
        secret_key: secret_key(),
        allow_private_network: true,
    };
    let app = registry.router(db.clone(), Oidc::new(config).unwrap());
    (db, app)
}

pub async fn ask(client: &Client, service: &str, context: Value, values: Value) -> Answer {
    let asked = json!({ "service": service, "context": context, "values": values });
    client.send("POST", "/calling", asked).await
}

type Answer = (StatusCode, Value);

async fn fields(client: &Client, service: &str, context: &str) -> Vec<Value> {
    let path = format!("/services/offers/{service}/fields?{context}");
    let fields = client.ok("GET", &path, Value::Null).await;
    fields.as_array().unwrap().clone()
}

fn keys(fields: &[Value]) -> Vec<&str> {
    let keys = fields.iter().map(|field| field["key"].as_str().unwrap());
    keys.collect()
}

fn one<'a>(fields: &'a [Value], key: &str) -> &'a Value {
    fields.iter().find(|field| field["key"] == key).unwrap()
}

/// Norelia, with tickets and deliveries in a copy that is being changed.
async fn support(pool: &PgPool) -> (Db, Company, Client) {
    let (db, app) = calling(pool).await;
    let norelia = norelia(&db).await;
    let copy = norelia.copy(norelia.input("Recette")).await;
    let mut recette = norelia.within(&copy);
    recette.app = app;
    open(&recette).await;
    let made = module("support", "Support", &["base"]);
    recette.ok("POST", MODULES, made).await;
    add(&recette, "support", object("ticket", "Ticket", "Tickets")).await;
    let delivery = object("delivery", "Livraison", "Livraisons");
    add(&recette, "support", delivery).await;

    let norm = json!({ "labels": { "fr": "Dossier" }, "key": "folder", "pattern": "D-[0-9]{3}",
                       "example": "D-101", "messages": { "fr": "D- puis 3 chiffres." } });
    recette.ok("POST", "/schemas/norms", norm).await;
    let tickets = schema_of(&recette, "m_support.ticket").await;
    let mut folder = field("folder", "Dossier", "text");
    folder["required"] = json!(true);
    folder["norm"] = json!("folder");
    let mut gravity = field("gravity", "Gravité", "number");
    (gravity["minimum"], gravity["maximum"]) = (json!(1), json!(5));
    let mut account = field("account", "Compte", "link");
    account["target"] = json!("accounts");
    for input in [folder, gravity, account] {
        recette.ok("POST", &tickets, input).await;
    }
    let deliveries = schema_of(&recette, "m_support.delivery").await;
    let day = field("day", "Jour", "date");
    recette.ok("POST", &deliveries, day).await;
    (db, norelia, recette)
}

#[sqlx::test(migrations = false)]
async fn the_context_tells_the_fields(pool: PgPool) {
    let (_db, _norelia, recette) = support(&pool).await;
    let ticket = format!("object={TICKET}");
    let asked = fields(&recette, CREATE, &ticket).await;
    let expected = [
        "name",
        "assigned_user_id",
        "extended.folder",
        "extended.gravity",
        "extended.account",
    ];
    assert_eq!(keys(&asked), expected);
    assert_eq!(one(&asked, "name")["required"], true);
    assert_eq!(one(&asked, "assigned_user_id")["type"], "member");
    let folder = one(&asked, "extended.folder");
    assert_eq!(folder["labels"]["fr"], "Dossier");
    assert_eq!(
        (&folder["type"], &folder["required"], &folder["norm"]),
        (&json!("text"), &json!(true), &json!("folder"))
    );
    assert_eq!(one(&asked, "extended.gravity")["type"], "number");
    let account = one(&asked, "extended.account");
    assert_eq!(
        (&account["type"], &account["object"]),
        (&json!("record"), &json!("account"))
    );
    let asked = fields(&recette, CREATE, "object=m_support:delivery").await;
    assert_eq!(keys(&asked), ["name", "assigned_user_id", "extended.day"]);
    let asked = fields(&recette, CREATE, "object=account").await;
    assert_eq!(one(&asked, "status")["choices"][0]["key"], "prospect");
    assert_eq!(one(&asked, "industry")["list"], "accounts.industries");
    assert_eq!(one(&asked, "parent_id")["object"], "account");

    // A new field is there at once: the service knows none.
    let tickets = schema_of(&recette, "m_support.ticket").await;
    let urgent = field("urgent", "Urgent", "boolean");
    recette.ok("POST", &tickets, urgent).await;
    let asked = fields(&recette, CREATE, &ticket).await;
    assert_eq!(keys(&asked).last(), Some(&"extended.urgent"));
    let context = format!("{ticket}&field=extended.urgent");
    let asked = fields(&recette, FILL, &context).await;
    assert_eq!(keys(&asked), ["record", "value"]);
    assert_eq!(one(&asked, "value")["type"], "boolean");
    let asked = fields(&recette, ASSIGN, &ticket).await;
    assert_eq!(keys(&asked), ["record", "user"]);
    assert!(asked.iter().all(|field| field["required"] == true));
}

#[sqlx::test(migrations = false)]
async fn without_its_context_nothing_is_executed(pool: PgPool) {
    let (_db, _norelia, recette) = support(&pool).await;
    let values = json!({ "name": "Panne", "extended.folder": "D-101" });
    let refused = async |service: &str, context: Value, field: &str, reason: &str| {
        let answer = ask(&recette, service, context, values.clone()).await;
        assert_eq!(why(&answer), refusal(422, field, reason));
    };
    let (object, at_field) = ("context.object", "context.field");
    refused(CREATE, json!({}), object, "context_missing").await;
    refused(CREATE, json!({ "object": "" }), object, "context_missing").await;
    for unknown in ["m_support:none", "ticket", "user", "industry"] {
        let context = json!({ "object": unknown });
        refused(CREATE, context.clone(), object, "context_unknown").await;
        refused(ASSIGN, context, object, "context_unknown").await;
    }
    let ticket = json!({ "object": TICKET });
    refused(FILL, ticket.clone(), at_field, "context_missing").await;
    let none = json!({ "object": TICKET, "field": "extended.none" });
    refused(FILL, none, at_field, "context_unknown").await;
    let path = format!("/services/offers/{CREATE}/fields");
    let answer = recette.get(&path).await;
    assert_eq!(why(&answer), refusal(422, object, "context_missing"));
    let answer = ask(&recette, "crm:none", json!({}), json!({})).await;
    assert_eq!(why(&answer), refusal(422, "service", "unknown_service"));

    // A field, then the whole object go away.
    let soon = json!({ "object": TICKET, "field": "extended.soon" });
    let tickets = schema_of(&recette, "m_support.ticket").await;
    let made = field("soon", "Bientôt", "text");
    let made = recette.ok("POST", &tickets, made).await;
    let context = format!("object={TICKET}&field=extended.soon");
    let known = fields(&recette, FILL, &context);
    assert_eq!(keys(&known.await), ["record", "value"]);
    let archive = format!("{tickets}/{}/archive", id(&made));
    recette.ok("POST", &archive, Value::Null).await;
    refused(FILL, soon, at_field, "context_unknown").await;
    let gone = format!("{MODULES}/support/objects/ticket");
    recette.ok("DELETE", &gone, Value::Null).await;
    refused(CREATE, ticket, object, "context_unknown").await;
}

#[sqlx::test(migrations = false)]
async fn a_record_is_whole_or_not_there(pool: PgPool) {
    let (_db, _norelia, recette) = support(&pool).await;
    close(&recette).await;
    let inside = inside(&pool, "Recette").await;
    let tickets = async || count(&inside, "m_support.ticket").await;
    let context = json!({ "object": TICKET });
    let nobody = "01900000-0000-7000-8000-000000000000";
    let right = json!({ "name": "Panne", "extended.folder": "D-101" });
    for (changes, field, reason) in [
        (json!({ "name": null }), "inputs.name", "required"),
        (json!({ "name": "  " }), "inputs.name", "required"),
        (
            json!({ "extended.folder": null }),
            "inputs.extended.folder",
            "required",
        ),
        (
            json!({ "extended.folder": "101" }),
            "inputs.extended.folder",
            "off_norm",
        ),
        (
            json!({ "extended.gravity": 9 }),
            "inputs.extended.gravity",
            "number_out_of_range",
        ),
        (
            json!({ "extended.gravity": "a lot" }),
            "inputs.extended.gravity",
            "number_expected",
        ),
        (
            json!({ "folder": "D-101" }),
            "inputs.folder",
            "unknown_input",
        ),
        (
            json!({ "assigned_user_id": nobody }),
            "inputs.assigned_user_id",
            "unknown_member",
        ),
        // Only found once the record is written: it goes away with the rest.
        (
            json!({ "extended.account": nobody }),
            "inputs.extended.account",
            "unknown_record",
        ),
    ] {
        let mut values = right.clone();
        for (key, value) in changes.as_object().unwrap() {
            values[key] = value.clone();
        }
        let answer = ask(&recette, CREATE, context.clone(), values).await;
        assert_eq!(why(&answer), refusal(422, field, reason), "{changes}");
        assert_eq!(tickets().await, 0, "{changes}");
    }
    let events: i64 =
        sqlx::query_scalar("SELECT count(*) FROM kernel.events WHERE kind LIKE 'm_support:%'")
            .fetch_one(&inside)
            .await
            .unwrap();
    assert_eq!(events, 0);
    let answer = ask(&recette, CREATE, context, right).await;
    assert_eq!(answer.0, 200, "{}", answer.1);
    assert_eq!(tickets().await, 1);
}

#[sqlx::test(migrations = false)]
async fn the_crm_proposes_three_services(pool: PgPool) {
    let (_db, _norelia, recette) = support(&pool).await;
    let role = json!({ "name": "Lecture", "permissions": ["contacts.read", "accounts.read"] });
    let role = recette.ok("POST", "/roles", role).await;
    let ines = join_as(&recette, "ines", &role["id"]).await;
    close(&recette).await;
    let made = async |object: &str, values: Value| {
        let answer = ask(&recette, CREATE, json!({ "object": object }), values).await;
        assert_eq!(answer.0, 200, "{}", answer.1);
        answer.1[0]["record"].as_str().unwrap().to_owned()
    };
    let account = json!({ "name": "Durand", "status": "customer", "website": "durand.fr" });
    let account = made("account", account).await;
    let contact = json!({ "first_name": "Inès", "last_name": "Roy" });
    let contact = made("contact", contact).await;
    let ticket = json!({ "name": "Panne", "extended.folder": "D-101", "extended.gravity": "2",
                         "extended.account": account });
    let ticket = made(TICKET, ticket).await;
    let path = format!("{TICKETS}/{ticket}");
    let shown = recette.ok("GET", &path, Value::Null).await;
    let kept = json!({ "folder": "D-101", "gravity": 2, "account": account });
    assert_eq!(shown["extended"], kept);
    // As if someone had made it.
    let events = format!("{path}/history");
    let history = recette.ok("GET", &events, Value::Null);
    assert!(
        history
            .await
            .to_string()
            .contains("m_support:ticket.created")
    );

    // One field changes, and only this one.
    let fill = async |object: &str, field: &str, record: &str, value: Value| {
        let context = json!({ "object": object, "field": field });
        ask(
            &recette,
            FILL,
            context,
            json!({ "record": record, "value": value }),
        )
        .await
    };
    let answer = fill(TICKET, "extended.gravity", &ticket, json!(4)).await;
    assert_eq!(answer.1, json!([{ "record": ticket }]));
    let shown = recette.ok("GET", &path, Value::Null).await;
    assert_eq!(
        (&shown["name"], &shown["version"]),
        (&json!("Panne"), &json!(2))
    );
    let kept = json!({ "folder": "D-101", "gravity": 4, "account": account });
    assert_eq!(shown["extended"], kept);
    let answer = fill("account", "name", &account, json!("Aciéries Durand")).await;
    assert_eq!(answer.0, 200, "{}", answer.1);
    let shown = recette
        .ok("GET", &format!("/accounts/{account}"), Value::Null)
        .await;
    assert_eq!(
        (&shown["name"], &shown["status"], &shown["website"]),
        (
            &json!("Aciéries Durand"),
            &json!("customer"),
            &json!("durand.fr")
        )
    );
    let answer = fill("contact", "first_name", &contact, json!("Agnès")).await;
    assert_eq!(answer.0, 200, "{}", answer.1);
    let at_contact = format!("/contacts/{contact}");
    let shown = recette.ok("GET", &at_contact, Value::Null).await;
    assert_eq!(
        (&shown["first_name"], &shown["last_name"]),
        (&json!("Agnès"), &json!("Roy"))
    );
    for (field, record, value, on, reason) in [
        (
            "extended.gravity",
            &*ticket,
            json!(9),
            "inputs.value",
            "number_out_of_range",
        ),
        (
            "extended.folder",
            &ticket,
            json!("x"),
            "inputs.value",
            "off_norm",
        ),
        (
            "extended.folder",
            &ticket,
            json!(""),
            "inputs.value",
            "required",
        ),
        (
            "extended.account",
            &ticket,
            json!(contact),
            "inputs.value",
            "unknown_record",
        ),
        (
            "name",
            &account,
            json!("x"),
            "inputs.record",
            "unknown_record",
        ),
        ("name", "x", json!("x"), "inputs.record", "unknown_record"),
    ] {
        let answer = fill(TICKET, field, record, value).await;
        assert_eq!(why(&answer), refusal(422, on, reason), "{field}");
    }

    // Someone else is in charge, for each type of record.
    let me = ines.ok("GET", "/users", Value::Null).await;
    let me = me.as_array().unwrap().iter();
    let me = me.into_iter().find(|one| one["name"] == "ines").unwrap();
    for (object, record, path) in [
        ("account", &account, format!("/accounts/{account}")),
        ("contact", &contact, at_contact),
        (TICKET, &ticket, path),
    ] {
        let values = json!({ "record": record, "user": id(me) });
        let context = json!({ "object": object });
        let answer = ask(&recette, ASSIGN, context.clone(), values).await;
        assert_eq!(answer.0, 200, "{}", answer.1);
        let shown = recette.ok("GET", &path, Value::Null).await;
        assert_eq!(shown["assigned_user_id"], me["id"], "{object}");
        let nobody = json!({ "record": record, "user": record });
        let answer = ask(&recette, ASSIGN, context, nobody).await;
        assert_eq!(why(&answer), refusal(422, "inputs.user", "unknown_member"));
    }

    // The right that it takes by hand is told: whoever calls says if it matters.
    let mut asked = json!({ "service": CREATE, "context": { "object": "contact" },
                            "values": { "last_name": "Roy" }, "by_hand": true });
    assert_eq!(ines.status("POST", "/calling", asked.clone()).await, 403);
    recette.ok("POST", "/calling", asked.clone()).await;
    asked["by_hand"] = json!(false);
    ines.ok("POST", "/calling", asked).await;
}

#[sqlx::test(migrations = false)]
async fn the_crm_sends_an_event_for_whoever_asks(pool: PgPool) {
    const SEND: &str = "crm:send_event";
    let (_db, _norelia, recette) = support(&pool).await;
    let event = json!({ "module": "support", "key": "repaired",
                        "labels": { "fr": "Réparation finie" } });
    let event = recette.ok("POST", "/schemas/events", event).await;
    let schema = format!("/schemas/{}/fields", event["schema_id"].as_str().unwrap());
    let mut day = field("day", "Jour", "date");
    day["required"] = json!(true);
    let mut mark = field("mark", "Note", "number");
    mark["maximum"] = json!(5);
    for input in [day, mark] {
        recette.ok("POST", &schema, input).await;
    }
    let role = json!({ "name": "Lecture", "permissions": ["accounts.read"] });
    let role = recette.ok("POST", "/roles", role).await;
    let ines = join_as(&recette, "ines", &role["id"]).await;
    close(&recette).await;

    let target = "m_support.event:support.repaired";
    let context = json!({ "object": "account", "event": target });
    let asked = fields(&recette, SEND, &format!("object=account&event={target}")).await;
    assert_eq!(keys(&asked), ["record", "extended.day", "extended.mark"]);
    assert_eq!(one(&asked, "record")["object"], "account");
    assert_eq!(one(&asked, "extended.day")["required"], true);
    for (context, field, reason) in [
        (
            json!({ "object": "account" }),
            "context.event",
            "context_missing",
        ),
        (
            json!({ "event": target }),
            "context.object",
            "context_missing",
        ),
        (
            json!({ "object": "account", "event": "m_other.event:other.repaired" }),
            "context.event",
            "context_unknown",
        ),
    ] {
        let answer = ask(&recette, SEND, context, json!({})).await;
        assert_eq!(why(&answer), refusal(422, field, reason));
    }

    let account = json!({ "name": "Durand", "status": "customer" });
    let account = recette.ok("POST", "/accounts", account).await;
    let nobody = uuid::Uuid::now_v7();
    let day = "2027-03-01";
    for (values, field, reason) in [
        (json!({ "extended.day": day }), "inputs.record", "required"),
        (
            json!({ "record": id(&account) }),
            "inputs.extended.day",
            "required",
        ),
        (
            json!({ "record": id(&account), "extended.day": day, "extended.mark": 9 }),
            "inputs.extended.mark",
            "number_out_of_range",
        ),
        (
            json!({ "record": nobody, "extended.day": day }),
            "inputs.record",
            "unknown_record",
        ),
    ] {
        let answer = ask(&recette, SEND, context.clone(), values).await;
        assert_eq!(why(&answer), refusal(422, field, reason));
    }
    let history = format!("/accounts/{}/history", id(&account));
    let told = recette.ok("GET", &history, Value::Null).await;
    assert_eq!(told.as_array().unwrap().len(), 1, "{told}");

    let values = json!({ "record": id(&account), "extended.day": day });
    // By hand, whoever only reads the account sends nothing from it.
    let by_hand = json!({ "service": SEND, "context": context, "values": values,
                          "by_hand": true });
    assert_eq!(ines.send("POST", "/calling", by_hand.clone()).await.0, 403);
    let answer = recette.send("POST", "/calling", by_hand).await;
    assert_eq!(answer.0, 200, "{}", answer.1);
    let told = recette.ok("GET", &history, Value::Null).await;
    assert_eq!(told[0]["kind"], "event.support.repaired");
    let path = format!("/events/{}", answer.1[0]["event"].as_str().unwrap());
    let sent = recette.ok("GET", &path, Value::Null).await.to_string();
    assert!(sent.contains("event.support.repaired"), "{sent}");
    assert_eq!(answer.1[0]["record"], account["id"]);
}
