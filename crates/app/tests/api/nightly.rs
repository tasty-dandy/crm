//! The backups of the night, the second place where they go, and a CRM made again from there,
//! with the real Greenmask.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::to_bytes;
use axum::extract::{Request, State};
use axum::http::{Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use crm_kernel::Db;
use crm_kernel::auth::{Oidc, OidcConfig};
use crm_kernel::backups::{self, Outcome, StorageLogin, back_up_all};
use crm_kernel::services::{Secret, Url};
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, Connection, PgPool};
use uuid::Uuid;

use crate::backups::{BACKUPS, go_back};
use crate::common::{Client, app_with, as_tenant, db, db_of, inside, registry, secret_key};
use crate::copies::{company as norelia, reason};
use crate::files::{PDF, content, details, sent, state};
use crate::objects::{field, id, schema_of};
use crate::report_tool::{enter as enter_tool, tool};

const SETTINGS: &str = "/auth/backups";
const STORAGE: &str = "/auth/backups/storage";
const KEY_ID: &str = "crm-key";

/// Stands in for an online storage, on this machine. It only looks at the name of the key:
/// signatures are the business of a library.
#[derive(Clone, Default)]
struct S3 {
    files: Arc<Mutex<BTreeMap<String, Vec<u8>>>>,
    parts: Arc<Mutex<BTreeMap<u16, Vec<u8>>>>,
    fails: Arc<Mutex<bool>>,
}

async fn answer(State(s3): State<S3>, request: Request) -> Response {
    let (parts, body) = request.into_parts();
    let address = Url::parse(&format!("http://s3{}", parts.uri)).unwrap();
    let asked: BTreeMap<String, String> = address.query_pairs().into_owned().collect();
    if !asked["X-Amz-Credential"].starts_with(&format!("{KEY_ID}/")) {
        return StatusCode::FORBIDDEN.into_response();
    }
    if *s3.fails.lock().unwrap() {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    }
    let Some(name) = address.path().strip_prefix("/backups/") else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let body = to_bytes(body, usize::MAX).await.unwrap().to_vec();
    let mut files = s3.files.lock().unwrap();
    let space = "xmlns=\"http://s3.amazonaws.com/doc/2006-03-01/\"";
    match parts.method {
        Method::GET if name.is_empty() => {
            // One at a time, to see that the next ones are asked for.
            let after = asked.get("continuation-token").cloned().unwrap_or_default();
            let start = &asked["prefix"];
            let mut found = files.keys().filter(|key| {
                let rest = key.strip_prefix(start.as_str());
                **key > after && rest.is_some_and(|rest| !rest.contains('/'))
            });
            let first = found.next().unwrap();
            let next = found.next().map(|_| {
                format!("<NextContinuationToken>{first}</NextContinuationToken>")
            });
            format!(
                "<ListBucketResult {space}><Contents><Key>{first}</Key></Contents>{}</ListBucketResult>",
                next.unwrap_or_default()
            )
            .into_response()
        }
        Method::GET => {
            let Some(content) = files.get(name) else {
                return StatusCode::NOT_FOUND.into_response();
            };
            let Some(range) = parts.headers.get(header::RANGE) else {
                return content.clone().into_response();
            };
            let range = range.to_str().unwrap().strip_prefix("bytes=").unwrap();
            let (first, last) = range.split_once('-').unwrap();
            let (first, last): (usize, usize) = (first.parse().unwrap(), last.parse().unwrap());
            (StatusCode::PARTIAL_CONTENT, content[first..=last.min(content.len() - 1)].to_vec()).into_response()
        }
        Method::POST if asked.contains_key("uploads") => format!(
            "<InitiateMultipartUploadResult {space}><UploadId>one</UploadId></InitiateMultipartUploadResult>"
        )
        .into_response(),
        Method::POST => {
            let whole = std::mem::take(&mut *s3.parts.lock().unwrap());
            files.insert(name.to_owned(), whole.into_values().flatten().collect());
            format!(
                "<CompleteMultipartUploadResult {space}><ETag>\"all\"</ETag></CompleteMultipartUploadResult>"
            )
            .into_response()
        }
        Method::PUT => {
            if let Some(number) = asked.get("partNumber") {
                let number = number.parse().unwrap();
                s3.parts.lock().unwrap().insert(number, body);
            } else {
                files.insert(name.to_owned(), body);
            }
            ([(header::ETAG, "\"part\"")], ()).into_response()
        }
        Method::DELETE => {
            files.remove(name);
            StatusCode::NO_CONTENT.into_response()
        }
        _ => StatusCode::METHOD_NOT_ALLOWED.into_response(),
    }
}

struct Site {
    pool: PgPool,
    db: Db,
    oidc: Oidc,
    s3: S3,
    address: String,
    /// Administers the CRM, and Norélia.
    ada: Client,
    norelia: Uuid,
}

fn oidc() -> Oidc {
    Oidc::new(OidcConfig {
        public_url: "https://crm.example.com".to_owned(),
        secret_key: secret_key(),
        allow_private_network: true,
    })
    .unwrap()
}

impl Site {
    async fn start(pool: &PgPool) -> Self {
        Self::of(pool, "Norélia").await
    }

    /// For a company of this name, which its database has too.
    async fn of(pool: &PgPool, company: &str) -> Self {
        let db = db(pool).await;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let s3 = S3::default();
        let site = Router::new().fallback(answer).with_state(s3.clone());
        tokio::spawn(async move { axum::serve(listener, site).await });
        let mut ada = Client {
            app: app_with(&db, oidc()),
            token: String::new(),
            tenant: None,
        };
        let account = json!({ "name": "Ada", "email": "ada@example.com",
                              "password": "a long enough password" });
        let session = ada.ok("POST", "/auth/setup", account).await;
        ada.token = session["token"].as_str().unwrap().to_owned();
        let profile = ada.create_tenant(json!({ "name": company })).await;
        let id = profile["tenants"][0]["id"].as_str().unwrap();
        ada.tenant = Some(id.to_owned());
        let site = Self {
            pool: pool.clone(),
            db,
            oidc: oidc(),
            s3,
            address,
            norelia: id.parse().unwrap(),
            ada,
        };
        site.older("created_at = now() - interval '2 days'", site.norelia)
            .await;
        site
    }

    /// Changes the row of a tenant.
    async fn older(&self, change: &str, tenant: Uuid) {
        let mut tx = as_tenant(&self.pool, tenant).await;
        let event = "INSERT INTO system.events (kind, version, entity_id)
                     VALUES ('tenant.moved', 1, $1)";
        let change = format!("UPDATE system.tenants SET {change} WHERE id = $1");
        for query in [event.to_owned(), change] {
            let query = sqlx::query(AssertSqlSafe(query)).bind(tenant);
            query.execute(&mut *tx).await.unwrap();
        }
        tx.commit().await.unwrap();
    }

    fn storage(&self) -> Value {
        json!({ "address": self.address, "bucket": "backups", "region": "eu-west",
                "key_id": KEY_ID, "secret": "the-secret" })
    }

    async fn night(&self) {
        back_up_all(&self.db, &self.oidc).await.unwrap();
    }

    /// Since yesterday, nothing was saved.
    async fn a_day_goes_by(&self) {
        let query = "UPDATE system.backups SET made_at = made_at - interval '1 day'";
        sqlx::query(query).execute(&self.pool).await.unwrap();
    }

    /// Going back is told as over before the former database is dropped: until
    /// then, a night leaves the company for its next round.
    async fn all_tidied(&self) {
        let turn = "SELECT pg_advisory_xact_lock(hashtextextended('system.backups:' || $1, 0))";
        let query = sqlx::query(turn).bind(self.norelia.to_string());
        query.execute(&self.pool).await.unwrap();
    }

    async fn settings(&self) -> Value {
        self.ada.ok("GET", SETTINGS, Value::Null).await
    }

    async fn backups(&self) -> Vec<Value> {
        let found = self.ada.ok("GET", BACKUPS, Value::Null).await;
        found.as_array().unwrap().clone()
    }

    fn folder(&self, tenant: Uuid) -> PathBuf {
        let folder = std::env::temp_dir().join("crm-backups");
        folder.join(tenant.to_string())
    }

    fn stored(&self, start: &str) -> usize {
        let files = self.s3.files.lock().unwrap();
        files.keys().filter(|name| name.starts_with(start)).count()
    }

    async fn accounts(&self, client: &Client) -> Vec<String> {
        let found = client.ok("GET", "/accounts", Value::Null).await;
        let accounts = found["items"].as_array().or(found.as_array()).unwrap();
        let mut names: Vec<_> = accounts
            .iter()
            .map(|account| account["name"].as_str().unwrap().to_owned())
            .collect();
        names.sort();
        names
    }

    /// An account with a file. Returns the account and the file.
    async fn add_file(&self, name: &str) -> (Value, Value) {
        let fields = schema_of(&self.ada, "accounts").await;
        let plan = field("plan", "Plan", "file");
        let plan = self.ada.ok("POST", &fields, plan).await;
        let file = sent(&self.ada, &plan, "plan.pdf", PDF).await;
        let account = json!({ "name": name, "status": "customer", "extended": { "plan": file } });
        let account = self.ada.ok("POST", "/accounts", account).await;
        (account, file)
    }

    async fn add_account(&self, name: &str) {
        let account = json!({ "name": name, "status": "customer" });
        self.ada.ok("POST", "/accounts", account).await;
    }
}

#[sqlx::test(migrations = false)]
async fn each_night_every_production_is_saved(pool: PgPool) {
    let site = Site::start(&pool).await;
    assert_eq!(site.settings().await["last"], Value::Null);
    site.add_account("Durand").await;
    // One that was made since the last night waits for the next one.
    let recent = site.ada.create_tenant(json!({ "name": "Récente" })).await;
    assert_eq!(recent["tenants"].as_array().unwrap().len(), 2);

    site.night().await;
    let saved = site.backups().await;
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0]["nightly"], true);
    assert_eq!(saved[0]["before"], Value::Null);
    assert!(saved[0]["bytes"].as_u64().unwrap() > 0);
    let shown = site.settings().await;
    assert_eq!(shown["last"]["companies"], 1);
    assert_eq!(shown["failed"], json!([]));
    assert_eq!(shown["storage"], Value::Null);
    let system = "SELECT count(*) FROM system.backups WHERE tenant_id IS NULL";
    let count = async || -> i64 { sqlx::query_scalar(system).fetch_one(&pool).await.unwrap() };
    assert_eq!(count().await, 1);

    // Once a night.
    site.night().await;
    assert_eq!(site.backups().await.len(), 1);
    assert_eq!(count().await, 1);

    // Going back to it loses what came since.
    site.add_account("Martin").await;
    let path = format!("{BACKUPS}/{}", saved[0]["id"].as_str().unwrap());
    let preview = site.ada.ok("GET", &path, Value::Null).await;
    assert_eq!(
        preview["lost"][0],
        json!({ "object_type": "account", "count": 1 })
    );
    go_back(&site.ada, &saved[0]).await;
    assert_eq!(site.accounts(&site.ada).await, ["Durand"]);

    // The old ones go away, never the last one.
    site.all_tidied().await;
    site.a_day_goes_by().await;
    site.night().await;
    let nights = |found: Vec<Value>| found.iter().filter(|one| one["nightly"] == true).count();
    assert_eq!(nights(site.backups().await), 2);
    let plan = json!({ "hour": 2, "timezone": "Europe/Paris", "days": 1 });
    site.ada.ok("PUT", SETTINGS, plan).await;
    site.a_day_goes_by().await;
    site.night().await;
    assert_eq!(nights(site.backups().await), 1);
    let folders = std::fs::read_dir(site.folder(site.norelia))
        .unwrap()
        .count();
    assert_eq!(
        folders, 2,
        "that of the night, and that made before going back"
    );

    // Only for whoever administers the CRM.
    let wrong = json!({ "hour": 24, "timezone": "Europe/Paris", "days": 30 });
    assert_eq!(site.ada.status("PUT", SETTINGS, wrong).await, 422);
    let nobody = Client {
        app: site.ada.app.clone(),
        token: String::new(),
        tenant: None,
    };
    assert_eq!(nobody.status("GET", SETTINGS, Value::Null).await, 401);
}

#[sqlx::test(migrations = false)]
async fn going_back_to_before_there_were_copies(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = norelia(&db).await;
    let claire = &norelia.client;
    let query = "ALTER TABLE system.tenants DISABLE TRIGGER USER;
                 UPDATE system.tenants SET created_at = now() - interval '2 days';
                 ALTER TABLE system.tenants ENABLE TRIGGER USER";
    sqlx::raw_sql(query).execute(&pool).await.unwrap();
    back_up_all(&db, &oidc()).await.unwrap();
    let backup = claire.ok("GET", BACKUPS, Value::Null).await[0].clone();
    let add = async |client: &Client, name: &str| {
        let schema = json!({ "name": name });
        client.send("POST", "/schemas", schema).await
    };
    // Settings that were changed since, then a first version of them for a copy.
    assert_eq!(add(claire, "Site").await.0, 201);
    norelia.link().await;
    norelia.give(json!([norelia.main]), 3).await;
    let copy = norelia.copy(norelia.input("Recette")).await;
    assert_eq!(copy["version"]["number"], 1);
    let path = format!("{BACKUPS}/{}", backup["id"].as_str().unwrap());
    let preview = claire.ok("GET", &path, Value::Null).await;
    assert_eq!(preview["from"]["number"], 1);
    assert_eq!(preview["to"], Value::Null);
    let shown = go_back(claire, &backup).await;
    // What it had then is a version too, and still only changes by another one.
    assert_eq!(shown["update"]["failure"], Value::Null, "{shown}");
    let shown = claire.ok("GET", "/environments", Value::Null).await;
    assert_eq!(shown["environments"][0]["version"]["number"], 2, "{shown}");
    assert!(
        !claire
            .ok("GET", "/schemas", Value::Null)
            .await
            .to_string()
            .contains("Site")
    );
    assert_eq!(
        reason(&add(claire, "Usine").await),
        (409, "settings_locked")
    );
}

#[sqlx::test(migrations = false)]
async fn one_that_fails_does_not_hold_up_the_others(pool: PgPool) {
    let site = Site::start(&pool).await;
    let other = site.ada.create_tenant(json!({ "name": "Forges" })).await;
    let other = other["tenants"].as_array().unwrap().iter();
    let other = other.clone().find(|one| one["name"] == "Forges").unwrap();
    let other: Uuid = other["id"].as_str().unwrap().parse().unwrap();
    site.older("created_at = now() - interval '2 days'", other)
        .await;
    let before = "database_name = 'nowhere_to_be_found'";
    site.older(before, site.norelia).await;
    site.night().await;
    let shown = site.settings().await;
    assert_eq!(shown["last"]["companies"], 1);
    assert_eq!(shown["failed"].as_array().unwrap().len(), 1);
    assert_eq!(shown["failed"][0]["company"], "Norélia");
    assert_eq!(shown["failed"][0]["last_at"], Value::Null);
    // Not before an hour.
    let tried = "SELECT tried_at FROM system.backup_failures";
    let tried = async || -> chrono::DateTime<chrono::Utc> {
        sqlx::query_scalar(tried).fetch_one(&pool).await.unwrap()
    };
    let first = tried().await;
    site.night().await;
    assert_eq!(tried().await, first);
}

#[sqlx::test(migrations = false)]
async fn backups_go_to_a_second_place(pool: PgPool) {
    let site = Site::start(&pool).await;
    let change = |field: &str, value: &str| {
        let mut storage = site.storage();
        storage[field] = json!(value);
        storage
    };
    for (field, wrong, told) in [
        ("key_id", "another", ("secret", "service_key_refused")),
        ("bucket", "elsewhere", ("bucket", "service_refuses")),
        ("address", "ftp://here", ("address", "invalid_address")),
        ("secret", "", ("secret", "required")),
    ] {
        let (_, answer) = site.ada.send("PUT", STORAGE, change(field, wrong)).await;
        assert_eq!(answer["error"]["field"], told.0, "{answer}");
        assert_eq!(answer["error"]["reason"], told.1, "{answer}");
    }
    assert_eq!(site.settings().await["storage"], Value::Null);
    let shown = site.ada.ok("PUT", STORAGE, site.storage()).await;
    assert!(!shown.to_string().contains("the-secret"));
    assert_eq!(site.stored(""), 1, "only what tells whose place it is");

    // It does not answer: backups are made, and leave as soon as it does.
    *site.s3.fails.lock().unwrap() = true;
    site.night().await;
    let shown = site.settings().await["storage"].clone();
    assert_eq!(shown["failure"]["reason"], "service_refuses");
    assert_eq!(shown["waiting"], 2);
    let backup = site.backups().await.remove(0);
    let id = backup["id"].as_str().unwrap();
    let folder = site.folder(site.norelia).join(id);
    // Larger than what is sent in one go.
    let large: Vec<u8> = (0..20_000_000_u32).map(|n| n.to_le_bytes()[1]).collect();
    std::fs::write(folder.join("large"), &large).unwrap();
    *site.s3.fails.lock().unwrap() = false;
    site.night().await;
    let shown = site.settings().await["storage"].clone();
    assert_eq!(shown["failure"], Value::Null);
    assert_eq!(shown["waiting"], 0);
    assert!(site.stored(&format!("{}/{id}", site.norelia)) > 2);
    assert!(site.stored("system/") > 1);

    // The machine lost it: it comes back.
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!(site.backups().await.len(), 0);
    site.night().await;
    assert_eq!(site.backups().await.len(), 1);
    assert!(std::fs::read(folder.join("large")).unwrap() == large);

    // Too old, it goes away from there too.
    let plan = json!({ "hour": 2, "timezone": "Europe/Paris", "days": 1 });
    site.ada.ok("PUT", SETTINGS, plan).await;
    site.a_day_goes_by().await;
    site.a_day_goes_by().await;
    site.night().await;
    assert_eq!(site.stored(&format!("{}/{id}", site.norelia)), 0);
    assert!(site.stored(&site.norelia.to_string()) > 1);

    // The secret stays if it goes to the same place only. Another CRM does not come in.
    let kept = json!({ "address": site.address, "bucket": "backups", "region": "eu-west",
                       "key_id": KEY_ID, "secret": null });
    site.ada.ok("PUT", STORAGE, kept).await;
    let owner = json!({ "id": Uuid::now_v7() }).to_string().into_bytes();
    let files = || site.s3.files.lock().unwrap();
    files().insert("crm.json".to_owned(), owner);
    let taken = site.ada.send("PUT", STORAGE, site.storage()).await;
    assert_eq!(reason(&taken), (409, "storage_taken"));

    assert_eq!(site.ada.status("DELETE", STORAGE, Value::Null).await, 204);
    assert_eq!(site.settings().await["storage"], Value::Null);
}

#[sqlx::test(migrations = false)]
async fn the_whole_crm_comes_back_on_a_new_machine(pool: PgPool) {
    // No other test may take the name of its database while there is none.
    const LOST: &str = "Nouvelle machine";
    let mut site = Site::of(&pool, LOST).await;
    // What people made with the tool for reports comes back too.
    site.db = db_of(&pool, &registry().with_report_tool(tool())).await;
    backups::make_report_tool_database(&site.db).await.unwrap();
    // Again, it changes nothing.
    backups::make_report_tool_database(&site.db).await.unwrap();
    let mut reports = enter_tool(&pool).await;
    // A run that failed may have left one.
    let made = "DROP TABLE IF EXISTS dashboards; CREATE TABLE dashboards (title text); INSERT INTO dashboards VALUES ('Sales')";
    sqlx::raw_sql(made).execute(&mut reports).await.unwrap();
    reports.close().await.unwrap();
    site.ada.ok("PUT", STORAGE, site.storage()).await;
    let (_, file) = site.add_file("Durand").await;
    // Copies are not saved.
    let copy = "ALTER TABLE system.tenants DISABLE TRIGGER USER;
        INSERT INTO system.tenants
            (id, name, slug, server_id, database_name, state, production_id, source_id, created_at)
        SELECT gen_random_uuid(), 'Essais', 'essais', server_id, 'essais_gone', 'open', id, id,
               created_at
        FROM system.tenants;
        ALTER TABLE system.tenants ENABLE TRIGGER USER;";
    sqlx::raw_sql(copy).execute(&pool).await.unwrap();
    site.night().await;
    assert_eq!(site.settings().await["last"]["companies"], 1);
    site.add_account("Too late").await;

    // Nothing is left of the machine.
    let company = inside(&pool, LOST).await;
    let name: String = sqlx::query_scalar("SELECT current_database()::text")
        .fetch_one(&company)
        .await
        .unwrap();
    company.close().await;
    let gone = format!("DROP DATABASE \"{name}\" WITH (FORCE)");
    // PostgreSQL itself may be tidying it up, that only it can stop.
    while let Err(error) = sqlx::raw_sql(AssertSqlSafe(gone.as_str()))
        .execute(&pool)
        .await
    {
        assert!(error.to_string().contains("terminate process"), "{error}");
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    let system = "SELECT id FROM system.backups WHERE tenant_id IS NULL";
    let system: Uuid = sqlx::query_scalar(system).fetch_one(&pool).await.unwrap();
    let folder = std::env::temp_dir().join("crm-backups/system");
    std::fs::remove_dir_all(folder.join(system.to_string())).unwrap();
    std::fs::remove_dir_all(site.folder(site.norelia)).unwrap();
    for folder in ["crm-files", "crm-backups/files"] {
        let folder = std::env::temp_dir().join(folder);
        std::fs::remove_dir_all(folder.join(site.norelia.to_string())).unwrap();
    }
    let clear = "DROP SCHEMA system CASCADE";
    sqlx::raw_sql(clear).execute(&pool).await.unwrap();
    // The new one already started, and made an empty one.
    let mut reports = enter_tool(&pool).await;
    let empty = "DROP TABLE dashboards";
    sqlx::raw_sql(empty).execute(&mut reports).await.unwrap();
    reports.close().await.unwrap();

    let login = StorageLogin {
        address: Url::parse(&site.address).unwrap(),
        bucket: "backups".to_owned(),
        region: "eu-west".to_owned(),
        key_id: KEY_ID.to_owned(),
        secret: Secret::new("secret", "the-secret").unwrap(),
    };
    let registry = crm_app::registry().unwrap().with_report_tool(tool());
    let rebuild = async || {
        let key = Some(secret_key());
        let done = backups::rebuild(&registry, pool.clone(), key, &login, true).await;
        done.unwrap()
    };
    let rebuilt = rebuild().await;
    assert_eq!(rebuilt.len(), 2);
    assert_eq!(rebuilt[0].name, LOST);
    if let Outcome::Failed(why) = &rebuilt[0].outcome {
        panic!("{why:?}");
    }
    assert!(matches!(rebuilt[0].outcome, Outcome::Restored(_)));
    assert!(matches!(rebuilt[1].outcome, Outcome::CopyLost));
    // Again, it changes nothing.
    let again = rebuild().await;
    assert_eq!(again.len(), 1);
    assert!(matches!(again[0].outcome, Outcome::StillThere));

    // Ada signs in as before, and finds everything as it was that night.
    let db = registry
        .open(pool.clone(), Some(secret_key()))
        .await
        .unwrap();
    let ada = Client {
        app: app_with(&db, oidc()),
        token: site.ada.token.clone(),
        tenant: site.ada.tenant.clone(),
    };
    assert_eq!(site.accounts(&ada).await, ["Durand"]);
    assert_eq!(content(&ada, &file).await, (200, PDF.to_vec()));
    let trace = "SELECT count(*) FROM system.events";
    let mut tx = as_tenant(&pool, site.norelia).await;
    let events: i64 = sqlx::query_scalar(trace).fetch_one(&mut *tx).await.unwrap();
    assert!(events > 0, "what belongs to each tenant was saved too");
    drop(tx);
    let shown = ada.ok("GET", SETTINGS, Value::Null).await;
    assert_eq!(shown["storage"]["bucket"], "backups");
    let mut reports = enter_tool(&pool).await;
    let titles = sqlx::query_scalar("SELECT title FROM dashboards").fetch_all(&mut reports);
    let titles: Vec<String> = titles.await.unwrap();
    assert_eq!(titles, ["Sales"]);
    reports.close().await.unwrap();
}

#[sqlx::test(migrations = false)]
async fn what_was_erased_does_not_come_back_with_a_backup(pool: PgPool) {
    let site = Site::start(&pool).await;
    let (durand, file) = site.add_file("Durand").await;
    site.night().await;
    let saved = std::env::temp_dir().join("crm-backups/files");
    let saved = saved.join(site.norelia.to_string());
    let saved = saved.join(file.as_str().unwrap());
    assert!(saved.is_file());

    // The disk lost it: the backup of the night has it.
    let whole = std::env::temp_dir().join("crm-files");
    let whole = whole.join(site.norelia.to_string());
    let whole = whole.join(file.as_str().unwrap());
    std::fs::remove_file(&whole).unwrap();
    assert_eq!(content(&site.ada, &file).await.0, 200);

    // Taken off, then erased for good.
    let path = format!("/accounts/{}", id(&durand));
    let now = site.ada.ok("GET", &path, Value::Null).await;
    let account = json!({ "name": "Durand", "status": "customer", "extended": {} });
    let body = json!({ "version": now["version"], "account": account });
    site.ada.ok("PUT", &path, body).await;
    let own = inside(&pool, "Norélia").await;
    sqlx::raw_sql("UPDATE kernel.files SET removed_at = now() - interval '31 days'")
        .execute(&own)
        .await
        .unwrap();
    own.close().await;
    crm_kernel::files::sweep(&site.db).await.unwrap();
    assert!(!whole.exists() && !saved.exists());

    let backup = site.backups().await.remove(0);
    go_back(&site.ada, &backup).await;
    let back = site.ada.ok("GET", &path, Value::Null).await;
    assert_eq!(back["extended"]["plan"], file);
    site.all_tidied().await;
    assert_eq!(state(&site.ada, &file).await, "erased");
    assert_eq!(details(&site.ada, &file).await["name"], "plan.pdf");
}
