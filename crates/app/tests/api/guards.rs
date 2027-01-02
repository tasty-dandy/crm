//! Guards, with the modules of the CRM and with one that they know nothing of.

use std::time::{Duration, Instant};

use axum::Router;
use axum::extract::State;
use axum::routing::post;
use crm_guards::Subject;
use crm_kernel::auth::Oidc;
use crm_kernel::culture::Names;
use crm_kernel::events::{Column, ObjectType, names};
use crm_kernel::http::Json;
use crm_kernel::merging::Holding;
use crm_kernel::records::{Relation, Way};
use crm_kernel::structure::{Block, FieldKind, ObjectTable, Shown, Structure};
use crm_kernel::uses::{Setting, Usage};
use crm_kernel::{
    Assignment, Context, Db, IN_CHARGE, Migration, Module, Permission, Registry, Result, TenantTx,
    events,
};
use crm_schemas::Table;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::backups::join_as;
use crate::batches::{CLOSE, add_field, lines, norelia, open, schema};
use crate::common::{Client, app, client, db, db_of, fill, inside};
use crate::updates::{ended, update_of};
use crate::users::{accept, invite, member, tenant};

const GUARDS: &str = "/guards";

pub fn percent(text: &str) -> String {
    let bytes = text.bytes();
    bytes.map(|byte| format!("%{byte:02X}")).collect()
}

fn all(conditions: Value) -> Value {
    json!({ "matching": "all", "conditions": conditions })
}

fn any(conditions: Value) -> Value {
    json!({ "matching": "any", "conditions": conditions })
}

fn is(field: &str, comparison: &str, value: Value) -> Value {
    let mut condition = json!({ "type": "field", "field": field, "is": comparison });
    if !value.is_null() {
        condition["value"] = value;
    }
    condition
}

fn related(relation: &str, quantity: &str, inside: Value) -> Value {
    let mut condition = json!({ "type": "related", "relation": relation, "quantity": quantity,
                                "matching": inside["matching"], "conditions": inside["conditions"] });
    if quantity == "at_least" {
        condition["least"] = json!(2);
    }
    condition
}

fn guard(name: &str, definition: Value) -> Value {
    json!({ "labels": { "fr": name }, "object": "account", "definition": definition })
}

async fn count(client: &Client, object: &str, definition: &Value) -> Value {
    let definition = percent(&definition.to_string());
    let path = format!("{GUARDS}/count?object={object}&definition={definition}");
    client.ok("GET", &path, Value::Null).await
}

async fn try_on(client: &Client, definition: &Value, record: &str) -> Value {
    let definition = percent(&definition.to_string());
    let path = format!("{GUARDS}/try?object=account&definition={definition}&record={record}");
    client.ok("GET", &path, Value::Null).await
}

/// Status, field and reason of an error.
pub fn why((status, body): &(axum::http::StatusCode, Value)) -> (u16, &str, &str) {
    let text = |key: &str| body["error"][key].as_str().unwrap_or("-");
    (status.as_u16(), text("field"), text("reason"))
}

pub fn id(value: &Value) -> &str {
    value["id"].as_str().unwrap()
}

// A module of its own, with every kind of column, reached from the accounts.

const READ: Permission = Permission::new("sites.read");
const NAMES: Names = Names::new("Chantier", "Site", "Obra", "Baustelle", "Cantiere");

crm_kernel::declare_events! { EVENTS:
    CREATED = "site.created", names::CREATED;
}

const fn column(key: &'static str) -> Column {
    Column {
        key,
        names: Names::new(key, key, key, key, key),
    }
}

pub const TABLE: Table = Table {
    target: "sites",
    one: Names::new("Site", "Site", "Sitio", "Standort", "Sito"),
    names: NAMES,
    columns: &[
        column("name"),
        column("floors"),
        column("opened_on"),
        column("main"),
        column("account_id"),
        IN_CHARGE,
    ],
    name: "sites.sites",
    object: "sites.sites",
    read: READ,
    owner: None,
    people: false,
};

static OBJECTS: [ObjectType; 1] = [ObjectType {
    name: "site",
    names: NAMES,
    table: "sites.sites",
    list: None,
    id: "id",
    title: &["name"],
    links: &[("account_id", "account"), (IN_CHARGE.key, "user")],
    fields: TABLE.columns,
    archivable: true,
    parts: &[],
    properties: Some(TABLE.properties()),
    events: EVENTS,
}];

pub struct Sites;

impl Module for Sites {
    fn name(&self) -> &'static str {
        "sites"
    }
    fn dependencies(&self) -> &'static [&'static str] {
        &["accounts", "guards"]
    }
    fn migrations(&self) -> &'static [Migration] {
        &[Migration {
            version: 1,
            sql: "
                CREATE TABLE sites.sites (
                    id uuid PRIMARY KEY,
                    name text NOT NULL,
                    floors int,
                    opened_on date,
                    main boolean NOT NULL DEFAULT false,
                    account_id uuid REFERENCES accounts.accounts (id),
                    assigned_user_id uuid REFERENCES kernel.members (user_id),
                    version int NOT NULL DEFAULT 1,
                    created_at timestamptz NOT NULL DEFAULT now(),
                    updated_at timestamptz NOT NULL DEFAULT now(),
                    archived_at timestamptz
                );
                SELECT kernel.track_table('sites.sites');
                SELECT kernel.guard_records('sites.sites');
                SELECT kernel.allow_inner('sites.sites');",
        }]
    }
    fn permissions(&self) -> &'static [Permission] {
        &[READ]
    }
    fn assignments(&self) -> &'static [Assignment] {
        const {
            &[Assignment {
                object: "site",
                table: "sites.sites",
                column: IN_CHARGE.key,
                changed: CREATED,
                read: READ,
                write: READ,
            }]
        }
    }
    fn objects(&self) -> &'static [ObjectType] {
        &OBJECTS
    }
    fn relations(&self) -> &'static [Relation] {
        const {
            &[
                Relation {
                    key: "sites",
                    from: "account",
                    to: "site",
                    names: NAMES,
                    many: true,
                    way: Way::Back("account_id"),
                },
                Relation {
                    key: "account",
                    from: "site",
                    to: "account",
                    names: NAMES,
                    many: false,
                    way: Way::Column("account_id"),
                },
            ]
        }
    }
    fn structure(&self) -> Option<Structure> {
        Some(Structure {
            block: Block {
                key: "sites",
                names: NAMES,
            },
            tables: const {
                &[ObjectTable {
                    object: "site",
                    names: NAMES,
                    adds: None,
                    read: READ,
                    fields: &[
                        Shown::text("name").required(),
                        Shown::new("floors", FieldKind::Number),
                        Shown::new("opened_on", FieldKind::Date),
                        Shown::new("main", FieldKind::Boolean).required(),
                        Shown::link("assigned_user_id"),
                    ],
                    values: None,
                    parts: &[],
                }]
            },
        })
    }
    fn holdings(&self) -> &'static [Holding] {
        const { &[Holding::stays("sites.sites", "account_id", "only a test")] }
    }
    /// It uses the guard "used".
    fn uses<'a>(
        &'a self,
        _: &'a mut TenantTx,
        setting: &'a Setting<'a>,
    ) -> events::BoxFuture<'a, Result<Vec<Usage>>> {
        Box::pin(async {
            let ours = setting.kind == crm_guards::GUARD && setting.key == "used";
            let usage = || Usage {
                object: "site",
                id: Uuid::nil(),
                labels: NAMES.into(),
            };
            Ok(ours.then(usage).into_iter().collect())
        })
    }
    fn routes(&self) -> Router<Db> {
        Router::new()
            .route("/", post(create))
            .route("/met", post(met))
    }
}

#[derive(Deserialize)]
struct NewSite {
    name: String,
    floors: Option<i32>,
    opened_on: Option<chrono::NaiveDate>,
    main: bool,
    account_id: Option<Uuid>,
}

async fn create(State(db): State<Db>, ctx: Context, Json(site): Json<NewSite>) -> Result<()> {
    let mut tx = db.begin(&ctx, READ).await?;
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO sites.sites (id, name, floors, opened_on, main, account_id)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(id)
    .bind(site.name)
    .bind(site.floors)
    .bind(site.opened_on)
    .bind(site.main)
    .bind(site.account_id)
    .execute(tx.conn())
    .await?;
    events::record(&mut tx, CREATED, id).await?;
    tx.commit().await
}

#[derive(Deserialize)]
struct Asked {
    guard: String,
    object: String,
    id: Option<Uuid>,
    draft: Option<Value>,
    other: Option<Uuid>,
}

/// What a module does with a guard: about a record saved, or being typed.
async fn met(State(db): State<Db>, ctx: Context, Json(asked): Json<Asked>) -> Result<Json<bool>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let subject = match (&asked.draft, asked.id) {
        (Some(draft), _) => Subject::Draft(draft),
        (None, id) => Subject::Saved(id.unwrap()),
    };
    let (key, object) = (&asked.guard, &asked.object);
    let met = crm_guards::is_met(&mut tx, &ctx, key, object, subject, asked.other).await?;
    Ok(Json(met))
}

fn registry() -> Registry {
    const TABLES: &[Table] = &[
        crm_accounts::TABLE,
        crm_accounts::ADDRESSES,
        crm_contacts::TABLE,
        crm_contacts::EMAIL_TABLE,
        crm_contacts::PHONE_TABLE,
        crm_contacts::LINKS,
        TABLE,
    ];
    Registry::new(vec![
        Box::new(crm_schemas::Schemas { tables: TABLES }),
        Box::new(crm_guards::Guards),
        Box::new(crm_accounts::Accounts),
        Box::new(crm_contacts::Contacts),
        Box::new(Sites),
    ])
    .unwrap()
}

async fn with_sites(pool: &PgPool) -> Client {
    let registry = registry();
    let db = db_of(pool, &registry).await;
    let app = registry.router(db.clone(), Oidc::disabled());
    client(&db, &app, "Tenant").await
}

/// Every way to ask about the same conditions gives the same answer, the one
/// expected: `accounts` are those that meet them, by name.
async fn agrees(client: &Client, accounts: &[(String, Value)], definition: Value, met: &[&str]) {
    let input = guard("Essai", definition.clone());
    let saved = client.ok("POST", GUARDS, input).await;
    let key = &saved["key"];
    let list = format!("/accounts?guard={}", key.as_str().unwrap());
    let listed = client.ok("GET", &list, Value::Null).await;
    let listed: Vec<_> = listed["items"].as_array().unwrap().iter().collect();
    let mut found: Vec<_> = listed.iter().map(|a| a["name"].as_str().unwrap()).collect();
    found.sort();
    let mut expected = met.to_vec();
    expected.sort();
    assert_eq!(found, expected, "{definition}");
    let counted = count(client, "account", &definition).await;
    assert_eq!(counted["met"], met.len(), "{definition}");
    assert_eq!(counted["total"], accounts.len());
    for (name, record) in accounts {
        let expected = met.contains(&name.as_str());
        let ask = json!({ "guard": key, "object": "account", "id": record["id"] });
        let answer = client.ok("POST", "/sites/met", ask).await;
        assert_eq!(answer, expected, "{name}, saved: {definition}");
        let ask = json!({ "guard": key, "object": "account", "draft": record });
        let answer = client.ok("POST", "/sites/met", ask).await;
        assert_eq!(answer, expected, "{name}, typed: {definition}");
        let tried = try_on(client, &definition, id(record)).await;
        assert_eq!(tried["met"], expected, "{name}, tried: {definition}");
    }
    let path = format!("{GUARDS}/{}", id(&saved));
    client.ok("DELETE", &path, Value::Null).await;
}

async fn add_multiple(client: &Client, key: &str, kind: &str) {
    let path = format!("/schemas/{}/fields", schema(client).await.as_str().unwrap());
    let field = json!({ "key": key, "labels": { "fr": key }, "type": kind, "multiple": true });
    client.ok("POST", &path, field).await;
}

/// A relation through something that its module does not have.
struct Lost(&'static [Relation]);

impl Module for Lost {
    fn name(&self) -> &'static str {
        "lost"
    }
    fn dependencies(&self) -> &'static [&'static str] {
        &["accounts"]
    }
    fn migrations(&self) -> &'static [Migration] {
        &[]
    }
    fn relations(&self) -> &'static [Relation] {
        self.0
    }
    fn routes(&self) -> Router<Db> {
        Router::new()
    }
}

#[test]
fn the_program_does_not_start_with_a_false_relation() {
    let relation = |key, to, way| Relation {
        key,
        from: "account",
        to,
        names: NAMES,
        many: true,
        way,
    };
    let of_another = Way::Table {
        name: "contacts.links",
        from: "account_id",
        to: "contact_id",
    };
    for (relation, why) in [
        (relation("x", "invoice", Way::Column("id")), "unknown"),
        (relation("x", "account", Way::Column("name")), "lacks"),
        (relation("x", "account", Way::Back("name")), "lacks"),
        (relation("x", "account", of_another), "lacks"),
        (
            relation("parent", "account", Way::Column("parent_id")),
            "twice",
        ),
    ] {
        let mut modules = crm_app::modules();
        modules.push(Box::new(Lost(Box::leak(Box::new([relation])))));
        let error = Registry::new(modules).unwrap_err().to_string();
        assert!(error.contains(why), "{error}");
    }
}

#[sqlx::test(migrations = false)]
async fn both_evaluations_agree(pool: PgPool) {
    let client = with_sites(&pool).await;
    let schema = schema(&client).await;
    for (key, kind) in [
        ("note", "text"),
        ("size", "number"),
        ("since", "date"),
        ("vip", "boolean"),
    ] {
        add_field(&client, &schema, key, key, kind).await;
    }
    add_multiple(&client, "tags", "text").await;
    add_multiple(&client, "years", "number").await;
    let path = format!("/schemas/{}/fields", schema.as_str().unwrap());
    let origin = json!({ "key": "origin", "labels": { "fr": "Origine" }, "type": "list",
                         "new_list": { "labels": { "fr": "Origines" } } });
    client.ok("POST", &path, origin).await;
    fill(&client, "origines", &["Salon", "Web"]).await;
    let colors = json!({ "key": "colors", "labels": { "fr": "Couleurs" }, "type": "list",
                         "multiple": true, "new_list": { "labels": { "fr": "Couleurs" } } });
    client.ok("POST", &path, colors).await;
    fill(&client, "couleurs", &["Rouge", "Bleu"]).await;
    let trade = json!({ "labels": { "fr": "Commerce" } });
    let trade = client.ok("POST", "/accounts/industries", trade).await;
    let food = json!({ "labels": { "fr": "Restauration" }, "parent_id": trade[0]["id"] });
    client.ok("POST", "/accounts/industries", food).await;

    let mut accounts = Vec::new();
    for account in [
        json!({ "name": "Brasserie du Quai", "status": "customer", "industry": "restauration",
                "website": "https://quai.example",
                "extended": { "note": "Été à la MER", "size": 50, "since": "2024-02-29",
                              "vip": true, "tags": ["Été", "Bar"], "years": [2024, 2026],
                              "origin": "salon", "colors": ["rouge", "bleu"] } }),
        json!({ "name": "Garage des Dunes", "status": "prospect", "industry": "commerce",
                "extended": { "note": "ete a la  mer", "size": 50.5, "since": "2024-03-01",
                              "vip": false, "tags": ["Garage"], "years": [2020],
                              "origin": "web", "colors": ["bleu"] } }),
        json!({ "name": "Vide", "status": "inactive", "extended": {} }),
    ] {
        let name = account["name"].as_str().unwrap().to_owned();
        let saved = client.ok("POST", "/accounts", account).await;
        accounts.push((name, saved));
    }
    let (quai, dunes, vide) = ("Brasserie du Quai", "Garage des Dunes", "Vide");
    let nothing = Value::Null;
    for (field, comparison, value, met) in [
        // Case, accents and spaces do not matter.
        ("name", "is", json!(" brasserie du QUAI"), &[quai][..]),
        ("name", "is_not", json!("vide"), &[quai, dunes]),
        ("name", "contains", json!("DÙ Q"), &[quai]),
        ("extended.note", "is", json!("Eté à la mer"), &[quai, dunes]),
        ("extended.note", "is_not", json!("x"), &[quai, dunes]),
        ("extended.note", "contains", json!("100%"), &[]),
        ("extended.note", "contains", json!("É"), &[quai, dunes]),
        ("extended.note", "empty", nothing.clone(), &[vide]),
        ("extended.note", "filled", nothing.clone(), &[quai, dunes]),
        ("website", "empty", nothing.clone(), &[dunes, vide]),
        ("extended.size", "is", json!(50.0), &[quai]),
        ("extended.size", "is_not", json!(50), &[dunes]),
        ("extended.size", "above", json!(50), &[dunes]),
        ("extended.size", "below", json!(50.5), &[quai]),
        (
            "extended.size",
            "between",
            json!([50, 50.5]),
            &[quai, dunes],
        ),
        ("extended.size", "empty", nothing.clone(), &[vide]),
        ("extended.size", "filled", nothing.clone(), &[quai, dunes]),
        ("extended.since", "is", json!("2024-02-29"), &[quai]),
        ("extended.since", "is_not", json!("2024-02-29"), &[dunes]),
        ("extended.since", "above", json!("2024-02-29"), &[dunes]),
        ("extended.since", "below", json!("2024-03-01"), &[quai]),
        (
            "extended.since",
            "between",
            json!(["2024-02-01", "2024-02-29"]),
            &[quai],
        ),
        ("extended.since", "empty", nothing.clone(), &[vide]),
        ("extended.vip", "is", json!(true), &[quai]),
        ("extended.vip", "is", json!(false), &[dunes]),
        ("status", "is", json!("customer"), &[quai]),
        ("status", "is_not", json!("customer"), &[dunes, vide]),
        (
            "status",
            "one_of",
            json!(["prospect", "inactive"]),
            &[dunes, vide],
        ),
        ("extended.origin", "is", json!("salon"), &[quai]),
        ("extended.origin", "is_not", json!("salon"), &[dunes]),
        (
            "extended.origin",
            "one_of",
            json!(["web", "salon"]),
            &[quai, dunes],
        ),
        ("extended.origin", "empty", nothing.clone(), &[vide]),
        ("industry", "is", json!("commerce"), &[dunes]),
        ("industry", "within", json!("commerce"), &[quai, dunes]),
        ("industry", "within", json!("restauration"), &[quai]),
        ("industry", "is_not", json!("commerce"), &[quai]),
        (
            "industry",
            "one_of",
            json!(["commerce", "restauration"]),
            &[quai, dunes],
        ),
        ("industry", "filled", nothing.clone(), &[quai, dunes]),
        ("industry", "empty", nothing.clone(), &[vide]),
        ("extended.colors", "contains", json!("bleu"), &[quai, dunes]),
        ("extended.colors", "contains", json!("rouge"), &[quai]),
        ("extended.colors", "not_contains", json!("rouge"), &[dunes]),
        ("extended.colors", "empty", nothing.clone(), &[vide]),
        ("extended.colors", "filled", nothing.clone(), &[quai, dunes]),
        // This one or that one.
        (
            "name",
            "one_of",
            json!(["VIDE", "garage des dunes"]),
            &[dunes, vide],
        ),
        ("extended.colors", "one_of", json!(["rouge"]), &[quai]),
        (
            "extended.colors",
            "one_of",
            json!(["rouge", "bleu"]),
            &[quai, dunes],
        ),
        ("extended.tags", "one_of", json!(["bar", "hôtel"]), &[quai]),
        // With several values, one is enough.
        ("extended.tags", "is", json!("ete"), &[quai]),
        ("extended.tags", "is_not", json!("ete"), &[dunes]),
        ("extended.tags", "contains", json!("ar"), &[quai, dunes]),
        ("extended.tags", "empty", nothing.clone(), &[vide]),
        ("extended.years", "between", json!([2025, 2027]), &[quai]),
        ("extended.years", "above", json!(2019), &[quai, dunes]),
        ("extended.years", "filled", nothing.clone(), &[quai, dunes]),
        ("addresses", "empty", nothing.clone(), &[quai, dunes, vide]),
        // An access token is nobody.
        ("assigned_user_id", "me", nothing.clone(), &[]),
        (
            "assigned_user_id",
            "empty",
            nothing.clone(),
            &[quai, dunes, vide],
        ),
    ] {
        let definition = all(json!([is(field, comparison, value)]));
        agrees(&client, &accounts, definition, met).await;
    }
    // Each condition tells whether the case matters. By itself, it leaves the accents out.
    for (field, comparison, value, met) in [
        ("name", "is", "Brasserie  dù Quai", &[quai][..]),
        ("name", "is", "brasserie du quai", &[]),
        ("name", "is_not", "vide", &[quai, dunes, vide]),
        ("name", "is_not", "Vide", &[quai, dunes]),
        ("name", "contains", "Quai", &[quai]),
        ("name", "contains", "quai", &[]),
        ("extended.tags", "is", "Ete", &[quai]),
        ("extended.tags", "is", "ete", &[]),
    ] {
        let mut condition = is(field, comparison, json!(value));
        condition["case_sensitive"] = json!(true);
        agrees(&client, &accounts, all(json!([condition])), met).await;
    }
    let mut either = is("name", "one_of", json!(["Vide", "garage des dunes"]));
    either["case_sensitive"] = json!(true);
    agrees(&client, &accounts, all(json!([either])), &[vide]).await;
    // And whether the accents matter, with or without the case. Spaces never do.
    for (field, comparison, value, cased, met) in [
        ("name", "is", "BRASSERIE  du quai", false, &[quai][..]),
        ("name", "is", "Brasserie dù Quai", false, &[]),
        ("extended.note", "is", "ÉTÉ à  la mer", false, &[quai]),
        // The accent apart from its letter is the same text.
        (
            "extended.note",
            "is",
            "E\u{301}te\u{301} a\u{300} la mer",
            false,
            &[quai],
        ),
        ("extended.note", "is", "ete a la mer", false, &[dunes]),
        ("extended.note", "is_not", "ete a la mer", false, &[quai]),
        ("extended.note", "contains", "é", false, &[quai]),
        ("extended.note", "contains", "et", false, &[dunes]),
        ("extended.tags", "is", "été", false, &[quai]),
        ("extended.tags", "is", "Ete", false, &[]),
        ("extended.note", "is", "Été à la MER", true, &[quai]),
        ("extended.note", "is", "Été à la mer", true, &[]),
        ("extended.note", "is", "Ete a la MER", true, &[]),
    ] {
        let mut condition = is(field, comparison, json!(value));
        condition["accent_sensitive"] = json!(true);
        condition["case_sensitive"] = json!(cased);
        agrees(&client, &accounts, all(json!([condition])), met).await;
    }
    // They are only kept where they mean something.
    for (field, comparison, value, kept) in [
        ("name", "is", json!("Vide"), json!(true)),
        ("name", "filled", nothing.clone(), nothing.clone()),
        ("extended.size", "is", json!(50), nothing.clone()),
    ] {
        let mut condition = is(field, comparison, value);
        condition["case_sensitive"] = json!(true);
        condition["accent_sensitive"] = json!(true);
        let input = guard("Essai", all(json!([condition])));
        let saved = client.ok("POST", GUARDS, input).await;
        let saved_condition = &saved["definition"]["conditions"][0];
        assert_eq!(saved_condition["case_sensitive"], kept);
        assert_eq!(saved_condition["accent_sensitive"], kept);
        let path = format!("{GUARDS}/{}", id(&saved));
        client.ok("DELETE", &path, Value::Null).await;
    }
    let customer = is("status", "is", json!("customer"));
    let large = is("extended.size", "above", json!(50));
    let either = json!({ "type": "group", "matching": "any",
                         "conditions": [customer.clone(), large.clone()] });
    let vip = is("extended.vip", "is", json!(true));
    agrees(
        &client,
        &accounts,
        any(json!([customer.clone(), large.clone()])),
        &[quai, dunes],
    )
    .await;
    agrees(&client, &accounts, all(json!([customer, large])), &[]).await;
    agrees(&client, &accounts, all(json!([either, vip])), &[quai]).await;
}

#[sqlx::test(migrations = false)]
async fn related_records_count(pool: PgPool) {
    let client = with_sites(&pool).await;
    let mut accounts = Vec::new();
    // For each one: whether the site is the main one, its floors, its opening.
    for (name, sites) in [
        ("Aucun", vec![]),
        ("Un", vec![(true, json!(3))]),
        // One is the main one, the other has floors.
        ("Deux", vec![(true, Value::Null), (false, json!(5))]),
    ] {
        let account = json!({ "name": name, "status": "customer" });
        let account = client.ok("POST", "/accounts", account).await;
        for (main, floors) in sites {
            let site = json!({ "name": "S", "main": main, "floors": floors,
                               "opened_on": "2024-01-01", "account_id": account["id"] });
            client.ok("POST", "/sites", site).await;
        }
        accounts.push((name.to_owned(), account));
    }
    let main = is("main", "is", json!(true));
    let floors = is("floors", "filled", Value::Null);
    let both = json!([main, floors]);
    for (quantity, inside, met) in [
        ("some", all(json!([])), &["Un", "Deux"][..]),
        ("none", all(json!([])), &["Aucun"]),
        ("at_least", all(json!([])), &["Deux"]),
        // The same site meets both.
        ("some", all(both.clone()), &["Un"]),
        ("none", all(both.clone()), &["Aucun", "Deux"]),
        ("at_least", all(both.clone()), &[]),
        ("some", any(both.clone()), &["Un", "Deux"]),
        ("none", any(both.clone()), &["Aucun"]),
        ("at_least", any(both.clone()), &["Deux"]),
        ("some", all(json!([main])), &["Un", "Deux"]),
    ] {
        let definition = all(json!([related("sites", quantity, inside)]));
        agrees(&client, &accounts, definition, met).await;
    }

    // Tried: how many there are, and how many of them meet the conditions.
    let definition = all(json!([related("sites", "some", all(both))]));
    let tried = try_on(&client, &definition, id(&accounts[2].1)).await;
    assert_eq!(
        tried,
        json!({ "met": false, "found": null, "matching": null, "conditions": [
            { "met": false, "found": 2, "matching": 0, "conditions": [] }
        ] })
    );

    // From one to its only account, and the group of an account being typed.
    let of_un = all(json!([related(
        "account",
        "some",
        all(json!([is("name", "is", json!("un"))]))
    )]));
    assert_eq!(count(&client, "site", &of_un).await["met"], 1);
    let in_group = all(json!([related("parent", "some", all(json!([])))]));
    let saved = client.ok("POST", GUARDS, guard("Groupe", in_group)).await;
    let mut draft = json!({ "name": "Nouveau", "status": "prospect", "extended": {} });
    for (parent, met) in [(Value::Null, false), (accounts[0].1["id"].clone(), true)] {
        draft["parent_id"] = parent;
        let ask = json!({ "guard": saved["key"], "object": "account", "draft": draft });
        assert_eq!(client.ok("POST", "/sites/met", ask).await, met);
    }
    // What is being typed can be anything.
    let strange = json!({ "id": 3, "parent_id": "x", "extended": [] });
    let ask = json!({ "guard": saved["key"], "object": "account", "draft": strange });
    assert_eq!(client.ok("POST", "/sites/met", ask).await, false);
}

#[sqlx::test(migrations = false)]
async fn linked_tables_are_reached_too(pool: PgPool) {
    let client = with_sites(&pool).await;
    let mut accounts = Vec::new();
    for (name, addresses) in [
        ("Aucune", vec![]),
        ("Nantes", vec![("billing", "Nantes", "FR")]),
        // One is in France, the other is where goods go.
        (
            "Deux",
            vec![("billing", "Lyon", "FR"), ("shipping", "Gent", "BE")],
        ),
    ] {
        let id = client.create(name, None).await;
        for (kind, city, country) in addresses {
            let address = json!({ "kind": kind, "line1": "1 rue", "city": city,
                                  "country": country });
            let path = format!("/accounts/{id}/addresses");
            client.ok("POST", &path, address).await;
        }
        let path = format!("/accounts/{id}");
        accounts.push((name.to_owned(), client.ok("GET", &path, Value::Null).await));
    }
    let france = is("country", "is", json!("FR"));
    let shipping = is("kind", "is", json!("shipping"));
    for (quantity, inside, met) in [
        ("some", all(json!([])), &["Nantes", "Deux"][..]),
        ("none", all(json!([])), &["Aucune"]),
        ("at_least", all(json!([])), &["Deux"]),
        ("some", all(json!([france])), &["Nantes", "Deux"]),
        ("some", all(json!([france, shipping])), &[]),
        ("some", any(json!([france, shipping])), &["Nantes", "Deux"]),
        ("at_least", any(json!([france, shipping])), &["Deux"]),
        (
            "some",
            all(json!([is("city", "contains", json!("GEN"))])),
            &["Deux"],
        ),
    ] {
        let definition = all(json!([related("addresses", quantity, inside)]));
        agrees(&client, &accounts, definition, met).await;
    }
    // While they are typed, before any is saved.
    let definition = all(json!([related("addresses", "some", all(json!([france])))]));
    client
        .ok("POST", GUARDS, guard("En France", definition))
        .await;
    let met = async |draft: Value| {
        let ask = json!({ "guard": "en_france", "object": "account", "draft": draft });
        client.ok("POST", "/sites/met", ask).await
    };
    let nantes = &accounts[1].1["id"];
    assert_eq!(
        met(json!({ "addresses": [{ "country": "FR" }] })).await,
        true
    );
    assert_eq!(
        met(json!({ "addresses": [{ "country": 3 }, "x"] })).await,
        false
    );
    assert_eq!(met(json!({ "id": nantes, "addresses": [] })).await, false);
    assert_eq!(met(json!({ "id": nantes })).await, true);
    let nowhere = all(json!([related(
        "addresses",
        "some",
        all(json!([is("country", "is", json!("ZZ"))]))
    )]));
    let answer = client
        .send("POST", GUARDS, guard("Nulle part", nowhere))
        .await;
    assert_eq!(why(&answer).2, "unknown_list_value");
}

/// Adds a property, and gives its address.
async fn field_of(client: &Client, target: &str, field: Value) -> String {
    let path = format!("/schemas/tables/{target}");
    let schema = client.ok("PUT", &path, Value::Null).await;
    let path = format!("/schemas/{}/fields", id(&schema));
    let made = client.ok("POST", &path, field).await;
    format!("{path}/{}", id(&made))
}

/// What the company adds to the linked tables counts like the rest.
#[sqlx::test(migrations = false)]
async fn properties_of_linked_tables_count(pool: PgPool) {
    let client = with_sites(&pool).await;
    let hours = json!({ "key": "hours", "labels": { "fr": "Horaires" }, "type": "text",
                        "multiple": false });
    let hours = field_of(&client, "accounts.addresses", hours).await;
    let days = json!({ "key": "days", "labels": { "fr": "Jours" }, "type": "list",
                       "multiple": true, "new_list": { "labels": { "fr": "Jours" } } });
    let days = field_of(&client, "accounts.addresses", days).await;
    fill(&client, "jours", &["Lundi", "Mardi", "Fermé"]).await;
    let mut accounts = Vec::new();
    for (name, addresses) in [
        ("Aucune", vec![]),
        ("Rien", vec![json!({})]),
        (
            "Une",
            vec![json!({ "hours": "Été", "days": ["lundi", "mardi"] })],
        ),
        // One has the hours, the other the day.
        (
            "Deux",
            vec![json!({ "hours": "ete" }), json!({ "days": ["lundi"] })],
        ),
    ] {
        let id = client.create(name, None).await;
        for extended in addresses {
            let address = json!({ "kind": "billing", "line1": "1 rue", "city": "Brest",
                                  "country": "FR", "extended": extended });
            let path = format!("/accounts/{id}/addresses");
            client.ok("POST", &path, address).await;
        }
        let path = format!("/accounts/{id}");
        accounts.push((name.to_owned(), client.ok("GET", &path, Value::Null).await));
    }
    let summer = is("extended.hours", "is", json!("ETE"));
    let monday = is("extended.days", "contains", json!("lundi"));
    for (quantity, inside, met) in [
        ("some", all(json!([summer])), &["Une", "Deux"][..]),
        ("some", all(json!([monday])), &["Une", "Deux"]),
        ("some", all(json!([summer, monday])), &["Une"]),
        ("at_least", any(json!([summer, monday])), &["Deux"]),
        ("none", any(json!([summer, monday])), &["Aucune", "Rien"]),
        (
            "some",
            all(json!([is("extended.days", "empty", Value::Null)])),
            &["Rien", "Deux"],
        ),
        (
            "some",
            all(json!([is("extended.days", "one_of", json!(["mardi"]))])),
            &["Une"],
        ),
        (
            "some",
            all(json!([is("extended.days", "not_contains", json!("mardi"))])),
            &["Deux"],
        ),
    ] {
        let definition = all(json!([related("addresses", quantity, inside)]));
        agrees(&client, &accounts, definition, met).await;
    }

    // They are kept, as well as the value, while a guard relies on them.
    let open = is("extended.days", "one_of", json!(["lundi", "ferme"]));
    let definition = all(json!([related(
        "addresses",
        "some",
        all(json!([summer, open]))
    )]));
    let saved = client.ok("POST", GUARDS, guard("Ouvert", definition)).await;
    let values = client
        .ok("GET", "/schemas/lists/jours/values", Value::Null)
        .await;
    let mut values = values.as_array().unwrap().iter();
    let closed = values.find(|value| value["key"] == "ferme").unwrap();
    let closed = format!("/schemas/lists/jours/values/{}", id(closed));
    client
        .ok("POST", &format!("{closed}/archive"), Value::Null)
        .await;
    for path in [&hours, &days] {
        let answer = client.send("DELETE", path, Value::Null).await;
        assert_eq!(why(&answer), (409, "-", "setting_used"), "{path}");
        assert_eq!(answer.1["error"]["used_by"][0]["id"], saved["id"]);
        client
            .ok("POST", &format!("{path}/archive"), Value::Null)
            .await;
    }
    let list = client
        .ok("GET", "/accounts?guard=ouvert", Value::Null)
        .await;
    assert_eq!(list["total"], 1);
    let guards = client.ok("GET", GUARDS, Value::Null).await;
    assert_eq!(guards[0]["problem"], Value::Null);
}

/// The link between a contact and an account has its own properties.
#[sqlx::test(migrations = false)]
async fn properties_of_a_link_count(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let influence = json!({ "key": "influence", "labels": { "fr": "Influence" }, "type": "number",
                            "multiple": false });
    let influence = field_of(&client, "contacts.links", influence).await;
    let roles = json!({ "key": "roles", "labels": { "fr": "Rôles" }, "type": "text",
                        "multiple": true });
    let roles = field_of(&client, "contacts.links", roles).await;
    // A contact can have the same one: it says something else.
    let own = json!({ "key": "influence", "labels": { "fr": "Influence" }, "type": "number",
                      "multiple": false });
    let own = field_of(&client, "contacts", own).await;
    let quai = client.create("Quai", None).await;
    let dunes = client.create("Dunes", None).await;
    let contact = json!({
        "contact": { "last_name": "Riou", "extended": { "influence": 1 } },
        "account": { "account_id": quai, "extended": { "influence": 9, "roles": ["Achat", "Paie"] } },
    });
    let contact = client.ok("POST", "/contacts", contact).await;
    let link = json!({ "account_id": dunes, "extended": { "influence": 2 } });
    let path = format!("/contacts/{}/accounts", id(&contact));
    client.ok("POST", &path, link).await;

    let strong = is("link.extended.influence", "above", json!(5));
    let buys = is("link.extended.roles", "is", json!("achat"));
    for (inside, met) in [
        (all(json!([strong])), 1),
        (all(json!([strong, buys])), 1),
        (
            all(json!([is("link.extended.roles", "empty", Value::Null)])),
            1,
        ),
        (
            all(json!([is(
                "link.extended.influence",
                "filled",
                Value::Null
            )])),
            2,
        ),
        (all(json!([is("extended.influence", "above", json!(5))])), 0),
    ] {
        let definition = all(json!([related("contacts", "some", inside)]));
        let counted = count(&client, "account", &definition).await;
        assert_eq!(counted["met"], met, "{definition}");
    }
    // From the contact, this account and no other.
    let at_quai = is("name", "is", json!("quai"));
    let at_dunes = is("name", "is", json!("dunes"));
    for (account, met) in [(at_quai, 1), (at_dunes, 0)] {
        let inside = all(json!([account, strong]));
        let definition = all(json!([related("accounts", "some", inside)]));
        assert_eq!(count(&client, "contact", &definition).await["met"], met);
    }

    let inside = all(json!([strong, buys]));
    let definition = all(json!([related("contacts", "some", inside)]));
    client
        .ok("POST", GUARDS, guard("Décideur", definition))
        .await;
    for path in [&influence, &roles] {
        let answer = client.send("DELETE", path, Value::Null).await;
        assert_eq!(why(&answer), (409, "-", "setting_used"), "{path}");
    }
    // The one of the contacts is not the one of the link: only its values keep it.
    let answer = client.send("DELETE", &own, Value::Null).await;
    assert_eq!(why(&answer), (409, "-", "property_used"));
}

/// The settings can come from elsewhere: what a guard names may be gone. It is
/// told, and nothing goes on as if the condition was met, or was not there.
#[sqlx::test(migrations = false)]
async fn what_is_gone_is_told(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    client.create("Quai", None).await;
    let customer = all(json!([is("status", "filled", Value::Null)]));
    client.ok("POST", GUARDS, guard("Actif", customer)).await;
    let tenant = inside(&pool, "Tenant").await;
    for (condition, reason) in [
        (
            is("extended.gone", "filled", Value::Null),
            "unknown_information",
        ),
        (
            related(
                "addresses",
                "some",
                all(json!([is("extended.gone", "filled", Value::Null)])),
            ),
            "unknown_information",
        ),
        (related("gone", "none", all(json!([]))), "unknown_relation"),
    ] {
        let mut change = tenant.begin().await.unwrap();
        sqlx::raw_sql(
            "SELECT set_config('app.operation_id', gen_random_uuid()::text, true),
                    set_config('app.actor', 'migration', true)",
        )
        .execute(&mut *change)
        .await
        .unwrap();
        sqlx::query("UPDATE guards.guards SET definition = $1")
            .bind(all(json!([condition])))
            .execute(&mut *change)
            .await
            .unwrap();
        change.commit().await.unwrap();
        let guards = client.ok("GET", GUARDS, Value::Null).await;
        assert_eq!(guards[0]["problem"]["reason"], reason);
        let list = client.get("/accounts?guard=actif").await;
        assert_eq!(why(&list), (409, "guard", reason));
    }
}

/// Settings that are locked can still be tried.
#[sqlx::test(migrations = false)]
async fn a_locked_guard_is_tried(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let quai = client.create("Quai", None).await;
    let named = all(json!([is("name", "is", json!("quai"))]));
    let saved = client
        .ok("POST", GUARDS, guard("Quai", named.clone()))
        .await;
    let tenant = inside(&pool, "Tenant").await;
    sqlx::query("UPDATE kernel.settings_lock SET locked = true")
        .execute(&tenant)
        .await
        .unwrap();
    let path = format!("{GUARDS}/{}", id(&saved));
    let change = json!({ "labels": saved["labels"], "definition": named });
    for (method, path, body) in [
        ("POST", GUARDS, guard("Autre", named.clone())),
        ("PUT", &path, change),
        ("DELETE", &path, Value::Null),
    ] {
        let answer = client.send(method, path, body).await;
        assert_eq!(why(&answer), (409, "-", "settings_locked"), "{method}");
    }
    assert_eq!(count(&client, "account", &named).await["met"], 1);
    assert_eq!(try_on(&client, &named, &quai).await["met"], true);
    let list = client.ok("GET", "/accounts?guard=quai", Value::Null).await;
    assert_eq!(list["total"], 1);
}

/// A list that takes several values from now on, or no longer, means the same.
#[sqlx::test(migrations = false)]
async fn a_guard_follows_the_answers_of_a_list(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let path = format!(
        "/schemas/{}/fields",
        schema(&client).await.as_str().unwrap()
    );
    let origin = json!({ "key": "origin", "labels": { "fr": "Origine" }, "type": "list",
                         "new_list": { "labels": { "fr": "Origines" } } });
    let origin = client.ok("POST", &path, origin).await;
    fill(&client, "origines", &["Salon", "Web"]).await;
    let account = json!({ "name": "Quai", "status": "customer",
                          "extended": { "origin": "salon" } });
    client.ok("POST", "/accounts", account).await;
    let definition = all(json!([is("extended.origin", "is", json!("salon"))]));
    client
        .ok("POST", GUARDS, guard("Du salon", definition.clone()))
        .await;
    for multiple in [true, false] {
        let change = json!({ "labels": { "fr": "Origine" }, "multiple": multiple,
                             "required": false, "position": 0 });
        let path = format!("{path}/{}", id(&origin));
        client.ok("PUT", &path, change).await;
        let list = client.ok("GET", "/accounts?guard=du_salon", Value::Null);
        assert_eq!(list.await["total"], 1);
        let guards = client.ok("GET", GUARDS, Value::Null).await;
        assert_eq!(guards[0]["problem"], Value::Null);
        let path = format!("{GUARDS}/{}", id(&guards[0]));
        let same = json!({ "labels": { "fr": "Du salon" }, "definition": guards[0]["definition"] });
        let saved = client.ok("PUT", &path, same).await;
        let expected = if multiple { "contains" } else { "is" };
        assert_eq!(saved["definition"]["conditions"][0]["is"], expected);
    }
}

#[sqlx::test(migrations = false)]
async fn contacts_of_an_account(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let contacts = client
        .ok("PUT", "/schemas/tables/contacts", Value::Null)
        .await;
    add_field(&client, &contacts["id"], "main", "Principal", "boolean").await;
    let quai = client.create("Quai", None).await;
    let dunes = client.create("Dunes", None).await;
    let mut people = Vec::new();
    for (account, main, emails) in [
        (&quai, true, json!([])),
        (
            &quai,
            false,
            json!([{ "kind": "work", "value": "a@example.com" }]),
        ),
        (&dunes, false, json!([])),
    ] {
        let contact = json!({ "contact": { "last_name": "Riou", "extended": { "main": main } },
                              "emails": emails,
                              "account": { "account_id": account, "job_title": main.then_some("Gérante") } });
        people.push(client.ok("POST", "/contacts", contact).await);
    }
    let main = is("extended.main", "is", json!(true));
    let email = is("emails", "filled", Value::Null);
    let met = async |quantity: &str, inside: Value| {
        let definition = all(json!([related("contacts", quantity, inside)]));
        count(&client, "account", &definition).await["met"].clone()
    };
    assert_eq!(met("some", all(json!([main]))).await, 1);
    assert_eq!(met("some", all(json!([main, email]))).await, 0);
    assert_eq!(met("some", any(json!([main, email]))).await, 1);
    assert_eq!(met("none", all(json!([]))).await, 0);
    // What they do in this account is told by the link.
    let manager = is("link.job_title", "is", json!("gerante"));
    assert_eq!(met("some", all(json!([manager, main]))).await, 1);
    assert_eq!(met("some", all(json!([manager, email]))).await, 0);
    let path = format!("/contacts/{}/archive", id(&people[2]));
    client.ok("POST", &path, Value::Null).await;
    assert_eq!(met("none", all(json!([]))).await, 1);
    assert_eq!(met("some", all(json!([]))).await, 1);

    // The other way, from a list of contacts.
    let at_quai = all(json!([related(
        "accounts",
        "some",
        all(json!([is("name", "is", json!("quai"))]))
    )]));
    let input = json!({ "labels": { "fr": "Du quai" }, "object": "contact",
                        "definition": at_quai });
    client.ok("POST", GUARDS, input).await;
    let list = client
        .ok("GET", "/contacts?guard=du_quai&limit=1", Value::Null)
        .await;
    assert_eq!(list["total"], 2);
    // It is not about accounts.
    let wrong = client.get("/accounts?guard=du_quai").await;
    assert_eq!(why(&wrong), (422, "guard", "unknown_guard"));
}

#[sqlx::test(migrations = false)]
async fn nothing_tells_of_records_that_one_may_not_see(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (tenant_id, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let role = json!({ "name": "Comptes", "permissions": ["accounts.read"] });
    let role = ada.ok("POST", "/roles", role).await;
    let profile = json!({ "name": "Comptes", "role_id": role["id"] });
    let profile = ada.ok("POST", "/profiles", profile).await;
    let token = invite(&ada, "bob@example.com", &profile).await;
    let session = accept(&app, &token, "Bob").await.1;
    let bob = member(&app, &session, tenant_id);
    let quai = json!({ "name": "Quai", "status": "customer",
                       "assigned_user_id": session["user"]["id"] });
    let quai = ada.ok("POST", "/accounts", quai).await;
    ada.create("Dunes", None).await;
    let contact = json!({ "contact": { "last_name": "Riou" },
                          "account": { "account_id": quai["id"] } });
    ada.ok("POST", "/contacts", contact).await;

    let some = all(json!([related("contacts", "some", all(json!([])))]));
    let none = all(json!([related("contacts", "none", all(json!([])))]));
    assert_eq!(count(&ada, "account", &some).await["met"], 1);
    assert_eq!(count(&bob, "account", &some).await["met"], 0);
    // As if there were none anywhere.
    assert_eq!(count(&ada, "account", &none).await["met"], 1);
    assert_eq!(count(&bob, "account", &none).await["met"], 2);
    let tried = try_on(&bob, &some, id(&quai)).await;
    assert_eq!(tried["conditions"][0]["found"], 0);
    ada.ok("POST", GUARDS, guard("Avec contact", some)).await;
    let list = "/accounts?guard=avec_contact";
    assert_eq!(ada.ok("GET", list, Value::Null).await["total"], 1);
    assert_eq!(bob.ok("GET", list, Value::Null).await["total"], 0);
    let definition = percent(&all(json!([is("emails", "empty", Value::Null)])).to_string());
    let path = format!("{GUARDS}/count?object=contact&definition={definition}");
    assert_eq!(bob.get(&path).await.0, 403);
    let path = format!("{GUARDS}/records?object=contact");
    assert_eq!(bob.get(&path).await.0, 403);

    // The person who looks.
    let mine = all(json!([is("assigned_user_id", "me", Value::Null)]));
    assert_eq!(count(&bob, "account", &mine).await["met"], 1);
    assert_eq!(count(&ada, "account", &mine).await["met"], 0);

    // Everyone reads the guards. Changing them takes a permission of its own.
    let guards = bob.ok("GET", GUARDS, Value::Null).await;
    assert_eq!(guards[0]["key"], "avec_contact");
    let path = format!("{GUARDS}/{}", id(&guards[0]));
    assert_eq!(bob.status("DELETE", &path, Value::Null).await, 403);
    let update = json!({ "labels": guards[0]["labels"], "definition": mine });
    assert_eq!(bob.status("PUT", &path, update).await, 403);
    let refused = guard("x", mine.clone());
    assert_eq!(bob.status("POST", GUARDS, refused).await, 403);
    let role = json!({ "name": "Guards", "permissions": ["accounts.read", "guards.write"] });
    let role = ada.ok("POST", "/roles", role).await;
    let eve = join_as(&ada, "eve", &role["id"]).await;
    let made = eve
        .ok("POST", GUARDS, guard("Les miens", mine.clone()))
        .await;
    let made_path = format!("{GUARDS}/{}", id(&made));
    let renamed = json!({ "labels": { "fr": "À moi" }, "definition": mine });
    let renamed = eve.ok("PUT", &made_path, renamed).await;
    assert_eq!(renamed["labels"]["fr"], "À moi");
    assert_eq!(eve.status("DELETE", &made_path, Value::Null).await, 204);
    let found = "/guards/records?object=account&search=QU%C3%A0";
    let found = bob.ok("GET", found, Value::Null).await;
    assert_eq!(found, json!([{ "id": quai["id"], "name": "Quai" }]));
}

#[sqlx::test(migrations = false)]
async fn a_role_limits_what_guards_tell(pool: PgPool) {
    let registry = registry();
    let db = db_of(&pool, &registry).await;
    let app = registry.router(db.clone(), Oidc::disabled());
    let (tenant_id, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let role = json!({ "name": "Ventes", "permissions": ["accounts.read", "contacts.read"],
                       "scopes": { "accounts.read": "own", "contacts.read": "own" } });
    let role = ada.ok("POST", "/roles", role).await;
    let profile = json!({ "name": "Ventes", "role_id": role["id"] });
    let profile = ada.ok("POST", "/profiles", profile).await;
    let token = invite(&ada, "bob@example.com", &profile).await;
    let session = accept(&app, &token, "Bob").await.1;
    let bob = member(&app, &session, tenant_id);
    let bobs = &session["user"]["id"];
    let account = async |name: &str, owner: &Value, parent: &Value| {
        let account = json!({ "name": name, "status": "customer", "registration_number": "9",
                              "assigned_user_id": owner, "parent_id": parent });
        ada.ok("POST", "/accounts", account).await
    };
    let hidden = account("Quai caché", &Value::Null, &Value::Null).await;
    let below = account("Quai", bobs, &hidden["id"]).await;
    let other = account("Quai Sud", bobs, &Value::Null).await;
    for (name, owner, account) in [("Riou", &Value::Null, &below), ("Morvan", bobs, &other)] {
        let contact = json!({ "contact": { "last_name": name, "assigned_user_id": owner },
                              "account": { "account_id": account["id"] } });
        ada.ok("POST", "/contacts", contact).await;
    }

    // Totals, and the records to choose from.
    let everything = all(json!([]));
    let told = async |client: &Client, definition: &Value| {
        let told = count(client, "account", definition).await;
        [&told["met"], &told["total"]].map(|n| n.as_i64().unwrap())
    };
    let customers = all(json!([is("status", "is", json!("customer"))]));
    assert_eq!(told(&ada, &customers).await, [3, 3]);
    assert_eq!(told(&bob, &customers).await, [2, 2]);
    let found = async |client: &Client| {
        let path = "/guards/records?object=account&search=quai";
        let found = client.ok("GET", path, Value::Null).await;
        found.as_array().unwrap().len()
    };
    assert_eq!((found(&ada).await, found(&bob).await), (3, 2));

    // Related records: several, or a single one.
    let contacts = all(json!([related("contacts", "some", everything.clone())]));
    assert_eq!(told(&ada, &contacts).await, [2, 3]);
    assert_eq!(told(&bob, &contacts).await, [1, 2]);
    let grouped = all(json!([related("parent", "some", everything)]));
    assert_eq!(told(&ada, &grouped).await, [1, 3]);
    assert_eq!(told(&bob, &grouped).await, [0, 2]);

    // Trying it.
    let tried = async |client: &Client, record: &Value| {
        let tried = try_on(client, &contacts, id(record)).await;
        tried["conditions"][0]["found"].clone()
    };
    assert_eq!(
        (tried(&ada, &below).await, tried(&bob, &below).await),
        (json!(1), json!(0))
    );
    let definition = percent(&contacts.to_string());
    let path = format!(
        "{GUARDS}/try?object=account&definition={definition}&record={}",
        id(&hidden)
    );
    assert_eq!(bob.get(&path).await.0, 404);

    // A list, and what modules ask: saved, typed, and compared with another.
    ada.ok("POST", GUARDS, guard("Avec contact", contacts.clone()))
        .await;
    ada.ok("POST", GUARDS, guard("Avec groupe", grouped)).await;
    for (key, all, his) in [("avec_contact", 2, 1), ("avec_groupe", 1, 0)] {
        let list = format!("/accounts?guard={key}");
        assert_eq!(ada.ok("GET", &list, Value::Null).await["total"], all);
        assert_eq!(bob.ok("GET", &list, Value::Null).await["total"], his);
    }
    let ask = json!({ "guard": "avec_groupe", "object": "account", "draft": below });
    assert_eq!(ada.ok("POST", "/sites/met", ask.clone()).await, true);
    assert_eq!(bob.ok("POST", "/sites/met", ask).await, false);
    for asked in [json!({ "id": hidden["id"] }), json!({ "draft": hidden })] {
        let mut ask = json!({ "guard": "avec_contact", "object": "account" });
        ask.as_object_mut()
            .unwrap()
            .extend(asked.as_object().unwrap().clone());
        assert_eq!(ada.ok("POST", "/sites/met", ask.clone()).await, false);
        assert_eq!(bob.status("POST", "/sites/met", ask).await, 404);
    }
    let field = "registration_number";
    let same = json!({ "type": "field", "field": field, "is": "is", "other": field });
    let mut input = guard("Même", all(json!([same])));
    input["other"] = json!("account");
    ada.ok("POST", GUARDS, input).await;
    let same = async |client: &Client, other: &Value| {
        let ask = json!({ "guard": "meme", "object": "account", "id": below["id"],
                          "other": other["id"] });
        client.ok("POST", "/sites/met", ask).await
    };
    assert_eq!(
        (same(&ada, &hidden).await, same(&bob, &hidden).await),
        (json!(true), json!(false))
    );
    assert_eq!(same(&bob, &other).await, true);
}

#[sqlx::test(migrations = false)]
async fn what_means_nothing_is_refused(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let named = is("name", "filled", Value::Null);
    let group =
        |conditions: Value| json!({ "type": "group", "matching": "all", "conditions": conditions });
    let first = "definition.conditions[0]";
    let nested = format!("{first}.conditions[0]");
    let chained = related("contacts", "some", all(json!([])));
    let mut uncounted = chained.clone();
    uncounted["quantity"] = json!("at_least");
    for (definition, field, reason) in [
        (all(json!([])), "definition".to_owned(), "no_condition"),
        (
            all(json!([is("floors", "filled", Value::Null)])),
            format!("{first}.field"),
            "unknown_information",
        ),
        (
            all(json!([is("extended.gone", "filled", Value::Null)])),
            format!("{first}.field"),
            "unknown_information",
        ),
        (
            all(json!([related("invoices", "some", all(json!([])))])),
            format!("{first}.relation"),
            "unknown_relation",
        ),
        (
            all(json!([is("status", "contains", json!("cust"))])),
            format!("{first}.is"),
            "unsuited_comparison",
        ),
        (
            all(json!([is("name", "is", json!(3))])),
            format!("{first}.value"),
            "unsuited_value",
        ),
        (
            all(json!([is("name", "is", Value::Null)])),
            format!("{first}.value"),
            "value_needed",
        ),
        (
            all(json!([is("name", "filled", json!("x"))])),
            format!("{first}.value"),
            "unsuited_value",
        ),
        (
            all(json!([is("status", "is", json!("gone"))])),
            format!("{first}.value"),
            "unknown_list_value",
        ),
        (
            all(json!([is("industry", "within", json!("gone"))])),
            format!("{first}.value"),
            "unknown_list_value",
        ),
        (
            all(json!([related("contacts", "some", all(json!([chained])))])),
            nested.clone(),
            "chained_relations",
        ),
        (
            all(json!([related(
                "contacts",
                "some",
                all(json!([group(json!([]))]))
            )])),
            nested.clone(),
            "group_in_relation",
        ),
        (
            all(json!([uncounted])),
            format!("{first}.least"),
            "unsuited_value",
        ),
        (
            all(json!([group(json!([group(json!([group(json!([
                named
            ]))]))]))])),
            format!("{nested}.conditions[0]"),
            "too_many_group_levels",
        ),
        (
            all(json!([{ "type": "field", "field": "name", "is": "is", "other": "name" }])),
            format!("{first}.other"),
            "no_other_record",
        ),
    ] {
        let answer = client
            .send("POST", GUARDS, guard("Essai", definition))
            .await;
        assert_eq!(why(&answer), (422, field.as_str(), reason), "{}", answer.1);
    }
    // Three levels are fine.
    let three = all(json!([group(json!([group(json!([named]))]))]));
    client
        .ok("POST", GUARDS, guard("Essai", three.clone()))
        .await;
    for (input, expected) in [
        (
            guard("ESSAI", three.clone()),
            (409, "labels.fr", "guard_exists"),
        ),
        (guard(" ", three.clone()), (422, "labels.fr", "required")),
    ] {
        assert_eq!(why(&client.send("POST", GUARDS, input).await), expected);
    }
    let mut taken = guard("Autre", three.clone());
    taken["key"] = json!("essai");
    let answer = client.send("POST", GUARDS, taken).await;
    assert_eq!(why(&answer), (409, "key", "guard_key_taken"));
    let mut unknown = guard("Autre", three);
    unknown["object"] = json!("invoice");
    let answer = client.send("POST", GUARDS, unknown).await;
    assert_eq!(why(&answer), (422, "object", "unknown_record_type"));
}

#[sqlx::test(migrations = false)]
async fn another_record_gives_the_value(pool: PgPool) {
    let client = with_sites(&pool).await;
    add_multiple(&client, "tags", "text").await;
    let mut ids = Vec::new();
    for (name, number, tags) in [
        ("Quai", json!("552 100"), json!(["Bar", "Mer"])),
        ("Quai Sud", json!("552 100"), json!(["mer"])),
        ("Dunes", json!("9"), json!(["Garage"])),
        ("Sans", Value::Null, json!([])),
    ] {
        let account = json!({ "name": name, "status": "customer", "registration_number": number,
                              "extended": { "tags": tags } });
        ids.push(client.ok("POST", "/accounts", account).await["id"].clone());
    }
    for (field, comparison, met) in [
        // Nothing is the same as nothing.
        ("registration_number", "is", [true, false, false]),
        ("registration_number", "is_not", [false, true, false]),
        ("extended.tags", "is", [true, false, false]),
        ("extended.tags", "is_not", [false, true, false]),
    ] {
        let same = json!({ "type": "field", "field": field, "is": comparison, "other": field });
        let mut input = guard("Même", all(json!([same])));
        input["other"] = json!("account");
        let saved = client.ok("POST", GUARDS, input).await;
        for (i, expected) in met.iter().enumerate() {
            let record = &ids[i + 1];
            let ask = json!({ "guard": "meme", "object": "account", "id": record,
                              "other": ids[0] });
            let answer = client.ok("POST", "/sites/met", ask).await;
            assert_eq!(answer, *expected, "{field} {comparison} {i}");
            let path = format!("/accounts/{}", record.as_str().unwrap());
            let draft = client.ok("GET", &path, Value::Null).await;
            let ask = json!({ "guard": "meme", "object": "account", "draft": draft,
                              "other": ids[0] });
            assert_eq!(client.ok("POST", "/sites/met", ask).await, *expected);
        }
        // It cannot do without the other record.
        let ask = json!({ "guard": "meme", "object": "account", "id": ids[0] });
        let answer = client.send("POST", "/sites/met", ask).await;
        assert_eq!(why(&answer), (422, "-", "other_record_needed"));
        assert_eq!(client.get("/accounts?guard=meme").await.0, 422);
        client
            .ok("DELETE", &format!("{GUARDS}/{}", id(&saved)), Value::Null)
            .await;
    }
}

#[sqlx::test(migrations = false)]
async fn what_a_guard_relies_on_stays(pool: PgPool) {
    let client = with_sites(&pool).await;
    let schema = schema(&client).await;
    let size = add_field(&client, &schema, "size", "Effectif", "number").await;
    let size = format!(
        "/schemas/{}/fields/{}",
        schema.as_str().unwrap(),
        size.as_str().unwrap()
    );
    let trade = json!({ "labels": { "fr": "Commerce" } });
    let trade = client.ok("POST", "/accounts/industries", trade).await;
    let trade = format!("/accounts/industries/{}", id(&trade[0]));
    let of_site = client.ok("PUT", "/schemas/tables/sites", Value::Null).await;
    let area = add_field(&client, &of_site["id"], "area", "Surface", "number").await;
    let area = format!(
        "/schemas/{}/fields/{}",
        id(&of_site),
        area.as_str().unwrap()
    );
    let account = json!({ "name": "Quai", "status": "customer", "extended": { "size": 80 } });
    client.ok("POST", "/accounts", account).await;

    let inside = all(json!([is("extended.area", "above", json!(10))]));
    let definition = all(json!([
        is("extended.size", "above", json!(50)),
        { "type": "group", "matching": "any", "conditions": [
            is("industry", "within", json!("commerce")),
            related("sites", "none", inside),
        ] },
    ]));
    let saved = client
        .ok("POST", GUARDS, guard("Grand compte", definition.clone()))
        .await;
    let used_by = json!([{ "object": "guard", "id": saved["id"],
                           "labels": { "fr": "Grand compte" } }]);
    // A value of a list is never deleted, relied on or not.
    assert_eq!(client.status("DELETE", &trade, Value::Null).await, 405);
    for path in [&size, &area] {
        let answer = client.send("DELETE", path, Value::Null).await;
        assert_eq!(why(&answer), (409, "-", "setting_used"), "{path}");
        assert_eq!(answer.1["error"]["used_by"], used_by);
    }
    // Put away, it still counts.
    for path in [&size, &trade, &area] {
        client
            .ok("POST", &format!("{path}/archive"), Value::Null)
            .await;
    }
    assert_eq!(count(&client, "account", &definition).await["met"], 1);
    let detail = client.ok("GET", GUARDS, Value::Null).await;
    assert_eq!(detail[0]["problem"], Value::Null);
    // The values go to a table, and the guard follows.
    let several = json!({ "labels": { "fr": "Effectif" }, "multiple": true, "required": false,
                          "position": 0 });
    client.ok("PUT", &size, several).await;
    assert_eq!(count(&client, "account", &definition).await["met"], 1);

    // The same twice is the same, and not a change.
    let path = format!("{GUARDS}/{}", id(&saved));
    let same = json!({ "labels": { "fr": "Grand compte" }, "definition": definition });
    let again = client.ok("PUT", &path, same).await;
    assert_eq!(
        again["definition"].to_string(),
        saved["definition"].to_string()
    );
    let changed = json!({ "labels": { "fr": "Actif" },
                          "definition": all(json!([is("status", "is", json!("customer"))])) });
    client.ok("PUT", &path, changed).await;
    let journal = "/events?object=guard";
    let journal = client.ok("GET", journal, Value::Null).await;
    let events = journal.as_array();
    assert_eq!(events.unwrap().len(), 2, "{journal}");
    let last = format!("/events/{}", id(&events.unwrap()[0]));
    let last = client.ok("GET", &last, Value::Null).await.to_string();
    assert!(
        last.contains("Grand compte") && last.contains("Actif"),
        "{last}"
    );

    // Nothing relies on them any more.
    client.ok("DELETE", &area, Value::Null).await;

    // A guard that something uses.
    let mut used = guard("Utilisé", all(json!([is("name", "filled", Value::Null)])));
    used["key"] = json!("used");
    let used = client.ok("POST", GUARDS, used).await;
    assert_eq!(used["used_by"][0]["object"], "site");
    let answer = client
        .send("DELETE", &format!("{GUARDS}/{}", id(&used)), Value::Null)
        .await;
    assert_eq!(why(&answer), (409, "-", "setting_used"));
    client.ok("DELETE", &path, Value::Null).await;
}

#[sqlx::test(migrations = false)]
async fn a_company_only_has_its_own(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let one = client(&db, &app, "One").await;
    let two = client(&db, &app, "Two").await;
    let saved = guard(
        "Client",
        all(json!([is("status", "is", json!("customer"))])),
    );
    let saved = one.ok("POST", GUARDS, saved).await;
    assert_eq!(two.ok("GET", GUARDS, Value::Null).await, json!([]));
    let path = format!("{GUARDS}/{}", id(&saved));
    assert_eq!(two.get(&path).await.0, 404);
    assert_eq!(two.get("/accounts?guard=client").await.0, 422);
}

#[sqlx::test(migrations = false)]
async fn a_long_list_is_read_at_once(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let tenant = inside(&pool, "Tenant").await;
    let mut rows = tenant.begin().await.unwrap();
    sqlx::raw_sql(
        "SELECT set_config('app.operation_id', gen_random_uuid()::text, true),
                set_config('app.actor', 'migration', true);
         INSERT INTO accounts.accounts (id, name, status)
         SELECT gen_random_uuid(), 'Compte ' || i, 'customer' FROM generate_series(1, 10000) i;
         INSERT INTO contacts.contacts (id, last_name)
         SELECT gen_random_uuid(), 'Contact ' || i FROM generate_series(1, 10000) i;
         INSERT INTO contacts.links (id, contact_id, account_id)
         SELECT gen_random_uuid(), c.id, a.id
         FROM contacts.contacts c JOIN accounts.accounts a
             ON a.name = 'Compte ' || (right(c.last_name, -8)::int % 5000 + 1);",
    )
    .execute(&mut *rows)
    .await
    .unwrap();
    rows.commit().await.unwrap();
    let named = is("last_name", "contains", json!("contact"));
    let definition = all(json!([related(
        "contacts",
        "at_least",
        all(json!([named]))
    )]));
    let saved = guard("Suivi", definition);
    client.ok("POST", GUARDS, saved).await;
    let start = Instant::now();
    let list = client.ok("GET", "/accounts?guard=suivi", Value::Null).await;
    assert_eq!(list["total"], 5000);
    assert!(
        start.elapsed() < Duration::from_secs(5),
        "{:?}",
        start.elapsed()
    );
}

#[sqlx::test(migrations = false)]
async fn guards_go_to_production_with_the_settings(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = norelia(&db).await;
    let claire = &norelia.client;
    let account = json!({ "name": "Quai", "status": "customer", "industry": "batiment",
                          "extended": { "headcount": 80 } });
    claire.ok("POST", "/accounts", account).await;
    let copy = norelia.copy(norelia.input("Recette")).await;
    let recette = norelia.within(&copy);
    let definition = all(json!([
        is("extended.headcount", "above", json!(50)),
        is("industry", "within", json!("batiment")),
        related("contacts", "none", all(json!([]))),
    ]));
    let input = guard("Grand compte", definition.clone());
    // Locked, like the other settings.
    let answer = claire.send("POST", GUARDS, input.clone()).await;
    assert_eq!(why(&answer), (409, "-", "settings_locked"));
    open(&recette).await;
    let made = recette.ok("POST", GUARDS, input).await;
    recette
        .ok("POST", CLOSE, json!({ "name": "Avec un guard" }))
        .await;
    let update = update_of(&copy);
    let shown = claire.ok("GET", &update, Value::Null).await;
    assert_eq!(lines(&shown), ["added Guard Grand compte"]);
    let version = json!({ "version": shown["to"]["number"], "choices": {} });
    claire.ok("POST", &update, version).await;
    let shown = ended(claire).await;
    assert_eq!(shown["update"]["failure"], Value::Null, "{shown}");
    let there = claire.ok("GET", GUARDS, Value::Null).await;
    assert_eq!(there, json!([made]));
    let list = claire
        .ok("GET", "/accounts?guard=grand_compte", Value::Null)
        .await;
    assert_eq!(list["total"], 1);
    // A copy made since has it.
    let copy = norelia.copy(norelia.input("Essais")).await;
    let essais = norelia.within(&copy);
    assert_eq!(essais.ok("GET", GUARDS, Value::Null).await, json!([made]));
    let list = essais.ok("GET", "/accounts?guard=grand_compte", Value::Null);
    assert_eq!(list.await["total"], 1);
}
