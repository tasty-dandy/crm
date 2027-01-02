//! Widgets and the layout of screens, with the page of an account and with screens,
//! a relation and a component that the widgets know nothing of.

use std::time::{Duration, Instant};

use std::sync::LazyLock;

use axum::Router;
use axum::extract::State;
use axum::routing::post;
use crm_guards::Kind;
use crm_kernel::auth::Oidc;
use crm_kernel::culture::Names;
use crm_kernel::http::Json;
use crm_kernel::records::RELATION;
use crm_kernel::screens::{Screen, Supplied};
use crm_kernel::uses::{self, Setting};
use crm_kernel::{Context, Db, Migration, Module, Permission, Registry, RegistryError, Result};
use crm_schemas::Table;
use crm_widgets::{Accepted, Component, Place, Reading, STANDARD};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::batches::{add_field, schema};
use crate::common::{Client, app, client, db, db_of, fill, inside};
use crate::guards::{Sites, id, why};
use crate::users::{accept, invite, member, tenant};

const WIDGETS: &str = "/widgets";
const ACCOUNT: &str = "/widgets/screens/account";
const NAMES: Names = Names::new("Essai", "Test", "Prueba", "Test", "Prova");

/// Only screens, as a module that nobody wrote yet would have.
struct Screens(&'static [Screen], &'static [Supplied]);

const SCREENS: &[Screen] = &[Screen {
    key: "home",
    names: NAMES,
    object: None,
}];

impl Module for Screens {
    fn name(&self) -> &'static str {
        "screens"
    }
    fn dependencies(&self) -> &'static [&'static str] {
        &["contacts"]
    }
    fn migrations(&self) -> &'static [Migration] {
        &[]
    }
    fn screens(&self) -> &'static [Screen] {
        self.0
    }
    fn supplied(&self) -> &'static [Supplied] {
        self.1
    }
    /// What a module does before it deletes a relation.
    fn routes(&self) -> Router<Db> {
        async fn gone(
            State(db): State<Db>,
            ctx: Context,
            Json([within, key]): Json<[String; 2]>,
        ) -> Result<()> {
            let mut tx = db.begin(&ctx, Permission::Member).await?;
            let relation = Setting {
                kind: RELATION,
                within: &within,
                key: &key,
            };
            uses::check_none(&mut tx, relation).await
        }
        Router::new().route("/gone", post(gone))
    }
}

/// The components of the program, and one more.
static COMPONENTS: LazyLock<Vec<Component>> = LazyLock::new(|| {
    let gauge = Component {
        key: "gauge".to_owned(),
        names: NAMES.into(),
        reading: Reading::One,
        places: vec![Place {
            key: "level".to_owned(),
            names: NAMES.into(),
            least: 1,
            most: 1,
            accepts: &[Accepted::Information(Kind::Number), Accepted::Calculation],
        }],
        opens: false,
        sorted: None,
        form: None,
    };
    let standard = [0, 2, 6].map(|place: usize| STANDARD[place].clone());
    standard.into_iter().chain([gauge]).collect()
});

fn modules(screens: Screens) -> Vec<Box<dyn Module>> {
    const TABLES: &[Table] = &[
        crm_accounts::TABLE,
        crm_accounts::ADDRESSES,
        crm_contacts::TABLE,
        crm_contacts::EMAIL_TABLE,
        crm_contacts::PHONE_TABLE,
        crm_contacts::LINKS,
        crate::guards::TABLE,
    ];
    vec![
        Box::new(crm_schemas::Schemas { tables: TABLES }),
        Box::new(crm_guards::Guards),
        Box::new(crm_presets::Presets { tables: TABLES }),
        Box::new(crm_services::Services { tables: TABLES }),
        Box::new(crm_widgets::Widgets {
            components: &COMPONENTS,
        }),
        Box::new(crm_accounts::Accounts),
        Box::new(crm_contacts::Contacts),
        Box::new(Sites),
        Box::new(screens),
    ]
}

async fn with_screens(pool: &PgPool) -> Client {
    let registry = Registry::new(modules(Screens(SCREENS, &[]))).unwrap();
    let db = db_of(pool, &registry).await;
    let app = registry.router(db.clone(), Oidc::disabled());
    client(&db, &app, "Tenant").await
}

pub fn information(key: &str) -> Value {
    json!([{ "type": "information", "key": key }])
}

fn count() -> Value {
    json!([{ "type": "calculation", "calculation": "count" }])
}

pub fn widget(title: &str, component: &str, object: &str, definition: Value) -> Value {
    json!({ "labels": { "fr": title }, "component": component, "object": object,
            "definition": definition })
}

/// The contacts, in a list.
fn contacts() -> Value {
    let places =
        json!({ "title": information("record.name"), "right": information("emails.value") });
    widget(
        "Contacts",
        "list",
        "contact",
        json!({ "places": places, "opens": true }),
    )
}

pub fn section(key: &str, content: Value) -> Value {
    json!({ "key": key, "width": "full", "arrangement": "top", "content": content })
}

fn tabs(key: &str, tabs: Value) -> Value {
    json!({ "key": key, "width": "full", "arrangement": "tabs", "tabs": tabs })
}

fn tab(key: &str, sections: Value) -> Value {
    json!({ "key": key, "labels": { "fr": key }, "sections": sections })
}

pub fn placed(key: &str, path: &[&str]) -> Value {
    json!({ "type": "widget", "key": key, "widget": key, "path": path })
}

fn with(mut value: Value, more: Value) -> Value {
    let more = more.as_object().unwrap().clone();
    value.as_object_mut().unwrap().extend(more);
    value
}

fn inner(section: Value) -> Value {
    with(section, json!({ "type": "section" }))
}

/// Saves the layout over the current one.
pub async fn try_save(
    client: &Client,
    screen: &str,
    sections: Value,
) -> (axum::http::StatusCode, Value) {
    let path = format!("{WIDGETS}/screens/{screen}/layout");
    let version = client.ok("GET", &path, Value::Null).await["version"].clone();
    let layout = json!({ "version": version, "sections": sections });
    client.send("PUT", &path, layout).await
}

pub async fn save(client: &Client, screen: &str, sections: Value) -> Value {
    let (status, body) = try_save(client, screen, sections).await;
    assert!(status.is_success(), "{status} {body}");
    body
}

pub async fn add(client: &Client, widget: Value) -> Value {
    client.ok("POST", WIDGETS, widget).await
}

async fn page(client: &Client, screen: &str, record: Option<&Value>) -> Value {
    let record = record.map_or(String::new(), |record| format!("?record={}", id(record)));
    let path = format!("{WIDGETS}/screens/{screen}/page{record}");
    client.ok("GET", &path, Value::Null).await["sections"].clone()
}

/// Keys of everything on a page, in order.
fn keys(sections: &Value) -> Vec<String> {
    fn of(section: &Value, found: &mut Vec<String>) {
        found.push(section["key"].as_str().unwrap().to_owned());
        for item in section["content"].as_array().unwrap() {
            match item["type"].as_str().unwrap() {
                "section" => of(item, found),
                _ => found.push(item["key"].as_str().unwrap().to_owned()),
            }
        }
        for tab in section["tabs"].as_array().unwrap() {
            found.push(tab["key"].as_str().unwrap().to_owned());
            for section in tab["sections"].as_array().unwrap() {
                of(section, found);
            }
        }
    }
    let mut found = Vec::new();
    for section in sections.as_array().unwrap() {
        of(section, &mut found);
    }
    // What the modules supply is always there: it is not what these tests are about.
    found.retain(|key| !key.contains('.') && key != "left-out");
    found
}

fn data_path(screen: &str, key: &str, record: Option<&Value>) -> String {
    let record = record.map_or(String::new(), |record| format!("?record={}", id(record)));
    format!("{WIDGETS}/screens/{screen}/data/{key}{record}")
}

async fn data(client: &Client, screen: &str, key: &str, record: Option<&Value>) -> Value {
    let path = data_path(screen, key, record);
    client.ok("GET", &path, Value::Null).await
}

/// The values of each row.
fn rows(data: &Value) -> Vec<Value> {
    let rows = data["rows"].as_array().unwrap().iter();
    rows.map(|row| row["values"].clone()).collect()
}

fn names(data: &Value) -> Vec<&str> {
    let rows = data["rows"].as_array().unwrap().iter();
    rows.map(|row| row["values"][0].as_str().unwrap()).collect()
}

fn states(data: &Value) -> String {
    let steps = data["steps"].as_array().unwrap().iter();
    let states: Vec<_> = steps.map(|step| step["state"].as_str().unwrap()).collect();
    states.join(" ")
}

async fn account(client: &Client, name: &str, more: Value) -> Value {
    let account = with(json!({ "name": name, "status": "customer" }), more);
    client.ok("POST", "/accounts", account).await
}

async fn contact(client: &Client, name: &str, account: &Value) -> Value {
    let (first, last) = name.split_once(' ').unwrap();
    let contact = json!({ "contact": { "first_name": first, "last_name": last },
                          "account": { "account_id": account["id"] } });
    client.ok("POST", "/contacts", contact).await
}

async fn link(client: &Client, contact: &Value, account: &Value) {
    let path = format!("/contacts/{}/accounts", id(contact));
    let link = json!({ "account_id": account["id"] });
    client.ok("POST", &path, link).await;
}

pub async fn guard(
    client: &Client,
    name: &str,
    object: &str,
    field: &str,
    comparison: &str,
) -> Value {
    let condition = json!({ "type": "field", "field": field, "is": comparison });
    let definition = json!({ "matching": "all", "conditions": [condition] });
    let guard = json!({ "labels": { "fr": name }, "object": object, "definition": definition });
    client.ok("POST", "/guards", guard).await
}

#[sqlx::test(migrations = false)]
async fn a_screen_that_nobody_arranged_stays_as_it_was(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let quai = account(&client, "Quai", json!({})).await;
    let shown = page(&client, "account", Some(&quai)).await;
    let columns: Vec<_> = shown
        .as_array()
        .unwrap()
        .iter()
        .map(|section| {
            let content = section["content"].as_array().unwrap().iter();
            let content: Vec<_> = content.map(|one| one["key"].as_str().unwrap()).collect();
            (section["width"].as_str().unwrap(), content)
        })
        .collect();
    let wide = [
        "workflows.account",
        "relations.account",
        "contacts.contacts",
        "accounts.properties",
        "accounts.addresses",
        "accounts.owner",
    ];
    let expected = vec![
        ("two_thirds", wide.to_vec()),
        ("third", vec!["accounts.history"]),
    ];
    assert_eq!(columns, expected);
    let layout = client
        .ok("GET", &format!("{ACCOUNT}/layout"), Value::Null)
        .await;
    assert_eq!(layout["version"], Value::Null);

    // As it was at some time, without what cannot tell.
    let path = format!("{ACCOUNT}/page?record={}&past=true", id(&quai));
    let past = client.ok("GET", &path, Value::Null).await;
    let first = past["sections"][0]["content"].as_array().unwrap().iter();
    let first: Vec<_> = first.map(|one| one["key"].as_str().unwrap()).collect();
    assert_eq!(first[..2], ["relations.account", "accounts.properties"]);

    // What nobody placed is at the end.
    let supplied = json!([{ "type": "supplied", "key": "accounts.history" }]);
    save(&client, "account", json!([section("top", supplied)])).await;
    let shown = page(&client, "account", Some(&quai)).await;
    assert_eq!(shown[0]["content"][0]["key"], "accounts.history");
    let end = shown[1]["content"].as_array().unwrap().iter();
    let end: Vec<_> = end.map(|one| one["key"].as_str().unwrap()).collect();
    assert_eq!(end, wide);

    // Unknown records and screens.
    let path = format!("{ACCOUNT}/page?record={}", uuid::Uuid::nil());
    assert_eq!(client.get(&path).await.0, 404);
    assert_eq!(client.get(&format!("{ACCOUNT}/page")).await.0, 404);
    let path = format!("{WIDGETS}/screens/unknown/layout");
    assert_eq!(client.get(&path).await.0, 404);
}

#[sqlx::test(migrations = false)]
async fn the_same_widget_goes_on_any_screen(pool: PgPool) {
    let client = with_screens(&pool).await;
    let quai = account(&client, "Quai", json!({})).await;
    let port = account(&client, "Port", json!({ "parent_id": quai["id"] })).await;
    let other = account(&client, "Ailleurs", json!({})).await;
    let louise = contact(&client, "Louise Bertin", &quai).await;
    let hugo = contact(&client, "Hugo Denis", &quai).await;
    contact(&client, "Zoé Martin", &other).await;
    let old = contact(&client, "Paul Ancien", &quai).await;
    let path = format!("/contacts/{}/archive", id(&old));
    client.ok("POST", &path, Value::Null).await;
    // Reached by two accounts.
    link(&client, &hugo, &port).await;
    link(&client, &louise, &port).await;
    let email = json!({ "kind": "work", "value": "hugo@quai.example" });
    let path = format!("/contacts/{}/emails", id(&hugo));
    client.ok("POST", &path, email).await;

    let list = add(&client, contacts()).await;
    assert_eq!(list["key"], "contacts");
    let total = json!({ "places": { "value": count(), "detail": [
        { "type": "text", "labels": { "fr": "personnes" } }] } });
    add(&client, widget("Total", "number", "contact", total)).await;

    // From an account, one relation away.
    let content = json!([
        placed("contacts", &["contacts"]),
        placed("total", &["contacts"])
    ]);
    save(&client, "account", json!([section("top", content)])).await;
    let shown = data(&client, "account", "contacts", Some(&quai)).await;
    assert_eq!(
        rows(&shown),
        [
            json!(["Hugo Denis", ["hugo@quai.example"]]),
            json!(["Louise Bertin", null])
        ]
    );
    assert_eq!(
        (&shown["total"], &shown["rows"][0]["id"]),
        (&json!(2), &hugo["id"])
    );
    let labels = &shown["columns"][1]["labels"]["fr"];
    assert_eq!(labels, "E-mails – Adresse");
    let shown = data(&client, "account", "total", Some(&quai)).await;
    assert_eq!(rows(&shown), [json!([2, null])]);
    assert_eq!(shown["columns"][1]["labels"]["fr"], "personnes");

    // From a contact, its colleagues: once each, and never itself.
    let there = &["accounts", "contacts"];
    let content = json!([placed("contacts", there), placed("total", there)]);
    save(&client, "contact", json!([section("top", content)])).await;
    let shown = data(&client, "contact", "contacts", Some(&louise)).await;
    assert_eq!(names(&shown), ["Hugo Denis"]);
    let shown = data(&client, "contact", "total", Some(&louise)).await;
    assert_eq!(rows(&shown), [json!([1, null])]);
    // The group, its accounts, their contacts.
    let there = &["accounts", "children", "contacts"];
    save(
        &client,
        "contact",
        json!([section("top", json!([placed("contacts", there)]))]),
    )
    .await;
    let shown = data(&client, "contact", "contacts", Some(&louise)).await;
    assert_eq!(names(&shown), ["Hugo Denis"]);

    // Without any record, all of them, or those that a path leads to.
    let all = with(placed("contacts", &[]), json!({ "from": "contact" }));
    let of_groups = json!({ "from": "account", "key": "grouped" });
    let of_groups = with(placed("contacts", &["children", "contacts"]), of_groups);
    save(
        &client,
        "home",
        json!([section("top", json!([all, of_groups]))]),
    )
    .await;
    let shown = data(&client, "home", "contacts", None).await;
    assert_eq!(names(&shown), ["Hugo Denis", "Louise Bertin", "Zoé Martin"]);
    let shown = data(&client, "home", "grouped", None).await;
    assert_eq!(names(&shown), ["Hugo Denis", "Louise Bertin"]);
    assert_eq!(
        keys(&page(&client, "home", None).await),
        ["top", "contacts", "grouped"]
    );
}

#[sqlx::test(migrations = false)]
async fn a_path_starts_from_the_record_of_the_screen(pool: PgPool) {
    let client = with_screens(&pool).await;
    add(&client, contacts()).await;
    let refused = async |screen: &str, placed: Value| {
        let answer = try_save(&client, screen, json!([section("top", json!([placed]))])).await;
        let (status, field, reason) = why(&answer);
        (status, field.to_owned(), reason.to_owned())
    };
    let is = |field: &str, reason: &str| (422, field.to_owned(), reason.to_owned());
    let here = "sections[0].content[0]";
    let from = |object: &str| json!({ "from": object });
    assert_eq!(
        refused("account", with(placed("contacts", &[]), from("contact"))).await,
        is(&format!("{here}.from"), "path_not_from_central")
    );
    let path = format!("{here}.path");
    let far = &["contacts", "accounts", "contacts", "accounts"];
    for (relations, reason) in [
        (&far[..], "path_too_long"),
        (&["accounts"][..], "unknown_relation"),
        // Not a relation to records.
        (&["addresses"], "unknown_relation"),
        (&["children"], "path_leads_elsewhere"),
        (&[], "path_leads_elsewhere"),
    ] {
        let refused = refused("account", placed("contacts", relations)).await;
        assert_eq!(refused, is(&path, reason), "{relations:?}");
    }
    assert_eq!(
        refused("home", placed("contacts", &[])).await,
        is(&format!("{here}.from"), "path_start_needed")
    );
    let guarded = json!({ "from": "contact", "guard": "any" });
    assert_eq!(
        refused("home", with(placed("contacts", &[]), guarded)).await,
        is(&format!("{here}.guard"), "no_central_record")
    );
    assert_eq!(
        refused(
            "account",
            with(placed("contacts", &["contacts"]), json!({ "guard": "any" }))
        )
        .await,
        is(&format!("{here}.guard"), "unknown_guard")
    );

    // One record at a time.
    let details = json!({ "places": { "value": information("floors") } });
    add(&client, widget("Étages", "number", "site", details)).await;
    assert_eq!(
        refused("account", placed("etages", &["sites"])).await,
        is(&path, "single_record_needed")
    );
    assert_eq!(
        refused("account", placed("nowhere", &[])).await,
        is(&format!("{here}.widget"), "unknown_widget")
    );
}

/// Neither the widgets nor the layouts know anything of these.
#[sqlx::test(migrations = false)]
async fn modules_bring_relations_and_components(pool: PgPool) {
    let client = with_screens(&pool).await;
    let path = format!("{WIDGETS}/objects");
    let objects = client.ok("GET", &path, Value::Null).await;
    let account_type = &objects
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["object"] == "account");
    let relations = account_type.unwrap()["relations"]
        .as_array()
        .unwrap()
        .iter();
    let relations: Vec<_> = relations
        .map(|r| {
            (
                r["key"].as_str().unwrap(),
                r["to"].as_str().unwrap(),
                r["many"] == true,
            )
        })
        .collect();
    let expected = [
        ("parent", "account", false),
        ("children", "account", true),
        ("contacts", "contact", true),
        ("sites", "site", true),
    ];
    assert_eq!(relations, expected);
    let components = format!("{WIDGETS}/components");
    let components = client.ok("GET", &components, Value::Null).await;
    assert_eq!(components[3]["key"], "gauge");

    let quai = account(&client, "Quai", json!({})).await;
    for (name, floors) in [("Tour", 12), ("Hangar", 1)] {
        let site =
            json!({ "name": name, "floors": floors, "main": true, "account_id": quai["id"] });
        client.ok("POST", "/sites", site).await;
    }
    let sum = json!([{ "type": "calculation", "calculation": "sum", "of": "floors" }]);
    let gauge = widget(
        "Étages",
        "gauge",
        "site",
        json!({ "places": { "level": sum } }),
    );
    add(&client, gauge).await;
    let content = json!([placed("etages", &["sites"])]);
    save(&client, "account", json!([section("top", content)])).await;
    let shown = data(&client, "account", "etages", Some(&quai)).await;
    assert_eq!(rows(&shown), [json!([13])]);
    let average = json!([{ "type": "calculation", "calculation": "average", "of": "floors" }]);
    let gauge = widget(
        "Moyenne",
        "gauge",
        "site",
        json!({ "places": { "level": average } }),
    );
    add(&client, gauge).await;
    let content = json!([placed("moyenne", &["sites"])]);
    save(&client, "account", json!([section("top", content)])).await;
    let shown = data(&client, "account", "moyenne", Some(&quai)).await;
    assert_eq!(rows(&shown), [json!([6.5])]);
}

#[sqlx::test(migrations = false)]
async fn each_place_takes_what_suits_it(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let schema = schema(&client).await;
    add_field(&client, &schema, "size", "Effectif", "number").await;
    add_field(&client, &schema, "origin", "Origine", "text").await;

    // A property as a column.
    let places = json!({ "information": [
        { "type": "information", "key": "name" }, { "type": "information", "key": "extended.size" },
        { "type": "information", "key": "addresses.city" }, { "type": "information", "key": "status" },
    ] });
    let details = widget(
        "Conditions",
        "details",
        "account",
        json!({ "places": places }),
    );
    add(&client, details).await;
    let shown = json!([placed("conditions", &[])]);
    save(&client, "account", json!([section("top", shown)])).await;
    let quai = account(&client, "Quai", json!({ "extended": { "size": 12 } })).await;
    let shown = data(&client, "account", "conditions", Some(&quai)).await;
    assert_eq!(rows(&shown), [json!(["Quai", 12, null, "customer"])]);
    let status = &shown["columns"][3];
    assert_eq!(
        (&status["kind"], &status["labels"]["fr"]),
        (&json!("choice"), &json!("Statut"))
    );
    assert_eq!(status["choices"][1]["labels"]["fr"], "Client");

    let refused = async |component: &str, definition: Value| {
        let input = widget("Essai", component, "account", definition);
        let answer = client.send("POST", WIDGETS, input).await;
        let (status, field, reason) = why(&answer);
        assert_eq!(status, 422, "{}", answer.1);
        (field.to_owned(), reason.to_owned())
    };
    let named = json!({ "title": information("name") });
    let is = |field: &str, reason: &str| (format!("definition.{field}"), reason.to_owned());
    let place = |key: &str, value: Value| json!({ "places": { key: value } });
    for (component, definition, expected) in [
        (
            "number",
            place("value", information("name")),
            is("places.value[0].key", "unsuited_information"),
        ),
        (
            "number",
            place("value", information("extended.nothing")),
            is("places.value[0].key", "unknown_information"),
        ),
        ("number", json!({}), is("places.value", "place_empty")),
        (
            "number",
            place("level", count()),
            is("places.level", "unknown_place"),
        ),
        (
            "number",
            place(
                "value",
                json!([{ "type": "calculation", "calculation": "sum", "of": "name" }]),
            ),
            is("places.value[0].of", "unsuited_calculation"),
        ),
        (
            "list",
            place("title", information("extended.size")),
            is("places.title[0].key", "unsuited_information"),
        ),
        (
            "list",
            place("title", count()),
            is("places.title[0].calculation", "unsuited_information"),
        ),
        (
            "bars",
            json!({ "places": { "group": information("extended.size"), "value": count() } }),
            is("places.group[0].key", "unsuited_information"),
        ),
        (
            "table",
            place("columns", json!(vec![information("name")[0].clone(); 9])),
            is("places.columns", "too_many_in_place"),
        ),
        (
            "list",
            json!({ "places": named, "sort": { "information": "addresses.city" } }),
            is("sort.information", "unsuited_order"),
        ),
        (
            "list",
            json!({ "places": named, "limit": 51 }),
            is("limit", "out_of_range"),
        ),
        (
            "number",
            json!({ "places": { "value": count() }, "limit": 5 }),
            is("limit", "unsuited_setting"),
        ),
        (
            "list",
            json!({ "places": named, "guard": "nothing" }),
            is("guard", "unknown_guard"),
        ),
        ("rail", json!({}), is("steps", "steps_needed")),
        (
            "rail",
            json!({ "steps": { "type": "guards", "steps": [] } }),
            is("steps.steps", "step_count"),
        ),
        (
            "rail",
            json!({ "steps": { "type": "choice", "information": "industry" } }),
            is("steps.information", "unsuited_information"),
        ),
    ] {
        assert_eq!(
            refused(component, definition.clone()).await,
            expected,
            "{definition}"
        );
    }
    let unknown = ("component".to_owned(), "unknown_component".to_owned());
    assert_eq!(refused("curve", json!({})).await, unknown);

    // Whoever may not change the settings reads them only.
    let quiet = client.ok("GET", WIDGETS, Value::Null).await;
    assert_eq!(quiet.as_array().unwrap().len(), 1);
}

#[sqlx::test(migrations = false)]
async fn records_are_put_in_order_and_in_groups(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, client) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let schema = schema(&client).await;
    add_field(&client, &schema, "since", "Client depuis", "date").await;
    add_field(&client, &schema, "size", "Effectif", "number").await;
    add_field(&client, &schema, "origin", "Origine", "text").await;
    let group = account(&client, "Groupe", json!({})).await;
    let me = client.get("/auth/me").await.1["user"]["id"].clone();
    // By code it would be Austria, Belgium, then Germany.
    for (name, status, country, owner, since, size, origin) in [
        (
            "Port",
            "customer",
            "DE",
            &Value::Null,
            Some("2024-03-12"),
            Some(5),
            Some("Salon"),
        ),
        (
            "Halles",
            "prospect",
            "BE",
            &me,
            Some("2023-09-04"),
            Some(20),
            Some("salon"),
        ),
        ("Quai", "customer", "AT", &Value::Null, None, None, None),
    ] {
        let extended = json!({ "since": since, "size": size, "origin": origin });
        let more = json!({ "status": status, "country": country, "assigned_user_id": owner,
                           "parent_id": group["id"], "extended": extended });
        account(&client, name, more).await;
    }
    let named = |more: Value| {
        with(
            json!({ "places": { "columns": information("name") } }),
            more,
        )
    };
    let by_size = json!({ "sort": { "information": "extended.size", "descending": true } });
    let by = |key: &str, descending: bool| json!({ "sort": { "information": key, "descending": descending } });
    let grouped =
        |by: &str, value: Value| json!({ "places": { "group": information(by), "value": value } });
    let sum = json!([{ "type": "calculation", "calculation": "sum", "of": "extended.size" }]);
    let timeline = json!({ "places": { "date": information("extended.since"),
                                       "title": information("name") } });
    for (title, component, definition) in [
        ("noms", "table", named(json!({ "limit": 2 }))),
        ("tailles", "table", named(by_size)),
        ("etapes", "table", named(by("status", false))),
        ("pays", "table", named(by("country", false))),
        ("responsables", "table", named(by("assigned_user_id", true))),
        ("statuts", "bars", grouped("status", count())),
        ("origines", "bars", grouped("extended.origin", sum)),
        ("arrivees", "timeline", timeline),
    ] {
        add(&client, widget(title, component, "account", definition)).await;
    }
    let titles = [
        "noms",
        "tailles",
        "etapes",
        "pays",
        "responsables",
        "statuts",
        "origines",
        "arrivees",
    ];
    let content: Vec<_> = titles
        .iter()
        .map(|key| placed(key, &["children"]))
        .collect();
    save(&client, "account", json!([section("top", json!(content))])).await;
    let read = async |key: &str| data(&client, "account", key, Some(&group)).await;
    let shown = read("noms").await;
    assert_eq!(
        (names(&shown), &shown["total"]),
        (vec!["Halles", "Port"], &json!(3))
    );
    assert_eq!(names(&read("tailles").await), ["Halles", "Port", "Quai"]);
    // What people read makes the order, not the keys.
    let first = |shown: &Value| names(shown)[0].to_owned();
    assert_eq!(first(&read("etapes").await), "Halles");
    assert_eq!(names(&read("pays").await), ["Port", "Quai", "Halles"]);
    assert_eq!(first(&read("responsables").await), "Halles");
    let shown = rows(&read("statuts").await);
    assert_eq!(shown, [json!(["customer", 2]), json!(["prospect", 1])]);
    // « Salon » and « salon » are the same.
    let shown = rows(&read("origines").await);
    assert_eq!(
        (shown.len(), &shown[0][1], &shown[1]),
        (2, &json!(25), &json!([null, null]))
    );
    let shown = rows(&read("arrivees").await);
    let expected = [
        json!(["2024-03-12", "Port"]),
        json!(["2023-09-04", "Halles"]),
        json!([null, "Quai"]),
    ];
    assert_eq!(shown, expected);
}

#[sqlx::test(migrations = false)]
async fn sections_hold_others_down_to_four_levels(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let quai = account(&client, "Quai", json!({})).await;
    add(&client, contacts()).await;
    let widget = json!([placed("contacts", &["contacts"])]);

    // A tab is not a level: a section with tabs in a tab of another.
    let four = section("four", widget.clone());
    let three = tabs("three", json!([tab("inside", json!([four]))]));
    let two = section("two", json!([inner(three)]));
    let one = tabs(
        "one",
        json!([tab("outside", json!([two])), tab("empty", json!([]))]),
    );
    save(&client, "account", json!([one])).await;
    let shown = keys(&page(&client, "account", Some(&quai)).await);
    // Without the empty tab.
    let expected = [
        "one", "outside", "two", "three", "inside", "four", "contacts",
    ];
    assert_eq!(shown, expected);

    // Moved with what it holds, it makes a fifth level.
    let around = section("zero", json!([inner(one)]));
    let answer = try_save(&client, "account", json!([around])).await;
    let deepest = "sections[0].content[0].tabs[0].sections[0].content[0].tabs[0].sections[0]";
    assert_eq!(why(&answer), (422, deepest, "too_many_section_levels"));
    assert_eq!(answer.1["error"]["max"], 4);

    let refused = async |sections: Value| {
        let answer = try_save(&client, "account", sections).await;
        why(&answer).2.to_owned()
    };
    let itself = section("a", json!([inner(section("a", widget.clone()))]));
    assert_eq!(refused(json!([itself])).await, "section_inside_itself");
    let twice = json!([section("a", json!([])), section("a", json!([]))]);
    assert_eq!(refused(twice).await, "element_twice");
    let mixed = with(tabs("a", json!([])), json!({ "content": widget }));
    assert_eq!(refused(json!([mixed])).await, "tabs_or_content");
    let unknown = json!([section(
        "a",
        json!([{ "type": "supplied", "key": "contacts.x" }])
    )]);
    assert_eq!(refused(unknown).await, "unknown_supplied");
    let wrong = json!([section("A b", json!([]))]);
    assert_eq!(refused(wrong).await, "element_key_format");

    // Another arrangement, with the same content in the same order.
    let two = json!([
        placed("contacts", &["contacts"]),
        with(
            placed("contacts", &["contacts"]),
            json!({ "key": "again", "size": "large" })
        ),
    ]);
    for arrangement in ["left", "top"] {
        let arranged = with(
            section("a", two.clone()),
            json!({ "arrangement": arrangement }),
        );
        save(&client, "account", json!([arranged])).await;
        let shown = page(&client, "account", Some(&quai)).await;
        assert_eq!(shown[0]["arrangement"], arrangement);
        assert_eq!(keys(&shown), ["a", "contacts", "again"]);
        assert_eq!(shown[0]["content"][1]["size"], "large");
    }

    // Two people at once: the second one starts again from what the first one made.
    let path = format!("{ACCOUNT}/layout");
    let before = client.ok("GET", &path, Value::Null).await;
    let mine = json!({ "version": before["version"], "sections": [section("mine", json!([]))] });
    let after = client.ok("PUT", &path, mine.clone()).await;
    assert_ne!(after["version"], before["version"]);
    let answer = client.send("PUT", &path, mine).await;
    assert_eq!(why(&answer), (409, "-", "layout_changed"));
    // As it comes again.
    let old = format!("{path}?version={}", before["version"].as_str().unwrap());
    assert_eq!(client.status("DELETE", &old, Value::Null).await, 409);
    let now = format!("{path}?version={}", after["version"].as_str().unwrap());
    client.ok("DELETE", &now, Value::Null).await;
    let layout = client.ok("GET", &path, Value::Null).await;
    assert_eq!(
        (
            &layout["version"],
            layout["sections"].as_array().unwrap().len()
        ),
        (&Value::Null, 2)
    );
}

#[sqlx::test(migrations = false)]
async fn what_is_hidden_leaves_no_hole(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    guard(
        &client,
        "Avec SIREN",
        "account",
        "registration_number",
        "filled",
    )
    .await;
    add(&client, contacts()).await;
    let details = json!({ "places": { "information": information("vat_number") } });
    add(&client, widget("Fiscal", "details", "account", details)).await;
    let steps = json!({ "type": "choice", "information": "status" });
    add(
        &client,
        widget("Suite", "rail", "account", json!({ "steps": steps })),
    )
    .await;
    let hide = json!({ "hide_when_empty": true });
    let sections = json!([
        section(
            "rail",
            json!([with(
                placed("suite", &[]),
                json!({ "tabs": { "prospect": "people", "customer": "numbers" } })
            )])
        ),
        tabs(
            "tabs",
            json!([
                tab(
                    "people",
                    json!([section(
                        "a",
                        json!([
                            with(placed("contacts", &["contacts"]), hide.clone()),
                            with(placed("fiscal", &[]), hide),
                        ])
                    )])
                ),
                with(
                    tab(
                        "numbers",
                        json!([section(
                            "b",
                            json!([with(
                                placed("contacts", &["contacts"]),
                                json!({ "key": "always" })
                            ),])
                        )])
                    ),
                    json!({ "guard": "avec_siren" })
                ),
            ])
        ),
    ]);
    save(&client, "account", sections.clone()).await;
    let quai = account(&client, "Quai", json!({})).await;
    let shown = async || page(&client, "account", Some(&quai)).await;
    // Nothing to show in the first tab, and the second one is not for this account.
    assert_eq!(keys(&shown().await), ["rail", "suite"]);
    assert_eq!(shown().await[0]["content"][0]["tabs"], json!({}));
    let change = async |more: Value| {
        let path = format!("/accounts/{}", id(&quai));
        let now = client.ok("GET", &path, Value::Null).await;
        let account = with(json!({ "name": "Quai", "status": "customer" }), more);
        let input = json!({ "version": now["version"], "account": account });
        client.ok("PUT", &path, input).await;
    };
    change(json!({ "registration_number": "123" })).await;
    assert_eq!(
        keys(&shown().await),
        ["rail", "suite", "tabs", "numbers", "b", "always"]
    );
    assert_eq!(
        shown().await[0]["content"][0]["tabs"],
        json!({ "customer": "numbers" })
    );
    // Not hidden, it says that there is nothing.
    let empty = data(&client, "account", "always", Some(&quai)).await;
    assert_eq!((rows(&empty), &empty["total"]), (vec![], &json!(0)));
    change(json!({ "vat_number": "FR1" })).await;
    assert_eq!(
        keys(&shown().await),
        ["rail", "suite", "tabs", "people", "a", "fiscal"]
    );
    contact(&client, "Louise Bertin", &quai).await;
    let expected = ["rail", "suite", "tabs", "people", "a", "contacts", "fiscal"];
    assert_eq!(keys(&shown().await), expected);

    // None of them knows how the records were.
    let path = format!("{ACCOUNT}/page?record={}&past=true", id(&quai));
    let past = client.ok("GET", &path, Value::Null).await;
    assert_eq!(keys(&past["sections"]), Vec::<String>::new());

    // Tabs and steps that do not exist.
    let mut wrong = sections;
    wrong[0]["content"][0]["tabs"] = json!({ "prospect": "nowhere" });
    let answer = try_save(&client, "account", wrong.clone()).await;
    let expected = (422, "sections[0].content[0].tabs.prospect", "unknown_tab");
    assert_eq!(why(&answer), expected);
    wrong[0]["content"] = json!([with(
        placed("fiscal", &[]),
        json!({ "tabs": { "x": "people" } })
    )]);
    let answer = try_save(&client, "account", wrong).await;
    assert_eq!(why(&answer).2, "unknown_step");
}

#[sqlx::test(migrations = false)]
async fn a_rail_tells_where_a_record_is(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let schema = schema(&client).await;
    add_field(&client, &schema, "signed", "Signé le", "date").await;
    let columns = [
        "registration_number",
        "vat_number",
        "website",
        "industry",
        "extended.signed",
    ];
    for (i, column) in columns.iter().enumerate() {
        guard(&client, &format!("Étape {i}"), "account", column, "filled").await;
    }
    let steps: Vec<_> = (0..5)
        .map(|i| {
            json!({ "key": format!("s{i}"), "labels": { "fr": format!("Étape {i}") },
                         "guard": format!("etape_{i}") })
        })
        .collect();
    let ordered = json!({ "type": "guards", "steps": steps });
    let free = with(ordered.clone(), json!({ "in_order": false }));
    let field = json!({ "key": "state", "labels": { "fr": "État" }, "type": "list", "multiple": false,
                        "new_list": { "labels": { "fr": "États" } } });
    let path = format!("/schemas/{}/fields", schema.as_str().unwrap());
    client.ok("POST", &path, field).await;
    fill(&client, "etats", &["Un", "Deux", "Trois"]).await;
    let choice = json!({ "type": "choice", "information": "extended.state" });
    let native = json!({ "type": "choice", "information": "status" });
    for (title, steps) in [
        ("ordre", ordered),
        ("libre", free),
        ("liste", choice),
        ("statut", native),
    ] {
        add(
            &client,
            widget(title, "rail", "account", json!({ "steps": steps })),
        )
        .await;
    }
    let titles = ["ordre", "libre", "liste", "statut"];
    let content: Vec<_> = titles.iter().map(|key| placed(key, &[])).collect();
    save(&client, "account", json!([section("top", json!(content))])).await;
    let read = async |key: &str, account: &Value| {
        states(&data(&client, "account", key, Some(account)).await)
    };

    let none = account(&client, "Rien", json!({})).await;
    assert_eq!(read("ordre", &none).await, "now later later later later");
    let two = json!({ "registration_number": "1", "vat_number": "2" });
    let two = account(&client, "Deux", two).await;
    assert_eq!(read("ordre", &two).await, "done done now later later");
    let trade = json!({ "labels": { "fr": "Commerce" } });
    client.ok("POST", "/accounts/industries", trade).await;
    let gap = json!({ "registration_number": "1", "vat_number": "2", "industry": "commerce" });
    let gap = account(&client, "Trou", gap).await;
    assert_eq!(read("ordre", &gap).await, "done done now later later");
    assert_eq!(read("libre", &gap).await, "done done now done later");
    let all = json!({ "registration_number": "1", "vat_number": "2", "industry": "commerce",
                      "website": "https://a.example", "extended": { "signed": "2026-01-05" } });
    let all = account(&client, "Tout", all).await;
    for key in ["ordre", "libre"] {
        assert_eq!(read(key, &all).await, "done done done done done");
    }

    // The values of a choice, in their order.
    assert_eq!(read("liste", &none).await, "now later later");
    let second = json!({ "extended": { "state": "deux" } });
    let second = account(&client, "Second", second).await;
    assert_eq!(read("liste", &second).await, "done now later");
    fill(&client, "etats", &["Quatre"]).await;
    let shown = data(&client, "account", "liste", Some(&second)).await;
    assert_eq!(states(&shown), "done now later later");
    assert_eq!(shown["steps"][3]["labels"]["fr"], "Quatre");
    assert_eq!(read("statut", &none).await, "done now later");

    // A single record at the end of the path.
    let content = json!([placed("ordre", &["children"])]);
    let answer = try_save(&client, "account", json!([section("top", content)])).await;
    assert_eq!(why(&answer).2, "single_record_needed");
    // Without this one, there is no step.
    save(
        &client,
        "account",
        json!([section("top", json!([placed("ordre", &["parent"])]))]),
    )
    .await;
    assert_eq!(read("ordre", &none).await, "");
}

/// A contact has a job title for each of its accounts: that of the account counts.
#[sqlx::test(migrations = false)]
async fn what_a_link_says_is_that_of_the_path(pool: PgPool) {
    let client = with_screens(&pool).await;
    let quai = account(&client, "Quai", json!({})).await;
    let port = account(&client, "Port", json!({})).await;
    let mut people = Vec::new();
    for (name, title) in [
        ("Bertin", "Gérante"),
        ("Martin", "Cuisine"),
        ("Roche", "Cuisine"),
    ] {
        let contact = json!({ "contact": { "last_name": name },
                              "account": { "account_id": quai["id"], "job_title": title } });
        people.push(client.ok("POST", "/contacts", contact).await);
    }
    let path = format!("/contacts/{}/accounts", id(&people[0]));
    let link = json!({ "account_id": port["id"], "job_title": "Conseil" });
    client.ok("POST", &path, link).await;

    let title = "accounts.link.job_title";
    let list = json!({ "places": { "title": information("record.name"), "subtitle": information(title) } });
    add(&client, widget("Contacts", "list", "contact", list)).await;
    let content = json!([placed("contacts", &["contacts"])]);
    save(&client, "account", json!([section("top", content.clone())])).await;
    let shown = data(&client, "account", "contacts", Some(&quai)).await;
    let expected = [
        json!(["Bertin", ["Gérante"]]),
        json!(["Martin", ["Cuisine"]]),
        json!(["Roche", ["Cuisine"]]),
    ];
    assert_eq!(rows(&shown), expected);
    assert_eq!(shown["columns"][1]["labels"]["fr"], "Fonction");
    let shown = data(&client, "account", "contacts", Some(&port)).await;
    assert_eq!(rows(&shown), [json!(["Bertin", ["Conseil"]])]);
    // No link on the way: nothing to say.
    let all = with(placed("contacts", &[]), json!({ "from": "contact" }));
    save(&client, "home", json!([section("top", json!([all]))])).await;
    let shown = data(&client, "home", "contacts", None).await;
    assert_eq!(rows(&shown)[0], json!(["Bertin", null]));
}

/// Hidden records do not count, wherever they are on a path.
#[sqlx::test(migrations = false)]
async fn a_widget_never_tells_more_than_the_person_sees(pool: PgPool) {
    let registry = Registry::new(modules(Screens(SCREENS, &[]))).unwrap();
    let db = db_of(&pool, &registry).await;
    let app = registry.router(db.clone(), Oidc::disabled());
    let (tenant_id, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let joins = async |name: &str, role: Value| {
        let role = with(json!({ "name": name }), role);
        let role = ada.ok("POST", "/roles", role).await;
        let profile = json!({ "name": name, "role_id": role["id"] });
        let profile = ada.ok("POST", "/profiles", profile).await;
        let email = format!("{name}@example.com");
        let token = invite(&ada, &email, &profile).await;
        let session = accept(&app, &token, name).await.1;
        (
            member(&app, &session, tenant_id),
            session["user"]["id"].clone(),
        )
    };
    let (paul, _) = joins("paul", json!({ "permissions": ["accounts.read"] })).await;
    let own = json!({ "permissions": ["accounts.read", "contacts.read"],
                      "scopes": { "accounts.read": "own", "contacts.read": "own" } });
    let (bob, bobs) = joins("bob", own).await;

    let quai = account(&ada, "Quai", json!({ "assigned_user_id": bobs })).await;
    let below = json!({ "assigned_user_id": bobs, "parent_id": quai["id"] });
    let below = account(&ada, "Port", below).await;
    let hidden = account(&ada, "Caché", json!({ "parent_id": quai["id"] })).await;
    let person = async |name: &str, owner: &Value, account: &Value| {
        let contact = json!({ "contact": { "last_name": name, "assigned_user_id": owner },
                              "account": { "account_id": account["id"] } });
        ada.ok("POST", "/contacts", contact).await
    };
    let louise = person("Bertin", &bobs, &quai).await;
    person("Denis", &Value::Null, &quai).await;
    let roche = person("Roche", &bobs, &below).await;
    // Also in an account that Bob does not see: nor what is said of it.
    let path = format!("/contacts/{}/accounts", id(&roche));
    let link = json!({ "account_id": hidden["id"], "job_title": "Conseil" });
    ada.ok("POST", &path, link).await;
    // Seen, but only reached by an account that is not.
    person("Martin", &bobs, &hidden).await;

    // Two contacts or more, among those that the person sees.
    let two = json!({ "type": "related", "relation": "contacts", "quantity": "at_least", "least": 2,
                      "matching": "all", "conditions": [] });
    let two = json!({ "labels": { "fr": "Deux contacts" }, "object": "account",
                      "definition": { "matching": "all", "conditions": [two] } });
    ada.ok("POST", "/guards", two).await;
    guard(
        &ada,
        "Sans SIREN",
        "account",
        "registration_number",
        "empty",
    )
    .await;

    add(&ada, contacts()).await;
    let titles = json!({ "places": { "title": information("record.name"),
                                     "subtitle": information("accounts.link.job_title") } });
    add(&ada, widget("Fonctions", "list", "contact", titles)).await;
    add(
        &ada,
        widget(
            "Total",
            "number",
            "contact",
            json!({ "places": { "value": count() } }),
        ),
    )
    .await;
    let named = json!({ "places": { "title": information("name") } });
    add(&ada, widget("Comptes", "list", "account", named.clone())).await;
    let busy = with(named, json!({ "guard": "deux_contacts" }));
    add(&ada, widget("Suivis", "list", "account", busy)).await;
    let steps = json!([
        { "key": "a", "labels": { "fr": "A" }, "guard": "sans_siren" },
        { "key": "b", "labels": { "fr": "B" }, "guard": "deux_contacts" },
    ]);
    let rail = json!({ "steps": { "type": "guards", "steps": steps } });
    add(&ada, widget("Rail", "rail", "account", rail)).await;
    let through = json!({ "key": "through", "widget": "total" });
    let hide = json!({ "hide_when_empty": true });
    let content = json!([
        placed("contacts", &["contacts"]),
        placed("total", &["contacts"]),
        with(placed("total", &["children", "contacts"]), through),
        placed("fonctions", &["children", "contacts"]),
        placed("comptes", &["children"]),
        with(placed("suivis", &[]), hide),
        placed("rail", &[]),
        // The accounts of the contacts: through what Paul may not see.
        with(
            placed("comptes", &["contacts", "accounts"]),
            json!({ "key": "behind" })
        ),
        with(
            placed("comptes", &["children"]),
            json!({ "key": "guarded", "guard": "deux_contacts" })
        ),
    ]);
    save(&ada, "account", json!([section("top", content)])).await;

    let shown = async |client: &Client| keys(&page(client, "account", Some(&quai)).await);
    let everything = [
        "top",
        "contacts",
        "total",
        "through",
        "fonctions",
        "comptes",
        "suivis",
        "rail",
        "behind",
        "guarded",
    ];
    assert_eq!(shown(&ada).await, everything);
    assert_eq!(
        shown(&bob).await,
        [
            "top",
            "contacts",
            "total",
            "through",
            "fonctions",
            "comptes",
            "rail",
            "behind"
        ]
    );
    assert_eq!(shown(&paul).await, ["top", "comptes", "rail"]);

    // What a module supplies follows the permissions too.
    let supplied = async |client: &Client| {
        let page = page(client, "account", Some(&quai)).await;
        page.to_string().contains("contacts.contacts")
    };
    assert!(supplied(&bob).await && !supplied(&paul).await);

    let read = async |client: &Client, key: &str| data(client, "account", key, Some(&quai)).await;
    assert_eq!(names(&read(&ada, "contacts").await), ["Bertin", "Denis"]);
    assert_eq!(names(&read(&bob, "contacts").await), ["Bertin"]);
    for (key, all, his) in [("total", 2, 1), ("through", 2, 1)] {
        assert_eq!(rows(&read(&ada, key).await), [json!([all])]);
        assert_eq!(rows(&read(&bob, key).await), [json!([his])]);
    }
    let all = rows(&read(&ada, "fonctions").await);
    assert_eq!(all[1], json!(["Roche", ["Conseil"]]));
    let his = rows(&read(&bob, "fonctions").await);
    assert_eq!(his, [json!(["Roche", null])]);
    assert_eq!(names(&read(&ada, "comptes").await), ["Caché", "Port"]);
    assert_eq!(names(&read(&bob, "comptes").await), ["Port"]);
    assert_eq!(names(&read(&ada, "suivis").await), ["Quai"]);
    assert_eq!(rows(&read(&bob, "suivis").await), Vec::<Value>::new());
    assert_eq!(states(&read(&ada, "rail").await), "done done");
    assert_eq!(states(&read(&bob, "rail").await), "done now");
    assert_eq!(states(&read(&paul, "rail").await), "done now");
    // Neither the list, nor the number, nor what is behind.
    for key in ["contacts", "total", "through", "fonctions", "behind"] {
        let answer = paul.get(&data_path("account", key, Some(&quai))).await;
        assert_eq!(why(&answer), (403, "-", "missing_permission"), "{key}");
    }
    // A record that is not seen has no page, and its widgets tell nothing.
    let path = format!("{ACCOUNT}/page?record={}", id(&hidden));
    assert_eq!(bob.get(&path).await.0, 404);
    for key in ["contacts", "total", "rail"] {
        assert_eq!(
            bob.get(&data_path("account", key, Some(&hidden))).await.0,
            404
        );
    }
    // Without any record to start from.
    let all = with(placed("total", &[]), json!({ "from": "contact" }));
    let through = json!({ "from": "account", "key": "through" });
    let through = with(placed("total", &["contacts"]), through);
    save(&ada, "home", json!([section("top", json!([all, through]))])).await;
    for (client, all, through) in [(&ada, 4, 4), (&bob, 3, 2)] {
        assert_eq!(
            rows(&data(client, "home", "total", None).await),
            [json!([all])]
        );
        assert_eq!(
            rows(&data(client, "home", "through", None).await),
            [json!([through])]
        );
    }
    assert_eq!(keys(&page(&paul, "home", None).await), Vec::<String>::new());
    // The page of a contact is not for Paul.
    let path = format!("{WIDGETS}/screens/contact/page?record={}", id(&louise));
    assert_eq!(
        why(&paul.get(&path).await),
        (403, "-", "missing_permission")
    );

    // What can be shown stops where the person does, and only some make it.
    let objects = paul
        .ok("GET", &format!("{WIDGETS}/objects"), Value::Null)
        .await;
    let objects = objects.as_array().unwrap();
    assert_eq!(objects.len(), 1);
    let relations = objects[0]["relations"].as_array().unwrap().iter();
    assert!(relations.map(|r| &r["to"]).all(|to| to == "account"));
    assert_eq!(why(&paul.send("POST", WIDGETS, contacts()).await).0, 403);
    assert_eq!(why(&try_save(&paul, "account", json!([])).await).0, 403);
}

#[sqlx::test(migrations = false)]
async fn what_a_widget_relies_on_stays(pool: PgPool) {
    let client = with_screens(&pool).await;
    let schema = schema(&client).await;
    let size = add_field(&client, &schema, "size", "Effectif", "number").await;
    let size = format!(
        "/schemas/{}/fields/{}",
        schema.as_str().unwrap(),
        size.as_str().unwrap()
    );
    let kept = guard(&client, "Avec site", "account", "website", "filled").await;
    let tabbed = guard(
        &client,
        "Avec SIREN",
        "account",
        "registration_number",
        "filled",
    )
    .await;
    let places = json!({ "value": information("extended.size") });
    let definition = json!({ "places": places, "guard": "avec_site" });
    let saved = add(
        &client,
        widget("Effectif", "number", "account", definition.clone()),
    )
    .await;
    assert_eq!(saved["used_by"], json!([]));
    let used_by =
        json!([{ "object": "widget", "id": saved["id"], "labels": { "fr": "Effectif" } }]);
    let refused = async |path: &str| {
        let answer = client.send("DELETE", path, Value::Null).await;
        assert_eq!(why(&answer), (409, "-", "setting_used"), "{path}");
        answer.1["error"]["used_by"].clone()
    };
    let widget_path = format!("{WIDGETS}/{}", id(&saved));
    let kept = format!("/guards/{}", id(&kept));
    let tabbed = format!("/guards/{}", id(&tabbed));
    assert_eq!(refused(&size).await, used_by);
    assert_eq!(refused(&kept).await, used_by);

    let content = json!([placed("effectif", &["parent"])]);
    let numbers = json!({ "guard": "avec_siren" });
    let numbers = with(tab("numbers", json!([section("a", content)])), numbers);
    save(&client, "account", json!([tabs("tabs", json!([numbers]))])).await;
    for path in [&widget_path, &tabbed] {
        let by = refused(path).await;
        assert_eq!(by[0]["object"], "screen_layout");
        assert_eq!(by[0]["labels"]["fr"], "Fiche d'un compte");
    }
    let detail = client.ok("GET", &widget_path, Value::Null).await;
    assert_eq!(detail["used_by"][0]["object"], "screen_layout");
    // The relations of a path.
    let gone = async |object: &str, key: &str| {
        let answer = client
            .send("POST", "/screens/gone", json!([object, key]))
            .await;
        (
            answer.0.as_u16(),
            answer.1["error"]["used_by"][0]["object"].clone(),
        )
    };
    assert_eq!(
        gone("account", "parent").await,
        (409, json!("screen_layout"))
    );
    assert_eq!(gone("account", "children").await.0, 200);

    // A change that the screens could not follow.
    let other = widget(
        "Effectif",
        "number",
        "contact",
        json!({ "places": { "value": count() } }),
    );
    let answer = client.send("PUT", &widget_path, other).await;
    assert_eq!(why(&answer).2, "path_leads_elsewhere");
    // Its key stays, whatever its title. The same twice changes nothing.
    let renamed = widget("Taille", "number", "account", definition);
    let renamed = client.ok("PUT", &widget_path, renamed).await;
    assert_eq!(
        (&renamed["key"], &renamed["labels"]["fr"]),
        (&json!("effectif"), &json!("Taille"))
    );

    // Once nothing has them, they go away.
    save(&client, "account", json!([])).await;
    for path in [&widget_path, &size, &kept, &tabbed] {
        client.ok("DELETE", path, Value::Null).await;
    }
    let events = client.ok("GET", "/events", Value::Null).await;
    let events = events.as_array().unwrap().iter();
    let events: Vec<_> = events.filter_map(|event| event["event"].as_str()).collect();
    for expected in [
        "widget.created",
        "widget.updated",
        "widget.deleted",
        "screen_layout.changed",
    ] {
        assert!(events.contains(&expected), "{expected} {events:?}");
    }
}

/// Each tenant has its own, and they go with the settings.
#[sqlx::test(migrations = false)]
async fn a_tenant_sees_none_of_the_others(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let ours = client(&db, &app, "Ours").await;
    let theirs = client(&db, &app, "Theirs").await;
    add(&ours, contacts()).await;
    let content = json!([placed("contacts", &["contacts"])]);
    save(&ours, "account", json!([section("top", content)])).await;
    assert_eq!(theirs.ok("GET", WIDGETS, Value::Null).await, json!([]));
    let layout = theirs
        .ok("GET", &format!("{ACCOUNT}/layout"), Value::Null)
        .await;
    assert_eq!(layout["version"], Value::Null);
    let quai = account(&theirs, "Quai", json!({})).await;
    let path = data_path("account", "contacts", Some(&quai));
    assert_eq!(theirs.get(&path).await.0, 404);
}

#[sqlx::test(migrations = false)]
async fn thousands_of_contacts_do_not_hold_the_page(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let quai = account(&client, "Quai", json!({})).await;
    let inside = inside(&pool, "Tenant").await;
    let mut rows = inside.begin().await.unwrap();
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
        "SELECT set_config('app.operation_id', gen_random_uuid()::text, true),
                set_config('app.actor', 'migration', true);
         INSERT INTO contacts.contacts (id, last_name)
         SELECT gen_random_uuid(), 'Contact ' || i FROM generate_series(1, 10000) i;
         INSERT INTO contacts.links (id, contact_id, account_id)
         SELECT gen_random_uuid(), c.id, '{}' FROM contacts.contacts c;",
        id(&quai)
    )))
    .execute(&mut *rows)
    .await
    .unwrap();
    rows.commit().await.unwrap();
    add(&client, contacts()).await;
    let total = json!({ "places": { "value": count() } });
    add(&client, widget("Total", "number", "contact", total)).await;
    let hide = json!({ "hide_when_empty": true });
    let content = json!([
        with(placed("contacts", &["contacts"]), hide),
        placed("total", &["contacts"]),
        with(
            placed("total", &["contacts", "accounts", "contacts"]),
            json!({ "key": "around" })
        ),
    ]);
    save(&client, "account", json!([section("top", content)])).await;
    let start = Instant::now();
    page(&client, "account", Some(&quai)).await;
    let list = data(&client, "account", "contacts", Some(&quai)).await;
    assert_eq!(
        (list["rows"].as_array().unwrap().len(), &list["total"]),
        (10, &json!(10_000))
    );
    for key in ["total", "around"] {
        let total = data(&client, "account", key, Some(&quai)).await;
        assert_eq!(total["rows"][0]["values"][0], 10_000);
    }
    assert!(
        start.elapsed() < Duration::from_secs(5),
        "{:?}",
        start.elapsed()
    );
}

#[test]
fn a_screen_holds_or_nothing_starts() {
    const fn screen(key: &'static str, object: Option<&'static str>) -> Screen {
        Screen {
            key,
            names: NAMES,
            object,
        }
    }
    const fn supplied(key: &'static str, screen: &'static str) -> Supplied {
        Supplied {
            key,
            names: NAMES,
            screen,
            read: None,
            aside: false,
            past: false,
            shows: crm_kernel::views::Shows::Part,
            fields: None,
        }
    }
    let refused = |screens: Screens| match Registry::new(modules(screens)) {
        Err(RegistryError::InvalidScreen { why, .. }) => why,
        other => panic!("{other:?}"),
    };
    let known = const { &[screen("account", None)] };
    assert_eq!(refused(Screens(known, &[])), "is told twice");
    let unknown = const { &[screen("x", Some("nothing"))] };
    assert_eq!(
        refused(Screens(unknown, &[])),
        "shows an unknown type of record"
    );
    let nowhere = const { &[supplied("screens.x", "nowhere")] };
    assert_eq!(refused(Screens(&[], nowhere)), "is for an unknown screen");
    let misnamed = const { &[supplied("contacts.x", "account")] };
    assert_eq!(
        refused(Screens(&[], misnamed)),
        "is not named after its module"
    );
}

/// What a widget would show before it is saved, or placed.
async fn try_preview(
    client: &Client,
    screen: &str,
    draft: Value,
    record: Option<&Value>,
) -> (axum::http::StatusCode, Value) {
    let draft = crate::guards::percent(&draft.to_string());
    let record = record.map_or(String::new(), |record| format!("&record={}", id(record)));
    let path = format!("{WIDGETS}/screens/{screen}/preview?draft={draft}{record}");
    client.get(&path).await
}

/// The same thing as a widget and its place, saved.
fn draft(widget: &Value, path: &[&str]) -> Value {
    json!({ "component": widget["component"], "object": widget["object"],
            "definition": widget["definition"], "path": path })
}

/// The rights and the records of the person count as for what is saved.
#[sqlx::test(migrations = false)]
async fn a_preview_tells_what_the_widget_would(pool: PgPool) {
    let registry = Registry::new(modules(Screens(SCREENS, &[]))).unwrap();
    let db = db_of(&pool, &registry).await;
    let app = registry.router(db.clone(), Oidc::disabled());
    let (tenant_id, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let joins = async |name: &str, role: Value| {
        let role = with(json!({ "name": name }), role);
        let role = ada.ok("POST", "/roles", role).await;
        let profile = json!({ "name": name, "role_id": role["id"] });
        let profile = ada.ok("POST", "/profiles", profile).await;
        let token = invite(&ada, &format!("{name}@example.com"), &profile).await;
        let session = accept(&app, &token, name).await.1;
        let id = session["user"]["id"].clone();
        (member(&app, &session, tenant_id), id)
    };
    let settings = json!({ "permissions": ["accounts.read", "schemas.write"] });
    let (paul, _) = joins("paul", settings).await;
    let own = json!({ "permissions": ["accounts.read", "contacts.read", "schemas.write"],
                      "scopes": { "accounts.read": "own", "contacts.read": "own" } });
    let (bob, bobs) = joins("bob", own).await;
    let reader = json!({ "permissions": ["accounts.read", "contacts.read"] });
    let (eve, _) = joins("eve", reader).await;

    let quai = account(&ada, "Quai", json!({ "assigned_user_id": bobs })).await;
    let hidden = account(&ada, "Caché", json!({ "parent_id": quai["id"] })).await;
    for (name, owner, account) in [
        ("Bertin", &bobs, &quai),
        ("Denis", &Value::Null, &quai),
        ("Martin", &bobs, &hidden),
    ] {
        let contact = json!({ "contact": { "last_name": name, "assigned_user_id": owner },
                              "account": { "account_id": account["id"] } });
        ada.ok("POST", "/contacts", contact).await;
    }
    let mut named = contacts();
    named["definition"]["guard"] = json!("nommes");
    guard(&ada, "Nommés", "contact", "last_name", "filled").await;
    let total = json!({ "places": { "value": count() } });
    let total = widget("Total", "number", "contact", total);
    let mut content = Vec::new();
    let mut drafts = Vec::new();
    for (key, widget) in [("contacts", named), ("total", total)] {
        add(&ada, widget.clone()).await;
        for (more, path) in [
            ("near", &["contacts"][..]),
            ("far", &["children", "contacts"]),
        ] {
            let place = format!("{key}_{more}");
            content.push(with(placed(key, path), json!({ "key": place })));
            drafts.push((place, draft(&widget, path)));
        }
    }
    save(&ada, "account", json!([section("top", json!(content))])).await;

    for (place, draft) in &drafts {
        for client in [&ada, &bob] {
            let (status, seen) = try_preview(client, "account", draft.clone(), Some(&quai)).await;
            assert_eq!(status, 200, "{seen}");
            assert_eq!(seen, data(client, "account", place, Some(&quai)).await);
        }
        // Without the permission to see contacts, at any step of the path.
        let answer = try_preview(&paul, "account", draft.clone(), Some(&quai)).await;
        assert_eq!(why(&answer), (403, "-", "missing_permission"));
        // Not a record that this person sees, nor one at all.
        let answer = try_preview(&bob, "account", draft.clone(), Some(&hidden)).await;
        assert_eq!(answer.0, 404);
        let answer = try_preview(&ada, "account", draft.clone(), None).await;
        assert_eq!(answer.0, 404);
        // Only for those who arrange screens.
        let answer = try_preview(&eve, "account", draft.clone(), Some(&quai)).await;
        assert_eq!(why(&answer), (403, "-", "missing_permission"));
    }
    let seen = try_preview(&bob, "account", drafts[0].1.clone(), Some(&quai)).await;
    assert_eq!(names(&seen.1), ["Bertin"]);
    let seen = try_preview(&bob, "account", drafts[1].1.clone(), Some(&quai)).await;
    assert_eq!(names(&seen.1), Vec::<&str>::new());

    // Without any record to start from.
    let all = with(
        drafts[2].1.clone(),
        json!({ "path": [], "from": "contact" }),
    );
    for (client, total) in [(&ada, 3), (&bob, 2)] {
        let seen = try_preview(client, "home", all.clone(), None).await;
        assert_eq!(rows(&seen.1), [json!([total])]);
    }

    // What could not be saved is not shown either, and tells where it is.
    let list = &drafts[0].1;
    let mut empty = list.clone();
    empty["definition"]["places"] = json!({});
    let mut unknown = list.clone();
    unknown["definition"]["guard"] = json!("nothing");
    for (draft, field, reason) in [
        (empty, "definition.places.title", "place_empty"),
        (unknown, "definition.guard", "unknown_guard"),
        (
            with(list.clone(), json!({ "path": ["children"] })),
            "path",
            "path_leads_elsewhere",
        ),
        (
            with(list.clone(), json!({ "path": [], "from": "contact" })),
            "from",
            "path_not_from_central",
        ),
    ] {
        let answer = try_preview(&ada, "account", draft, Some(&quai)).await;
        assert_eq!(why(&answer), (422, field, reason));
    }
    let answer = try_preview(&ada, "account", json!({ "sql": "" }), Some(&quai)).await;
    assert_eq!(answer.0, 400);

    // From a record of any type, whatever the screens: the same thing.
    let tried = async |client: &Client, from: &str, draft: &Value, record: &Value| {
        let draft = crate::guards::percent(&draft.to_string());
        let path = format!(
            "{WIDGETS}/preview?from={from}&record={}&draft={draft}",
            id(record)
        );
        client.get(&path).await
    };
    for (place, draft) in &drafts {
        for client in [&ada, &bob] {
            let (status, seen) = tried(client, "account", draft, &quai).await;
            assert_eq!(status, 200, "{seen}");
            assert_eq!(seen, data(client, "account", place, Some(&quai)).await);
        }
        let answer = tried(&paul, "account", draft, &quai).await;
        assert_eq!(why(&answer), (403, "-", "missing_permission"));
        assert_eq!(tried(&bob, "account", draft, &hidden).await.0, 404);
        let answer = tried(&eve, "account", draft, &quai).await;
        assert_eq!(why(&answer), (403, "-", "missing_permission"));
    }
    let known = ada.ok("GET", "/contacts?search=Denis", Value::Null).await;
    let denis = &known["items"][0];
    let own = with(drafts[0].1.clone(), json!({ "path": [] }));
    let own = with(
        own,
        json!({ "definition": { "places": { "title": information("record.name") } } }),
    );
    assert_eq!(
        names(&tried(&ada, "contact", &own, denis).await.1),
        ["Denis"]
    );
    assert_eq!(tried(&bob, "contact", &own, denis).await.0, 404);
    // Someone without the right to see contacts, even with one to start from.
    let answer = tried(&paul, "contact", &own, denis).await;
    assert_eq!(why(&answer), (403, "-", "missing_permission"));
    let answer = tried(&ada, "nothing", &own, denis).await;
    assert_eq!(answer.0, 422);
}

/// Built on its own, then placed: nobody has to open a screen to change it.
#[sqlx::test(migrations = false)]
async fn a_widget_changes_wherever_it_is(pool: PgPool) {
    let client = with_screens(&pool).await;
    for (name, field) in [("Un", "name"), ("Deux", "website"), ("Trois", "vat_number")] {
        guard(&client, name, "account", field, "filled").await;
    }
    let step = |key: &str| json!({ "key": key, "labels": { "fr": key }, "guard": key });
    let rail = |keys: &[&str]| {
        let steps: Vec<_> = keys.iter().map(|key| step(key)).collect();
        let steps = json!({ "steps": { "type": "guards", "steps": steps } });
        widget("Ouverture", "rail", "account", steps)
    };
    let made = add(&client, rail(&["un", "deux", "trois"])).await;
    assert_eq!(made["used_by"], json!([]));
    let screens = async || {
        client
            .ok("GET", &format!("{WIDGETS}/screens"), Value::Null)
            .await
    };
    let layout = |screens: &Value| {
        let screens = screens.as_array().unwrap();
        let mut screens = screens.iter();
        screens.find(|one| one["key"] == "account").unwrap()["layout"].clone()
    };
    assert_eq!(layout(&screens().await), Value::Null);
    let linked = with(
        placed("ouverture", &[]),
        json!({ "tabs": { "trois": "more", "un": "more" } }),
    );
    let more = tab("more", json!([]));
    let sections = json!([
        section("top", json!([linked])),
        tabs("below", json!([more]))
    ]);
    let saved = save(&client, "account", sections).await;

    // What uses it leads to the screen.
    let path = format!("{WIDGETS}/{}", id(&made));
    let used = client.ok("GET", &path, Value::Null).await["used_by"][0]["id"].clone();
    assert_eq!(used, saved["id"]);
    assert_eq!(layout(&screens().await), used);

    // A step goes, even if it opens a tab somewhere.
    let version = made["version"].as_str().unwrap();
    let known = format!("{path}?version={version}");
    client.ok("PUT", &known, rail(&["un", "deux"])).await;
    let quai = account(&client, "Quai", json!({})).await;
    let shown = data(&client, "account", "ouverture", Some(&quai)).await;
    assert_eq!(shown["steps"].as_array().unwrap().len(), 2);

    // Whoever read it before is told who changed it.
    let answer = client.send("PUT", &known, rail(&["un", "trois"])).await;
    assert_eq!(why(&answer), (409, "-", "widget_changed"));
    // Where it is placed, it goes on meaning something.
    let elsewhere = widget(
        "Ouverture",
        "number",
        "contact",
        json!({ "places": { "value": count() } }),
    );
    let answer = client.send("PUT", &path, elsewhere).await;
    let place = "sections[0].content[0].path";
    assert_eq!(why(&answer), (422, place, "path_leads_elsewhere"));
}

#[sqlx::test(migrations = false)]
async fn a_screen_and_its_widgets_are_saved_together(pool: PgPool) {
    let registry = Registry::new(modules(Screens(SCREENS, &[]))).unwrap();
    let db = db_of(&pool, &registry).await;
    let app = registry.router(db.clone(), Oidc::disabled());
    let (tenant_id, client) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let quai = account(&client, "Quai", json!({})).await;
    let path = format!("{ACCOUNT}/layout");
    let new = |key: &str, widget: Value| {
        let widget = with(widget, json!({ "key": key }));
        json!({ "type": "new", "widget": widget })
    };
    let widgets = async || client.ok("GET", WIDGETS, Value::Null).await;
    let content = json!([section("top", json!([placed("contacts", &["contacts"])]))]);

    // Nothing is added when the rest is refused.
    let wrong = json!([section("top", json!([placed("contacts", &[])]))]);
    let layout =
        json!({ "version": null, "sections": wrong, "widgets": [new("contacts", contacts())] });
    let answer = client.send("PUT", &path, layout).await;
    let place = "sections[0].content[0].path";
    assert_eq!(why(&answer), (422, place, "path_leads_elsewhere"));
    let mut empty = contacts();
    empty["definition"] = json!({});
    let layout =
        json!({ "version": null, "sections": content, "widgets": [new("contacts", empty)] });
    let answer = client.send("PUT", &path, layout).await;
    let place = "widgets[0].widget.definition.places.title";
    assert_eq!(why(&answer), (422, place, "place_empty"));
    assert_eq!(widgets().await, json!([]));

    // Someone else took this key meanwhile: the screen has the right one.
    let other = widget(
        "Autre",
        "number",
        "contact",
        json!({ "places": { "value": count() } }),
    );
    add(&client, with(other, json!({ "key": "contacts" }))).await;
    let layout =
        json!({ "version": null, "sections": content, "widgets": [new("contacts", contacts())] });
    let saved = client.ok("PUT", &path, layout).await;
    let mine = &saved["sections"][0]["content"][0]["widget"];
    assert_eq!(mine, "contacts_2");
    contact(&client, "Louise Bertin", &quai).await;
    let shown = data(&client, "account", "contacts", Some(&quai)).await;
    assert_eq!(names(&shown), ["Louise Bertin"]);

    // A widget and its path change together: neither would do alone.
    let one = widgets().await[1].clone();
    let used = one["used_by"][0].clone();
    assert_eq!(used["id"], saved["id"]);
    let accounts = json!({ "places": { "title": information("name") } });
    let accounts = widget("Groupe", "list", "account", accounts);
    let change = json!({ "type": "changed", "id": one["id"], "version": one["version"],
                         "widget": accounts });
    let moved = with(
        placed("contacts_2", &["children"]),
        json!({ "key": "group" }),
    );
    let layout = json!({ "version": saved["version"], "widgets": [change],
                         "sections": [section("top", json!([moved]))] });
    let saved = client.ok("PUT", &path, layout.clone()).await;
    assert_eq!(widgets().await[1]["object"], "account");

    // Before and after, in the history.
    let events = client.ok("GET", "/events?limit=5", Value::Null).await;
    assert_eq!(events[0]["event"], "screen_layout.changed", "{events}");
    assert_eq!(events[1]["event"], "widget.updated");
    for i in [0, 1] {
        let event = format!("/events/{}", id(&events[i]));
        let event = client.ok("GET", &event, Value::Null).await;
        let changes = event["changes"].as_array().unwrap();
        let content = changes
            .iter()
            .find(|one| one["key"] == "definition")
            .unwrap();
        assert!(!content["before"].is_null() && !content["after"].is_null());
        assert_ne!(content["before"], content["after"]);
    }

    // Another screen has it: it cannot be about something else any more.
    let here = json!([section("top", json!([placed("contacts_2", &["accounts"])]))]);
    save(&client, "contact", here).await;
    let now = widgets().await[1].clone();
    let change = |version: &Value, widget: Value| {
        let change =
            json!({ "type": "changed", "id": now["id"], "version": version, "widget": widget });
        json!({ "version": saved["version"], "widgets": [change],
                "sections": [section("top", json!([placed("contacts_2", &["contacts"])]))] })
    };
    let answer = client
        .send("PUT", &path, change(&now["version"], contacts()))
        .await;
    let place = "elsewhere.sections[0].content[0].path";
    assert_eq!(why(&answer), (422, place, "path_leads_elsewhere"));

    // Two people: whose version it is now, for a widget as for the screen.
    let role = json!({ "name": "Réglages", "permissions": ["accounts.read", "schemas.write"] });
    let role = client.ok("POST", "/roles", role).await;
    let profile = json!({ "name": "Réglages", "role_id": role["id"] });
    let profile = client.ok("POST", "/profiles", profile).await;
    let token = invite(&client, "paul@example.com", &profile).await;
    let session = accept(&app, &token, "Paul Renaud").await.1;
    let paul = member(&app, &session, tenant_id);
    let renamed = json!({ "labels": { "fr": "Filiales" }, "component": "list", "object": "account",
                          "definition": now["definition"] });
    let one = format!("{WIDGETS}/{}", id(&now));
    paul.ok("PUT", &one, renamed.clone()).await;
    let answer = client
        .send("PUT", &path, change(&now["version"], renamed))
        .await;
    assert_eq!(why(&answer), (409, "-", "widget_changed"));
    assert_eq!(answer.1["error"]["by"], "Paul Renaud");
    save(&paul, "account", json!([])).await;
    let layout = json!({ "version": saved["version"], "sections": [] });
    let answer = client.send("PUT", &path, layout).await;
    assert_eq!(why(&answer), (409, "-", "layout_changed"));
    assert_eq!(answer.1["error"]["by"], "Paul Renaud");

    // A widget that a screen has stays.
    let answer = client.send("DELETE", &one, Value::Null).await;
    assert_eq!(why(&answer), (409, "-", "setting_used"));
    let used = &answer.1["error"]["used_by"];
    assert_eq!(
        (used.as_array().unwrap().len(), &used[0]["object"]),
        (1, &json!("screen_layout"))
    );
    // The screen as it comes again takes no widget away.
    let there = format!("{WIDGETS}/screens/contact/layout");
    let version = client.ok("GET", &there, Value::Null).await["version"].clone();
    let there = format!("{there}?version={}", version.as_str().unwrap());
    client.ok("DELETE", &there, Value::Null).await;
    assert_eq!(widgets().await.as_array().unwrap().len(), 2);
    client.ok("DELETE", &one, Value::Null).await;
}

#[sqlx::test(migrations = false)]
async fn what_a_module_supplies_can_be_removed(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let quai = account(&client, "Quai", json!({})).await;
    let path = format!("{ACCOUNT}/layout");
    let owner = json!({ "type": "supplied", "key": "accounts.owner" });
    let layout = json!({ "version": null, "sections": [section("top", json!([owner]))],
                         // One is placed, and nobody supplies the other.
                         "removed": ["accounts.history", "accounts.owner", "old.widget"] });
    let saved = client.ok("PUT", &path, layout).await;
    assert_eq!(saved["removed"], json!(["accounts.history"]));
    let shown = page(&client, "account", Some(&quai)).await.to_string();
    assert!(!shown.contains("accounts.history"));
    // The others are at the end.
    assert!(shown.contains("left-out") && shown.contains("accounts.addresses"));
    // Put back.
    let layout = json!({ "version": saved["version"], "sections": saved["sections"] });
    let saved = client.ok("PUT", &path, layout).await;
    assert_eq!(saved["removed"], json!([]));
    let shown = page(&client, "account", Some(&quai)).await.to_string();
    assert!(shown.contains("accounts.history"));
}

/// Its name is shown above it, in the languages that it has.
#[sqlx::test(migrations = false)]
async fn a_section_shows_its_name(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let quai = account(&client, "Quai", json!({})).await;
    add(&client, contacts()).await;
    let named = |labels: Value| {
        let section = section("a", json!([placed("contacts", &["contacts"])]));
        json!([with(section, json!({ "labels": labels }))])
    };

    save(
        &client,
        "account",
        named(json!({ "fr": " Équipe ", "en": "Team", "de": "" })),
    )
    .await;
    let shown = page(&client, "account", Some(&quai)).await;
    assert_eq!(shown[0]["labels"], json!({ "fr": "Équipe", "en": "Team" }));

    // Emptied, or never named.
    for labels in [json!({ "fr": " ", "en": "" }), json!({}), Value::Null] {
        save(&client, "account", named(labels)).await;
        let shown = page(&client, "account", Some(&quai)).await;
        assert_eq!(shown[0]["labels"], Value::Null);
    }

    // A translation goes with the name of the tenant.
    let answer = try_save(&client, "account", named(json!({ "en": "Team" }))).await;
    assert_eq!(why(&answer), (422, "sections[0].labels.fr", "required"));
}

#[sqlx::test(migrations = false)]
async fn a_widget_shows_the_billing_address(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let fields = crate::objects::schema_of(&client, "accounts.addresses").await;
    let billing = json!({ "key": "billing", "labels": { "fr": "Facturation" }, "type": "boolean",
                          "only_one": true });
    let billing = client.ok("POST", &fields, billing).await;
    let places = json!({ "information": [
        { "type": "information", "key": "name" },
        { "type": "information", "key": "addresses.extended.billing.city" }] });
    let details = widget("Facture", "details", "account", json!({ "places": places }));
    add(&client, details).await;
    let content = json!([placed("facture", &[])]);
    save(&client, "account", json!([section("top", content)])).await;
    let quai = account(&client, "Quai", json!({})).await;
    let path = format!("/accounts/{}/addresses", quai["id"].as_str().unwrap());
    for (city, billed) in [("Lyon", false), ("Paris", true), ("Brest", false)] {
        let address = json!({ "kind": "billing", "line1": "1 rue X", "city": city,
                              "country": "FR", "extended": { "billing": billed } });
        client.ok("POST", &path, address).await;
    }
    let shown = data(&client, "account", "facture", Some(&quai)).await;
    assert_eq!(rows(&shown), [json!(["Quai", "Paris"])]);
    assert_eq!(shown["columns"][1]["labels"]["fr"], "Facturation – Ville");
    // The field stays as long as the widget needs it.
    let field = format!("{fields}/{}", billing["id"].as_str().unwrap());
    let answer = client.send("DELETE", &field, Value::Null).await;
    assert_eq!(why(&answer).0, 409, "{}", answer.1);
    assert_eq!(answer.1["error"]["reason"], "setting_used", "{}", answer.1);
}
