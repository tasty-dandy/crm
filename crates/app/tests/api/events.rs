//! Events: what they tell, and how modules receive them. A module of the tests
//! listens to those of the others.

use std::sync::{Arc, Mutex};

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{delete, post};
use chrono::{DateTime, Duration, Utc};
use crm_kernel::auth::{self, Oidc};
use crm_kernel::culture::{Culture, Names};
use crm_kernel::events::{
    self, BoxFuture, Dispatcher, Listener, MAX_CHAIN, ObjectType, Occurrence, names,
};
use crm_kernel::http::{Json, Path};
use crm_kernel::structure::{Block, ObjectTable, Structure};
use crm_kernel::{
    Assignment, Context, Db, Error, Migration, Module, Permission, Reason, Registry, RegistryError,
    Result, TenantTx,
};
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool};
use uuid::Uuid;

use crate::common::{Client, as_tenant, client, db_of, fill, inside};
use crate::copies::silent_server;

const NAMES: Names = Names::new("Note", "Note", "Nota", "Notiz", "Nota");

crm_kernel::declare_events! { NOTE_EVENTS:
    NOTE_ADDED = "note.added", names::CREATED;
    NOTE_DUE = "note.due", names::UPDATED;
}

static OBJECTS: [ObjectType; 1] = [ObjectType {
    name: "note",
    names: NAMES,
    table: "probe.notes",
    list: None,
    id: "about",
    title: &["name"],
    links: &[],
    fields: &[],
    archivable: true,
    parts: &[],
    properties: None,
    events: NOTE_EVENTS,
}];

const STRUCTURE: Structure = Structure {
    block: Block {
        key: "probe",
        names: NAMES,
    },
    tables: &[ObjectTable {
        object: "note",
        names: NAMES,
        adds: None,
        read: Permission::Admin,
        fields: &[],
        values: None,
        parts: &[],
    }],
};

/// What a listener does of an event.
#[derive(Clone, Copy, PartialEq)]
enum Act {
    Nothing,
    /// Adds a note about the same object, with its event.
    Note,
    /// The same without the event.
    SilentNote,
    /// Adds a note, then fails.
    Fail,
    Panic,
}

type Decide = Box<dyn Fn(&Occurrence) -> Act + Send + Sync>;

struct Ear {
    name: &'static str,
    events: Vec<&'static str>,
    past: bool,
    decide: Decide,
    seen: Mutex<Vec<Occurrence>>,
}

impl Ear {
    fn new(
        events: &[&'static str],
        decide: impl Fn(&Occurrence) -> Act + Send + Sync + 'static,
    ) -> Arc<Self> {
        Arc::new(Self {
            name: "probe.ear",
            events: events.to_vec(),
            past: false,
            decide: Box::new(decide),
            seen: Mutex::default(),
        })
    }

    fn seen(&self) -> Vec<Occurrence> {
        std::mem::take(&mut self.seen.lock().unwrap())
    }
}

impl Listener for Ear {
    fn name(&self) -> &'static str {
        self.name
    }
    fn names(&self) -> Names {
        NAMES
    }
    fn events(&self) -> Vec<&'static str> {
        self.events.clone()
    }
    fn wants_past(&self) -> bool {
        self.past
    }
    fn handle<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        event: &'a Occurrence,
    ) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            self.seen.lock().unwrap().push(event.clone());
            let act = (self.decide)(event);
            assert!(act != Act::Panic, "asked by the test");
            if act == Act::Nothing {
                return Ok(());
            }
            add_note(tx, event.object_id.unwrap()).await?;
            match act {
                Act::Note => events::record(tx, NOTE_ADDED, event.object_id.unwrap()).await,
                Act::Fail => Err(Error::conflict(Reason::RecordChanged).on("status")),
                _ => Ok(()),
            }
        })
    }
}

async fn add_note(tx: &mut TenantTx, about: Uuid) -> Result<()> {
    sqlx::query("INSERT INTO probe.notes (about) VALUES ($1)")
        .bind(about)
        .execute(tx.conn())
        .await?;
    Ok(())
}

struct Probe(Vec<Arc<Ear>>);

impl Module for Probe {
    fn name(&self) -> &'static str {
        "probe"
    }
    fn migrations(&self) -> &'static [Migration] {
        &[Migration {
            version: 1,
            sql: "CREATE TABLE probe.notes (
                      id    uuid PRIMARY KEY DEFAULT gen_random_uuid(),
                      about uuid NOT NULL,
                      name  text,
                      assigned_user_id uuid REFERENCES kernel.members (user_id),
                      version     int NOT NULL DEFAULT 1,
                      created_at  timestamptz NOT NULL DEFAULT now(),
                      updated_at  timestamptz NOT NULL DEFAULT now(),
                      archived_at timestamptz
                  );
                  SELECT kernel.track_table('probe.notes', 'about');
                  SELECT kernel.guard_records('probe.notes');",
        }]
    }
    fn objects(&self) -> &'static [ObjectType] {
        &OBJECTS
    }
    fn structure(&self) -> Option<Structure> {
        Some(STRUCTURE)
    }
    fn assignments(&self) -> &'static [Assignment] {
        &[Assignment {
            object: "note",
            table: "probe.notes",
            column: "assigned_user_id",
            changed: NOTE_ADDED,
            read: Permission::Admin,
            write: Permission::Admin,
        }]
    }
    fn listeners(&self) -> Vec<Arc<dyn Listener>> {
        let ears = self.0.iter().cloned();
        ears.map(|ear| ear as Arc<dyn Listener>).collect()
    }
    fn routes(&self) -> Router<Db> {
        Router::new()
            .route("/notes", post(add_notes))
            .route("/reminders", post(remind))
            .route("/reminders/{id}", delete(cancel))
    }
}

async fn add_notes(
    State(db): State<Db>,
    ctx: Context,
    Json(input): Json<Value>,
) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let about = input["about"].as_str().map(|id| id.parse().unwrap());
    let about = about.unwrap_or_else(Uuid::now_v7);
    for _ in 0..input["count"].as_i64().unwrap() {
        add_note(&mut tx, about).await?;
    }
    if input["event"] == true {
        events::record(&mut tx, NOTE_ADDED, about).await?;
    }
    if input["more"] == true {
        events::record(&mut tx, NOTE_DUE, about).await?;
        let twice = [about, Uuid::now_v7(), about];
        events::record_all(&mut tx, NOTE_ADDED, &twice).await?;
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn remind(
    State(db): State<Db>,
    ctx: Context,
    Json(input): Json<Value>,
) -> Result<Json<Uuid>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let about = serde_json::from_value(input["about"].clone())?;
    let due_at: DateTime<Utc> = serde_json::from_value(input["due_at"].clone())?;
    let data = json!({ "step": input["step"] });
    let id = events::remind(&mut tx, NOTE_DUE, about, due_at, data).await?;
    if input["fail"] == true {
        return Err(Error::conflict(Reason::RecordChanged));
    }
    tx.commit().await?;
    Ok(Json(id))
}

async fn cancel(State(db): State<Db>, ctx: Context, Path(id): Path<Uuid>) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    events::cancel_reminder(&mut tx, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

fn registry(ears: &[&Arc<Ear>]) -> std::result::Result<Registry, RegistryError> {
    let mut modules = crm_app::modules();
    modules.push(Box::new(Probe(ears.iter().map(|&e| e.clone()).collect())));
    Registry::new(modules)
}

async fn listening(pool: &PgPool, ear: &Arc<Ear>) -> (Client, Dispatcher, Db) {
    let registry = registry(&[ear]).unwrap();
    let db = db_of(pool, &registry).await;
    let app = crm_app::router(&registry, db.clone(), Oidc::disabled());
    let client = client(&db, &app, "Tenant").await;
    (client, registry.dispatcher(db.clone()), db)
}

/// Runs a query in the database of the tenant.
async fn tenant_sql(pool: &PgPool, sql: &str) -> i64 {
    let count = sqlx::query_scalar(AssertSqlSafe(sql.to_owned()))
        .fetch_optional(&inside(pool, "Tenant").await)
        .await
        .unwrap();
    count.unwrap_or(0)
}

const NOTES: &str = "SELECT count(*) FROM probe.notes";
/// Does not wait for the next attempt.
const HURRY: &str = "WITH now AS (UPDATE kernel.deliveries SET next_attempt_at = now() RETURNING 1)
     SELECT count(*) FROM now";

fn names_of(seen: &[Occurrence]) -> Vec<&str> {
    seen.iter().map(|event| event.name.as_str()).collect()
}

async fn rename(client: &Client, id: &str, version: i32, name: &str) {
    let account = json!({ "name": name, "status": "prospect" });
    let body = json!({ "version": version, "account": account });
    client.ok("PUT", &format!("/accounts/{id}"), body).await;
}

#[sqlx::test(migrations = false)]
async fn the_catalogue_tells_what_can_happen(pool: PgPool) {
    let ear = Ear::new(&[], |_| Act::Nothing);
    let (client, _, _) = listening(&pool, &ear).await;
    let catalogue = client.ok("GET", "/events/catalogue", Value::Null).await;
    let objects = catalogue.as_array().unwrap();
    let find = |list: &Value, name: &str| {
        let mut all = list.as_array().unwrap().iter();
        all.find(|item| item["name"] == name).unwrap().clone()
    };
    let contact = find(&catalogue, "contact");
    assert_eq!(contact["names"]["de"], "Kontakt");
    assert_eq!(contact["extended"], "contacts");
    let added = find(&contact["events"], "contact.account_added");
    assert_eq!(added["names"]["fr"], "Ajout d'un compte");
    assert_eq!(added["related"], json!(["account"]));
    for object in objects {
        assert!(!object["events"].as_array().unwrap().is_empty());
        for field in object["fields"].as_array().unwrap() {
            let key = field["key"].as_str().unwrap();
            assert!(!key.contains("hash") && !key.contains("secret"), "{key}");
        }
    }
}

#[test]
fn inconsistent_declarations_are_refused() {
    let unknown = Ear::new(&["account.exploded"], |_| Act::Nothing);
    assert!(matches!(
        registry(&[&unknown]),
        Err(RegistryError::UnknownEvent {
            event: "account.exploded",
            ..
        })
    ));
    let ear = Ear::new(&["account.created"], |_| Act::Nothing);
    assert!(matches!(
        registry(&[&ear, &ear]),
        Err(RegistryError::InvalidListener("probe.ear"))
    ));
}

#[sqlx::test(migrations = false)]
async fn an_event_tells_all_that_is_needed(pool: PgPool) {
    let all = [
        "account.created",
        "account.updated",
        "account.address_added",
        "account.address_removed",
        "contact.created",
        "contact.account_added",
        "list_value.deleted",
    ];
    let ear = Ear::new(&all, |_| Act::Nothing);
    let (client, dispatcher, _) = listening(&pool, &ear).await;
    let schema = client
        .ok("PUT", "/schemas/tables/accounts", Value::Null)
        .await;
    let fields = format!("/schemas/{}/fields", schema["id"].as_str().unwrap());
    let field = json!({ "key": "size", "labels": { "fr": "Effectif" }, "type": "number" });
    client.ok("POST", &fields, field).await;
    let schema = client
        .ok("PUT", "/schemas/tables/accounts.addresses", Value::Null)
        .await;
    let fields = format!("/schemas/{}/fields", schema["id"].as_str().unwrap());
    let field = json!({ "key": "hours", "labels": { "fr": "Horaires" }, "type": "text" });
    client.ok("POST", &fields, field).await;

    let id = client.create("Old", None).await;
    let path = format!("/accounts/{id}");
    rename(&client, &id, 1, "New").await;
    let sized = json!({ "name": "New", "status": "prospect", "extended": { "size": 5 } });
    let body = json!({ "version": 2, "account": sized });
    client.ok("PUT", &path, body).await;
    // Nothing differs: nothing happens.
    let body = json!({ "version": 3, "account": sized });
    client.ok("PUT", &path, body).await;
    let address = json!({ "kind": "billing", "line1": "1 rue X", "city": "Paris",
                          "country": "FR", "extended": { "hours": "8 h" } });
    let addresses = format!("{path}/addresses");
    let address = client.ok("POST", &addresses, address).await;
    // All that follows is after the events: they must not tell it.
    let address = format!("{addresses}/{}", address["id"].as_str().unwrap());
    client.ok("DELETE", &address, Value::Null).await;

    dispatcher.run_pending().await.unwrap();
    let seen = ear.seen();
    assert_eq!(
        names_of(&seen),
        [
            "account.created",
            "account.updated",
            "account.updated",
            "account.address_added",
            "account.address_removed",
        ]
    );
    let [created, renamed, sized, added, removed] = &seen[..] else {
        unreachable!()
    };
    for event in &seen {
        assert_eq!(event.object_type, "account");
        assert_eq!(event.object_id.unwrap().to_string(), id);
        assert_eq!((event.version, event.cause_id), (1, None));
        assert_eq!(event.actor, "token:test");
    }
    assert_eq!(created.state["name"], "Old");
    assert_eq!(created.state["extended"], json!({}));
    assert_eq!(created.changed, ["name", "status"]);
    assert_eq!(renamed.changed, ["name"]);
    assert_eq!(renamed.state["name"], "New");
    assert_eq!(sized.changed, ["extended.size"]);
    assert_eq!(sized.state["extended"], json!({ "size": 5 }));
    assert_eq!(added.changed, ["addresses"]);
    assert_eq!(added.state["addresses"][0]["city"], "Paris");
    let hours = &added.state["addresses"][0]["extended"];
    assert_eq!(hours, &json!({ "hours": "8 h" }));
    assert_eq!(removed.changed, ["addresses"]);
    assert_eq!(removed.state["addresses"], json!([]));

    // The other object concerned.
    let link = json!({ "account_id": id, "job_title": "PDG" });
    let new = json!({ "contact": { "last_name": "Morvan" }, "account": link });
    client.ok("POST", "/contacts", new).await;
    let new = json!({ "contact": { "last_name": "Seul" } });
    let alone = client.ok("POST", "/contacts", new).await;
    let accounts = format!("/contacts/{}/accounts", alone["id"].as_str().unwrap());
    client.ok("POST", &accounts, link).await;
    // A whole list goes with its values.
    let schema = client
        .ok("PUT", "/schemas/tables/accounts", Value::Null)
        .await;
    let fields = format!("/schemas/{}/fields", schema["id"].as_str().unwrap());
    let field = json!({ "key": "wood", "labels": { "fr": "Bois" }, "type": "list",
                        "new_list": { "labels": { "fr": "Essences" } } });
    let wood = client.ok("POST", &fields, field).await;
    fill(&client, "essences", &["Chêne"]).await;
    let wood = format!("{fields}/{}", wood["id"].as_str().unwrap());
    client.ok("DELETE", &wood, Value::Null).await;
    client
        .ok("DELETE", "/schemas/lists/essences", Value::Null)
        .await;
    dispatcher.run_pending().await.unwrap();
    let seen = ear.seen();
    let related = |event: &Occurrence| {
        let ids = event.related.iter();
        ids.map(|r| (r.object_type.clone(), r.id.to_string()))
            .collect::<Vec<_>>()
    };
    let account = [("account".to_owned(), id)];
    assert_eq!(related(&seen[0]), account);
    assert_eq!(seen[0].state["accounts"][0]["job_title"], "PDG");
    assert_eq!(related(&seen[1]), []);
    assert_eq!(related(&seen[2]), account);
    // What no longer exists is told as it was.
    assert_eq!(seen[3].state["labels"], json!({ "fr": "Chêne" }));
}

#[sqlx::test(migrations = false)]
async fn no_event_holds_a_secret(pool: PgPool) {
    let all = crm_app::registry().unwrap().catalogue().event_names();
    let ear = Ear::new(&all, |_| Act::Nothing);
    let (client, dispatcher, _) = listening(&pool, &ear).await;
    let profiles = client.ok("GET", "/profiles", Value::Null).await;
    let new = json!({ "email": "a@b.test", "profile_id": profiles[0]["id"] });
    let invitation = client.ok("POST", "/users/invitations", new).await;
    let password = "a long enough password";
    let accept = json!({ "token": invitation["token"], "name": "Ada", "password": password });
    let session = client.ok("POST", "/auth/invitation", accept).await;
    dispatcher.run_pending().await.unwrap();
    let seen = ear.seen();
    let told = format!("{seen:?}");
    assert_eq!(
        names_of(&seen),
        ["settings.created", "user.joined"],
        "{told}"
    );
    for secret in [
        &client.token,
        invitation["token"].as_str().unwrap(),
        session["token"].as_str().unwrap(),
        password,
    ] {
        use sha2::Digest;
        let hash = hex::encode(sha2::Sha256::digest(secret));
        assert!(!told.contains(secret) && !told.contains(&hash));
    }
}

#[sqlx::test(migrations = false)]
async fn a_change_needs_an_event(pool: PgPool) {
    let ear = Ear::new(&["note.added"], |_| Act::Nothing);
    let (client, dispatcher, _) = listening(&pool, &ear).await;
    let add = async |count: i32, event: bool| {
        let body = json!({ "count": count, "event": event });
        client.status("POST", "/probe/notes", body).await
    };
    assert_eq!(add(1, false).await, 500);
    assert_eq!(tenant_sql(&pool, NOTES).await, 0);
    // One is enough for several rows, and nothing needs none.
    assert_eq!(add(3, true).await, 204);
    assert_eq!(add(0, false).await, 204);
    assert_eq!(add(0, true).await, 204);
    assert_eq!(tenant_sql(&pool, NOTES).await, 3);
    dispatcher.run_pending().await.unwrap();
    assert_eq!(ear.seen().len(), 1);
}

#[sqlx::test(migrations = false)]
async fn a_failure_only_holds_its_object_back(pool: PgPool) {
    let broken = Arc::new(Mutex::new(true));
    let is_broken = broken.clone();
    let ear = Ear::new(&["account.created", "account.updated"], move |event| {
        let bad = event.name == "account.created" && event.state["name"] == "Bad";
        match bad && *is_broken.lock().unwrap() {
            true => Act::Fail,
            false => Act::Note,
        }
    });
    let (client, dispatcher, _) = listening(&pool, &ear).await;
    let bad = client.create("Bad", None).await;
    rename(&client, &bad, 1, "Better").await;
    client.create("Good", None).await;

    // What the listener did before failing is undone.
    for attempt in 1..=6 {
        assert_eq!(client.ok("GET", FAILURES, Value::Null).await, json!([]));
        dispatcher.run_pending().await.unwrap();
        let expected = if attempt == 1 { 2 } else { 1 };
        assert_eq!(ear.seen().len(), expected);
        // Not before its time.
        dispatcher.run_pending().await.unwrap();
        assert_eq!(ear.seen().len(), 0);
        assert_eq!(tenant_sql(&pool, NOTES).await, 1);
        tenant_sql(&pool, HURRY).await;
    }

    const FAILURES: &str = "/events/failures";
    let failures = client.ok("GET", FAILURES, Value::Null).await;
    let failure = &failures[0];
    assert_eq!(failures.as_array().unwrap().len(), 1);
    assert_eq!(failure["event"], "account.created");
    assert_eq!(failure["object_id"], bad);
    assert_eq!(failure["waiting"], 1);
    assert_eq!(failure["error"]["reason"], "record_changed");
    assert_eq!(failure["error"]["field"], "status");
    dispatcher.run_pending().await.unwrap();
    assert_eq!(ear.seen().len(), 0);

    // The journal tells it too.
    let journal = client
        .ok("GET", "/events?object=account", Value::Null)
        .await;
    let handling: Vec<_> = (0..3).map(|i| &journal[i]["handling"]).collect();
    assert_eq!(
        handling,
        [&Value::Null, &json!("waiting"), &json!("failed")]
    );
    let path = format!("/events/{}", journal[2]["id"].as_str().unwrap());
    let detail = client.ok("GET", &path, Value::Null).await;
    assert_eq!(detail["reactions"][0]["handling"], "failed");

    // Repaired and tried again: then come those that waited.
    *broken.lock().unwrap() = false;
    let retry = format!("{FAILURES}/{}/retry", failure["id"].as_str().unwrap());
    client.ok("POST", &retry, Value::Null).await;
    assert_eq!(client.status("POST", &retry, Value::Null).await, 404);
    dispatcher.run_pending().await.unwrap();
    assert_eq!(
        names_of(&ear.seen()),
        ["account.created", "account.updated"]
    );
    assert_eq!(tenant_sql(&pool, NOTES).await, 3);
    assert_eq!(client.ok("GET", FAILURES, Value::Null).await, json!([]));
}

/// Neither stops the others, nor is tried again at once.
#[sqlx::test(migrations = false)]
async fn a_listener_that_panics_or_forgets_its_event_fails(pool: PgPool) {
    let ear = Ear::new(&["account.created"], |event| {
        match event.state["name"].as_str() {
            Some("Panic") => Act::Panic,
            Some("Silent") => Act::SilentNote,
            _ => Act::Note,
        }
    });
    let (client, dispatcher, _) = listening(&pool, &ear).await;
    for name in ["Panic", "Silent", "Good"] {
        client.create(name, None).await;
    }
    dispatcher.run_pending().await.unwrap();
    assert_eq!(ear.seen().len(), 3);
    assert_eq!(tenant_sql(&pool, NOTES).await, 1);
    let left = "SELECT count(*) FROM kernel.deliveries WHERE attempts = 1";
    assert_eq!(tenant_sql(&pool, left).await, 2);
}

#[sqlx::test(migrations = false)]
async fn two_programs_have_one_effect(pool: PgPool) {
    let ear = Ear::new(&["account.created", "account.updated"], |_| Act::Note);
    let (client, one, _) = listening(&pool, &ear).await;
    for i in 0..10 {
        let id = client.create("A", None).await;
        rename(&client, &id, 1, &format!("B{i}")).await;
    }
    let registry = registry(&[&ear]).unwrap();
    let two = registry.dispatcher(db_of(&pool, &registry).await);
    let (first, second) = tokio::join!(one.run_pending(), two.run_pending());
    first.unwrap();
    second.unwrap();
    // One may have left the last ones to the other.
    one.run_pending().await.unwrap();
    assert_eq!(tenant_sql(&pool, NOTES).await, 20);
    assert_eq!(ear.seen().len(), 20);
    let left = "SELECT count(*) FROM kernel.deliveries";
    assert_eq!(tenant_sql(&pool, left).await, 0);
}

#[sqlx::test(migrations = false)]
async fn a_late_transaction_is_not_skipped(pool: PgPool) {
    let ear = Ear::new(&["account.created", "note.added"], |_| Act::Nothing);
    let (client, dispatcher, _) = listening(&pool, &ear).await;
    // Its event takes its number now.
    let mut late = inside(&pool, "Tenant").await.begin().await.unwrap();
    sqlx::query(
        "INSERT INTO kernel.events (operation_id, actor, kind, entity_id, version, tracking_id)
         VALUES (gen_random_uuid(), 'test', 'note.added', gen_random_uuid(), 1, 0)",
    )
    .execute(&mut *late)
    .await
    .unwrap();
    client.create("A", None).await;
    dispatcher.run_pending().await.unwrap();
    assert_eq!(names_of(&ear.seen()), ["account.created"]);
    late.commit().await.unwrap();
    dispatcher.run_pending().await.unwrap();
    assert_eq!(names_of(&ear.seen()), ["note.added"]);
}

/// The program works by itself, and stops when asked.
#[sqlx::test(migrations = false)]
async fn what_happened_while_stopped_is_handled(pool: PgPool) {
    let ear = Ear::new(&["account.created"], |_| Act::Nothing);
    let (client, dispatcher, _) = listening(&pool, &ear).await;
    client.create("A", None).await;
    let running = dispatcher.clone().start();
    let patience = tokio::time::Instant::now() + std::time::Duration::from_secs(10);
    while ear.seen.lock().unwrap().is_empty() {
        assert!(tokio::time::Instant::now() < patience);
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    running.stop().await;
    ear.seen();
    client.create("B", None).await;
    assert_eq!(ear.seen().len(), 0);
    dispatcher.run_pending().await.unwrap();
    assert_eq!(ear.seen().len(), 1);
}

/// Looking everywhere all the time would keep connections to each database.
#[sqlx::test(migrations = false)]
async fn quiet_tenants_keep_no_connection(pool: PgPool) {
    let ear = Ear::new(&["account.created"], |_| Act::Nothing);
    let (client, dispatcher, db) = listening(&pool, &ear).await;
    for name in ["B", "C", "D"] {
        auth::create_tenant(&db, name, None, Culture::DEFAULT)
            .await
            .unwrap();
    }
    let running = dispatcher.start();
    let connections = async || -> i64 {
        sqlx::query_scalar(
            "SELECT count(*) FROM pg_stat_activity a
             JOIN system.tenants t ON t.database_name = a.datname",
        )
        .fetch_one(&pool)
        .await
        .unwrap()
    };
    let within = async |seconds, done: &dyn Fn(i64) -> bool| {
        let patience = tokio::time::Instant::now() + std::time::Duration::from_secs(seconds);
        while !done(connections().await) {
            assert!(tokio::time::Instant::now() < patience);
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
    };
    within(25, &|open| open == 0).await;
    client.create("A", None).await;
    within(2, &|_| !ear.seen.lock().unwrap().is_empty()).await;
    running.stop().await;
}

/// Connecting to their server takes for ever: more of them than what is handled
/// at the same time.
#[sqlx::test(migrations = false)]
async fn silent_tenants_do_not_slow_the_others(pool: PgPool) {
    let ear = Ear::new(&["account.created"], |_| Act::Nothing);
    let (client, dispatcher, db) = listening(&pool, &ear).await;
    let silent = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = i32::from(silent.local_addr().unwrap().port());
    let server = silent_server(&pool).await;
    sqlx::query("UPDATE system.servers SET port = $1 WHERE id = $2")
        .bind(port)
        .bind(server)
        .execute(&pool)
        .await
        .unwrap();
    for i in 0..12 {
        let name = format!("Silent {i}");
        let tenant = auth::create_tenant(&db, &name, None, Culture::DEFAULT);
        let id = tenant.await.unwrap().id;
        let mut tx = as_tenant(&pool, id).await;
        for sql in [
            "INSERT INTO system.events (kind, version, entity_id) VALUES ('tenant.moved', 1, $1)",
            "UPDATE system.tenants SET server_id = (SELECT id FROM system.servers
                                                    WHERE name = 'Lyon') WHERE id = $1",
        ] {
            sqlx::query(sql).bind(id).execute(&mut *tx).await.unwrap();
        }
        tx.commit().await.unwrap();
    }
    let running = dispatcher.start();
    for _ in 0..3 {
        client.create("A", None).await;
        let start = tokio::time::Instant::now();
        while ear.seen().is_empty() {
            assert!(start.elapsed() < std::time::Duration::from_secs(2));
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    }
    // Nor do they delay the end.
    let start = tokio::time::Instant::now();
    running.stop().await;
    assert!(start.elapsed() < std::time::Duration::from_secs(1));
}

#[sqlx::test(migrations = false)]
async fn the_past_is_only_given_on_request(pool: PgPool) {
    let before = Ear::new(&[], |_| Act::Nothing);
    let (mut client, _, _) = listening(&pool, &before).await;
    client.create("A", None).await;

    let late = Ear::new(&["account.created"], |_| Act::Nothing);
    let curious = Arc::new(Ear {
        name: "probe.curious",
        events: vec!["account.created"],
        past: true,
        decide: Box::new(|_| Act::Nothing),
        seen: Mutex::default(),
    });
    // Starting again changes nothing.
    let registry = registry(&[&late, &curious]).unwrap();
    for _ in 0..2 {
        client.app = crm_app::router(&registry, db_of(&pool, &registry).await, Oidc::disabled());
        client.ok("GET", "/accounts", Value::Null).await;
    }
    client.create("B", None).await;
    let dispatcher = registry.dispatcher(db_of(&pool, &registry).await);
    dispatcher.run_pending().await.unwrap();
    assert_eq!(late.seen().len(), 1);
    assert_eq!(curious.seen().len(), 2);
}

#[sqlx::test(migrations = false)]
async fn each_tenant_has_its_own_events(pool: PgPool) {
    let ear = Ear::new(&["account.created"], |event| {
        match event.state["name"].as_str() {
            Some("Bad") => Act::Panic,
            _ => Act::Nothing,
        }
    });
    let (one, dispatcher, db) = listening(&pool, &ear).await;
    let two = client(&db, &one.app, "Other").await;
    let bad = one.create("Bad", None).await;
    two.create("Good", None).await;
    for _ in 0..6 {
        dispatcher.run_pending().await.unwrap();
        tenant_sql(&pool, HURRY).await;
    }
    assert_eq!(ear.seen().len(), 7);
    let failures = one.ok("GET", "/events/failures", Value::Null).await;
    assert_eq!(failures[0]["object_id"], bad);
    // What broke stays in the logs of the server.
    assert_eq!(failures[0]["error"], json!({ "code": "internal" }));
    let retry = format!(
        "/events/failures/{}/retry",
        failures[0]["id"].as_str().unwrap()
    );
    let none = two.ok("GET", "/events/failures", Value::Null).await;
    assert_eq!(none, json!([]));
    assert_eq!(two.status("POST", &retry, Value::Null).await, 404);
}

#[sqlx::test(migrations = false)]
async fn a_change_by_the_system_tells_its_cause(pool: PgPool) {
    let ear = Ear::new(&["account.created", "note.added"], |event| {
        match event.object_type.as_str() {
            "account" => Act::Note,
            _ => Act::Nothing,
        }
    });
    let (client, dispatcher, _) = listening(&pool, &ear).await;
    let id = client.create("A", None).await;
    dispatcher.run_pending().await.unwrap();
    let seen = ear.seen();
    let [created, added] = &seen[..] else {
        panic!("{seen:?}")
    };
    assert_eq!(added.cause_id, Some(created.id));
    assert_eq!(added.root_id, Some(created.id));
    assert_eq!(added.actor, "system:probe.ear");
    assert_eq!(added.root_actor.as_deref(), Some("token:test"));

    let history = format!("/accounts/{id}/history");
    let history = client.ok("GET", &history, Value::Null).await;
    assert_eq!(history[0]["actor"], "system:probe.ear");
    assert_eq!(history[0]["origin"], "token:test");
    assert_eq!(history[1]["origin"], Value::Null);
}

#[sqlx::test(migrations = false)]
async fn an_endless_chain_is_stopped(pool: PgPool) {
    let ear = Ear::new(&["account.created", "note.added"], |_| Act::Note);
    let (client, dispatcher, _) = listening(&pool, &ear).await;
    client.create("A", None).await;
    dispatcher.run_pending().await.unwrap();
    let seen = ear.seen();
    let max = usize::try_from(MAX_CHAIN).unwrap();
    assert_eq!(seen.len(), max + 1);
    assert!(
        seen[1..]
            .iter()
            .all(|event| event.root_id == Some(seen[0].id))
    );
    let failures = client.ok("GET", "/events/failures", Value::Null).await;
    let error = json!({ "code": "conflict", "reason": "chain_too_long", "max": MAX_CHAIN });
    assert_eq!(failures[0]["error"], error);

    // An administrator lets it take one more step.
    let id = failures[0]["id"].as_str().unwrap();
    let retry = format!("/events/failures/{id}/retry");
    client.ok("POST", &retry, Value::Null).await;
    dispatcher.run_pending().await.unwrap();
    assert_eq!(ear.seen().len(), 1);
    let failures = client.ok("GET", "/events/failures", Value::Null).await;
    assert_eq!(failures.as_array().unwrap().len(), 1);
}

#[sqlx::test(migrations = false)]
async fn a_reminder_becomes_an_event_at_its_date(pool: PgPool) {
    let ear = Ear::new(&["note.due"], |_| Act::Nothing);
    let (client, dispatcher, _) = listening(&pool, &ear).await;
    let about = Uuid::now_v7();
    let ask = async |step: &str, minutes: i64, fail: bool| {
        let due_at = Utc::now() + Duration::minutes(minutes);
        let body = json!({ "about": about, "due_at": due_at, "step": step, "fail": fail });
        client.send("POST", "/probe/reminders", body).await
    };
    // Late ones, as after a stop of the program.
    let (_, recent) = ask("recent", -1, false).await;
    ask("old", -60, false).await;
    assert_eq!(ask("failed", -30, true).await.0, StatusCode::CONFLICT);
    let (_, cancelled) = ask("cancelled", -30, false).await;
    ask("later", 60, false).await;
    let cancel = format!("/probe/reminders/{}", cancelled.as_str().unwrap());
    client.ok("DELETE", &cancel, Value::Null).await;
    client.ok("DELETE", &cancel, Value::Null).await;

    dispatcher.run_pending().await.unwrap();
    dispatcher.run_pending().await.unwrap();
    let seen = ear.seen();
    let steps: Vec<_> = seen.iter().map(|e| e.data.clone().unwrap()).collect();
    assert_eq!(
        steps,
        [json!({ "step": "old" }), json!({ "step": "recent" })]
    );
    assert_eq!(json!(seen[1].id), recent);
    assert_eq!(seen[1].actor, "system");
    assert_eq!(seen[1].root_actor.as_deref(), Some("token:test"));
    assert_eq!(seen[1].cause_id, None);

    let later = "WITH now AS (UPDATE kernel.reminders SET due_at = now() RETURNING 1)
         SELECT count(*) FROM now";
    assert_eq!(tenant_sql(&pool, later).await, 1);
    dispatcher.run_pending().await.unwrap();
    assert_eq!(ear.seen()[0].data, Some(json!({ "step": "later" })));
}

/// The events about an object, from the last to the first: each one is the one that the
/// journal gives as the previous one, and that listeners are told.
async fn chain(client: &Client, object: &str) -> Vec<(String, Value)> {
    let all = client.ok("GET", "/events?limit=100", Value::Null).await;
    let mut all = all.as_array().unwrap().iter();
    let mut next = all.find(|one| one["object_id"] == object).unwrap().clone();
    let mut chain = Vec::new();
    while !next.is_null() {
        assert_eq!(next["object_id"], object);
        let id = next["id"].as_str().unwrap().to_owned();
        let detail = client
            .ok("GET", &format!("/events/{id}"), Value::Null)
            .await;
        chain.push((id, next["event"].clone()));
        next = detail["previous"].clone();
    }
    chain
}

/// What the database keeps for an object: each event, with the previous one.
async fn kept(pool: &PgPool, object: &str) -> Vec<(Uuid, Option<Uuid>)> {
    sqlx::query_as(
        "SELECT uid, previous_id FROM kernel.events WHERE entity_id = $1::uuid ORDER BY id",
    )
    .bind(object)
    .fetch_all(&inside(pool, "Tenant").await)
    .await
    .unwrap()
}

/// One after the other, from a first one without any: no fork, no hole.
fn assert_single(kept: &[(Uuid, Option<Uuid>)]) {
    let mut last = None;
    for (id, previous) in kept {
        assert_eq!(*previous, last);
        last = Some(*id);
    }
}

#[sqlx::test(migrations = false)]
async fn an_event_leads_to_the_previous_one(pool: PgPool) {
    let ear = Ear::new(&["account.created", "account.updated"], |_| Act::Nothing);
    let (client, dispatcher, _) = listening(&pool, &ear).await;
    let account = client.create("Kerven", None).await;
    client.create("Autre", None).await;
    rename(&client, &account, 1, "Kerven SA").await;
    rename(&client, &account, 2, "Kerven SAS").await;
    let found = chain(&client, &account).await;
    let names: Vec<_> = found.iter().map(|(_, name)| name.clone()).collect();
    assert_eq!(
        names,
        ["account.updated", "account.updated", "account.created"]
    );
    let all = kept(&pool, &account).await;
    assert_single(&all);
    assert_eq!(all.len(), 3);

    // Whoever reacts is told too.
    dispatcher.run_pending().await.unwrap();
    let seen = ear.seen().into_iter();
    let ours: Vec<_> = seen
        .filter(|one| one.object_id.unwrap().to_string() == account)
        .map(|one| (one.id, one.previous_id))
        .collect();
    assert_eq!(ours, all);

    // Those of an older program do not tell it: it is found again.
    sqlx::raw_sql(
        "ALTER TABLE kernel.events DISABLE TRIGGER USER;
         UPDATE kernel.events SET previous_id = NULL;
         ALTER TABLE kernel.events ENABLE TRIGGER USER;",
    )
    .execute(&inside(&pool, "Tenant").await)
    .await
    .unwrap();
    assert_eq!(chain(&client, &account).await, found);
    rename(&client, &account, 3, "Kerven").await;
    assert_eq!(chain(&client, &account).await[1..], found);
    dispatcher.run_pending().await.unwrap();
    let last = ear.seen().pop().unwrap();
    assert_eq!(last.previous_id.unwrap().to_string(), found[0].0);

    // Only for whoever reads the journal.
    let path = format!("/events/{}", found[0].0);
    let role = json!({ "name": "Lecture", "permissions": ["accounts.read"] });
    let role = client.ok("POST", "/roles", role).await;
    let mut ines = crate::backups::join_as(&client, "ines", &role["id"]).await;
    let tenant: Uuid = sqlx::query_scalar("SELECT id FROM system.tenants WHERE name = 'Tenant'")
        .fetch_one(&pool)
        .await
        .unwrap();
    ines.tenant = Some(tenant.to_string());
    assert_eq!(ines.status("GET", &path, Value::Null).await, 403);
}

#[sqlx::test(migrations = false)]
async fn the_events_of_an_object_are_one_chain(pool: PgPool) {
    let ear = Ear::new(&["note.added"], |_| Act::Nothing);
    let (client, dispatcher, _) = listening(&pool, &ear).await;
    let about = Uuid::now_v7().to_string();

    // Several of the same operation follow one another, even written at once.
    let body = json!({ "count": 1, "event": true, "more": true, "about": about });
    client.ok("POST", "/probe/notes", body).await;
    let names: Vec<_> = chain(&client, &about).await.into_iter().collect();
    let names: Vec<_> = names.iter().map(|(_, name)| name.clone()).collect();
    assert_eq!(
        names,
        ["note.added", "note.added", "note.due", "note.added"]
    );

    // Many people at the same time, some with several events.
    let mut all = tokio::task::JoinSet::new();
    for turn in 0..24 {
        let client = Client {
            app: client.app.clone(),
            token: client.token.clone(),
            tenant: client.tenant.clone(),
        };
        let more = turn % 3 == 0;
        let body = json!({ "count": 1, "event": true, "more": more, "about": about });
        all.spawn(async move { client.status("POST", "/probe/notes", body).await });
    }
    while let Some(status) = all.join_next().await {
        assert_eq!(status.unwrap(), 204);
    }
    let known = kept(&pool, &about).await;
    assert_eq!(known.len(), 4 + 8 * 4 + 16);
    assert_single(&known);

    // One of the diary takes its place when it goes off, not when it was asked for.
    let due_at = Utc::now() + Duration::minutes(60);
    let body = json!({ "about": about, "due_at": due_at, "step": "call" });
    client.ok("POST", "/probe/reminders", body).await;
    let body = json!({ "count": 1, "event": true, "about": about });
    client.ok("POST", "/probe/notes", body).await;
    let before = kept(&pool, &about).await;
    assert_eq!(before.len(), known.len() + 1);
    let now = "WITH now AS (UPDATE kernel.reminders SET due_at = now() RETURNING 1)
         SELECT count(*) FROM now";
    assert_eq!(tenant_sql(&pool, now).await, 1);
    dispatcher.run_pending().await.unwrap();
    let after = kept(&pool, &about).await;
    assert_eq!(after.len(), before.len() + 1);
    assert_eq!(after.last().unwrap().1, Some(before.last().unwrap().0));
    assert_single(&after);
}
