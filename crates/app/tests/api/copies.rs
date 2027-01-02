//! Copies of a tenant, made with the real Supabase and Greenmask.

use std::time::Duration;

use crm_kernel::Db;
use crm_kernel::auth::{self, Oidc, OidcConfig};
use serde_json::{Value, json};
use sqlx::PgPool;
use sqlx::postgres::PgConnectOptions;
use uuid::Uuid;

use crate::batches::hold;
use crate::common::{Client, app_with, db, inside, secret_key};
use crate::git::{GitService, KEY};

pub const ENVIRONMENTS: &str = "/environments";
const OFFER: &str = "/environments/copies";

pub struct Company {
    pub client: Client,
    pub id: Uuid,
    pub customer: Value,
    pub git: std::sync::Arc<GitService>,
    pub main: Value,
}

/// Claire administers the CRM, a customer account, and Norelia.
pub async fn company(db: &Db) -> Company {
    let config = OidcConfig {
        public_url: "https://crm.example.com".to_owned(),
        secret_key: secret_key(),
        allow_private_network: true,
    };
    let mut client = Client {
        app: app_with(db, Oidc::new(config).unwrap()),
        token: String::new(),
        tenant: None,
    };
    let account = json!({ "name": "Claire", "email": "claire@example.com",
                          "password": "a long enough password" });
    let session = client.ok("POST", "/auth/setup", account).await;
    client.token = session["token"].as_str().unwrap().to_owned();
    let profile = client.create_tenant(json!({ "name": "Norélia" })).await;
    let id: Uuid = profile["tenants"][0]["id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    client.tenant = Some(id.to_string());
    let main = client.get("/auth/servers").await.1[0]["id"].clone();
    Company {
        customer: client.customer().await,
        client,
        id,
        git: GitService::start().await,
        main,
    }
}

impl Company {
    pub async fn link(&self) {
        let url = self.git.repository("norelia").await;
        let input = json!({ "url": url, "username": null, "key": KEY });
        self.client
            .ok("PUT", "/environments/repository", input)
            .await;
    }

    pub async fn give(&self, servers: Value, copies: i64) {
        let path = format!(
            "/auth/customers/{}/resources",
            self.customer.as_str().unwrap()
        );
        let limits = json!({ "copies": copies, "space_gb": 10 });
        let input = json!({ "server_id": self.main, "limits": null,
                            "copies": { "servers": servers, "limits": limits } });
        self.client.ok("PUT", &path, input).await;
    }

    pub fn input(&self, name: &str) -> Value {
        json!({ "name": name, "source_id": self.id, "server_id": self.main })
    }

    /// Waits until the environment of this name is open, or failed.
    async fn settled(&self, name: &str) -> Value {
        for _ in 0..600 {
            let shown = self.client.ok("GET", ENVIRONMENTS, Value::Null).await;
            let found = named(&shown, name);
            if found["open"] == true || !found["failure"].is_null() {
                return found;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        panic!("the copy never ends");
    }

    pub async fn copy(&self, input: Value) -> Value {
        let name = input["name"].as_str().unwrap().to_owned();
        self.client.ok("POST", ENVIRONMENTS, input).await;
        let copy = self.settled(&name).await;
        assert_eq!(copy["open"], true, "{copy}");
        copy
    }

    /// The same person, in another environment.
    pub fn within(&self, environment: &Value) -> Client {
        Client {
            app: self.client.app.clone(),
            token: self.client.token.clone(),
            tenant: Some(environment["id"].as_str().unwrap().to_owned()),
        }
    }
}

pub fn named(shown: &Value, name: &str) -> Value {
    let all = shown["environments"].as_array().unwrap();
    let found = all.iter().find(|one| one["name"] == name);
    found.cloned().unwrap_or_default()
}

pub fn reason(answer: &(axum::http::StatusCode, Value)) -> (u16, &str) {
    let reason = answer.1["error"]["reason"].as_str().unwrap_or_default();
    (answer.0.as_u16(), reason)
}

/// Another server, that does not answer yet.
pub async fn silent_server(pool: &PgPool) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO system.servers (id, name, host, port, username, password, space_gb)
         VALUES ($1, 'Lyon', '127.0.0.1', 1, 'crm', $2, 100)",
    )
    .bind(id)
    .bind(secret_key().encrypt(id, "wrong").unwrap())
    .execute(pool)
    .await
    .unwrap();
    id
}

/// It is that of the tests, seen from elsewhere.
pub async fn awaken(pool: &PgPool, id: Uuid) {
    let text = std::env::var("DATABASE_URL").unwrap();
    let url: PgConnectOptions = text.parse().unwrap();
    let login = text.split('@').next().unwrap();
    let password = login.rsplit(':').next().unwrap();
    sqlx::query("UPDATE system.servers SET port = $2, username = $3, password = $4 WHERE id = $1")
        .bind(id)
        .bind(i32::from(url.get_port()))
        .bind(url.get_username())
        .bind(secret_key().encrypt(id, password).unwrap())
        .execute(pool)
        .await
        .unwrap();
}

pub async fn count(pool: &PgPool, table: &str) -> i64 {
    let query = format!("SELECT count(*) FROM {table}");
    sqlx::query_scalar(sqlx::AssertSqlSafe(query))
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = false)]
async fn a_copy_has_the_settings_and_nobody_real(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = company(&db).await;
    let claire = &norelia.client;
    let mut columns = Vec::new();
    for (table, key, kind) in [
        ("accounts", "headcount", "number"),
        ("contacts", "note", "text"),
        ("contacts", "speaks", "text"),
        ("contacts", "vip", "boolean"),
        ("contacts", "grades", "number"),
        ("contacts", "home", "object"),
        ("accounts", "tags", "text"),
        ("accounts.addresses", "hours", "text"),
        ("accounts.addresses", "days", "text"),
        ("contacts.emails", "note", "text"),
        ("contacts.emails", "speaks", "text"),
        ("contacts.phones", "note", "text"),
        ("contacts.phones", "marks", "number"),
        ("contacts.links", "note", "text"),
        ("contacts.links", "vip", "boolean"),
    ] {
        let path = format!("/schemas/tables/{table}");
        let schema = claire.ok("PUT", &path, Value::Null).await;
        let path = format!("/schemas/{}/fields", schema["id"].as_str().unwrap());
        let multiple = ["speaks", "grades", "tags", "days", "marks"].contains(&key);
        let field = json!({ "key": key, "labels": { "fr": key }, "type": kind,
                            "multiple": multiple });
        let made = claire.ok("POST", &path, field).await;
        if let Some(group) = made["nested_schema_id"].as_str() {
            let path = format!("/schemas/{group}/fields");
            let door = json!({ "key": "door", "labels": { "fr": "Porte" }, "type": "text" });
            claire.ok("POST", &path, door).await;
        }
        columns.push(made);
    }
    // Those who are there are not in a copy.
    for (key, target, multiple) in [
        ("sellers", "user", true),
        ("backup", "user", false),
        ("crew", "team", true),
    ] {
        let fields = crate::objects::schema_of(claire, "accounts").await;
        let field = json!({ "key": key, "labels": { "fr": key }, "type": "link",
                            "target": target, "multiple": multiple, "opens_record": true });
        claire.ok("POST", &fields, field).await;
    }
    let crew = claire
        .ok("POST", "/teams", json!({ "name": "Ventes" }))
        .await;
    let belgian = json!({ "name": "Norélia", "slug": "norelia", "country": "BE" });
    claire.ok("PUT", "/tenant", belgian).await;
    norelia.link().await;
    norelia.give(json!([norelia.main]), 2).await;

    let parent = claire.create("Aciéries Durand", None).await;
    let child = claire.create("Durand Nantes", Some(&parent)).await;
    let me = claire.get("/auth/me").await.1["user"]["id"].clone();
    let change = json!({ "version": 1, "account": {
        "name": "Durand Nantes", "status": "customer", "parent_id": parent,
        "assigned_user_id": me, "extended": { "headcount": 12, "tags": ["b", "a"],
            "sellers": [me], "backup": me, "crew": [crew["id"]] },
    } });
    claire
        .ok("PUT", &format!("/accounts/{child}"), change)
        .await;
    let hours = json!({ "hours": "8 h", "days": ["lundi", "mardi"] });
    let address = json!({ "kind": "billing", "line1": "1 rue", "city": "Nantes",
                          "country": "FR", "is_primary": true, "extended": hours });
    let addresses = format!("/accounts/{child}/addresses");
    claire.ok("POST", &addresses, address).await;
    let contact = json!({
        "contact": {
            "first_name": "Honorine", "last_name": "Quimperlé", "assigned_user_id": me,
            "extended": { "note": "Honorine aime le thé", "speaks": ["Honorine"], "vip": true,
                          "grades": [12, 8], "home": { "door": "Chez Honorine" } },
        },
        "emails": [{ "kind": "work", "value": "honorine@quimperle.fr",
                     "extended": { "note": "Honorine", "speaks": ["Honorine"] } }],
        "phones": [{ "kind": "mobile", "value": "+33612345678",
                     "extended": { "note": "Honorine", "marks": [3, 4] } }],
        "account": { "account_id": child, "job_title": "Directrice",
                     "extended": { "note": "Honorine", "vip": true } },
    });
    claire.ok("POST", "/contacts", contact).await;
    let alone = json!({ "contact": { "last_name": "Sans compte" } });
    claire.ok("POST", "/contacts", alone).await;

    let offer = claire.ok("GET", OFFER, Value::Null).await;
    assert_eq!(offer["refusal"], Value::Null);
    assert_eq!((&offer["count"], &offer["copies"]), (&json!(0), &json!(2)));
    assert_eq!(offer["servers"][0]["production"], true);
    assert_eq!(offer["servers"][0]["problem"], Value::Null);

    // Settings changed since the repository was linked make another version.
    let role = json!({ "name": "Ventes", "permissions": ["accounts.read"] });
    claire.ok("POST", "/roles", role).await;
    let copy = norelia.copy(norelia.input("Recette")).await;
    assert_eq!(copy["slug"], "norelia-recette");
    assert!(
        copy["database"]
            .as_str()
            .unwrap()
            .starts_with("norelia_recette")
    );
    assert_eq!(copy["production_id"], json!(norelia.id));
    assert_eq!(copy["source_id"], json!(norelia.id));
    assert_eq!(copy["version"]["number"], 2);
    assert_eq!(copy["member"], true);
    assert!(copy["bytes"].as_i64().unwrap() > 0);
    let shown = claire.ok("GET", ENVIRONMENTS, Value::Null).await;
    assert_eq!(named(&shown, "Norélia")["version"]["number"], 2);

    // What was put there.
    let recette = norelia.within(&copy);
    let production = inside(&pool, "Norélia").await;
    let copied = inside(&pool, "Recette").await;
    for table in [
        "kernel.settings_lock",
        "kernel.roles",
        "kernel.profiles",
        "schemas.fields",
        "accounts.accounts",
        "schemas.list_values",
    ] {
        let expected = count(&production, table).await;
        assert_eq!(count(&copied, table).await, expected, "{table}");
    }
    assert_eq!(count(&copied, "contacts.contacts").await, 1);
    let account = recette
        .ok("GET", &format!("/accounts/{child}"), Value::Null)
        .await;
    assert_eq!(account["name"], "Durand Nantes");
    assert_eq!(
        account["extended"],
        json!({ "headcount": 12, "tags": ["b", "a"] })
    );
    // Those of an address too.
    assert_eq!(account["addresses"][0]["extended"], hours);
    assert_eq!(account["addresses"][0]["is_primary"], true);
    assert_eq!(account["assigned_user_id"], Value::Null);
    let contacts = recette.ok("GET", "/contacts", Value::Null).await;
    assert!(
        contacts.to_string().contains("example.invalid"),
        "{contacts}"
    );
    assert_eq!(contacts["items"][0]["assigned_user_id"], Value::Null);
    let everything: String = sqlx::query_scalar(
        "SELECT string_agg(row, '') FROM (
             SELECT to_jsonb(t)::text AS row FROM contacts.contacts t
             UNION ALL SELECT to_jsonb(t)::text FROM contacts.emails t
             UNION ALL SELECT to_jsonb(t)::text FROM contacts.phones t
             UNION ALL SELECT to_jsonb(t)::text FROM contacts.links t
             UNION ALL SELECT to_jsonb(t)::text FROM contacts.contacts_history t
             UNION ALL SELECT to_jsonb(t)::text FROM contacts.links_history t
             UNION ALL SELECT to_jsonb(t)::text FROM contacts.emails_history t
             UNION ALL SELECT to_jsonb(t)::text FROM contacts.phones_history t
             UNION ALL SELECT to_jsonb(t)::text FROM kernel.events t) everything",
    )
    .fetch_one(&copied)
    .await
    .unwrap();
    for real in ["Honorine", "Quimperlé", "quimperle", "+33612345678"] {
        assert!(!everything.contains(real), "{real}");
    }
    assert!(everything.contains(r#": true"#));
    // Where anything can be written, nothing is copied.
    for (table, expected) in [("grades", 2), ("speaks", 0), ("home", 0)] {
        let table = format!("contacts.x_{table}");
        assert_eq!(count(&copied, &table).await, expected, "{table}");
    }
    let contact = contacts["items"][0]["id"].as_str().unwrap();
    let path = format!("/contacts/{contact}");
    let contact = recette.ok("GET", &path, Value::Null).await;
    assert_eq!(contact["emails"][0]["extended"], json!({}));
    assert_eq!(contact["phones"][0]["extended"], json!({ "marks": [3, 4] }));
    assert_eq!(contact["accounts"][0]["extended"], json!({ "vip": true }));
    // It lives on its own.
    recette.create("Forges", None).await;
    assert_eq!(count(&production, "accounts.accounts").await, 2);

    // The settings stay as they are, in both.
    hold(&pool, "Recette").await;
    for client in [claire, &recette] {
        let path = format!("/auth/access/{}", client.tenant.as_ref().unwrap());
        let access = client.ok("GET", &path, Value::Null).await;
        assert_eq!(access["settings_locked"], client.tenant == claire.tenant);
        assert_eq!(access["country"], "BE");
        for (method, path, body) in [
            (
                "POST",
                "/roles",
                json!({ "name": "Autre", "permissions": [] }),
            ),
            (
                "POST",
                "/accounts/address-types",
                json!({ "labels": { "fr": "Usine" } }),
            ),
            (
                "PUT",
                "/tenant/cultures",
                json!({ "cultures": ["fr-FR", "en-GB"], "culture": "fr-FR" }),
            ),
        ] {
            let answer = client.send(method, path, body).await;
            assert_eq!(
                reason(&answer),
                (409, "settings_locked"),
                "{path} {}",
                answer.1
            );
        }
    }

    // Whoever signed in with the provider of the production enters its copies.
    sqlx::raw_sql("ALTER TABLE system.sessions DROP CONSTRAINT sessions_check")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE system.sessions SET tenant_id = $1")
        .bind(norelia.id)
        .execute(&pool)
        .await
        .unwrap();
    recette.ok("GET", "/accounts", Value::Null).await;
    let me = claire.get("/auth/me").await.1;
    assert_eq!(me["tenants"].as_array().unwrap().len(), 2);
    sqlx::query("UPDATE system.sessions SET tenant_id = NULL")
        .execute(&pool)
        .await
        .unwrap();

    // Everything starts from the production.
    let shown = recette.ok("GET", ENVIRONMENTS, Value::Null).await;
    assert_eq!(shown["environments"].as_array().unwrap().len(), 2);
    assert_eq!(shown["repository"], Value::Null);
    let git = json!({ "url": norelia.git.repository("x").await, "username": null, "key": KEY });
    for (method, path, body) in [
        ("GET", OFFER, Value::Null),
        ("POST", ENVIRONMENTS, norelia.input("Autre")),
        ("PUT", "/environments/repository", git),
    ] {
        let answer = recette.send(method, path, body).await;
        assert_eq!(reason(&answer), (409, "copy_refuses"), "{path}");
    }
    let me = claire.get("/auth/me").await.1;
    assert_eq!(me["tenants"].as_array().unwrap().len(), 2);
    let found = me["tenants"].as_array().unwrap();
    let found = found.iter().find(|t| t["name"] == "Recette").unwrap();
    assert_eq!(found["production"]["name"], "Norélia");
    let page = claire
        .ok("GET", "/auth/tenants/norelia-recette", Value::Null)
        .await;
    assert_eq!(page["production"]["slug"], "norelia");

    // A copy of the copy, then no more.
    let mut input = norelia.input("Essais");
    input["source_id"] = copy["id"].clone();
    let second = norelia.copy(input).await;
    assert_eq!(second["source_id"], copy["id"]);
    assert_eq!(second["production_id"], json!(norelia.id));
    assert_eq!(second["version"]["number"], 2);
    let names = norelia
        .within(&second)
        .ok("GET", "/accounts", Value::Null)
        .await;
    assert!(names.to_string().contains("Forges"));
    let answer = claire
        .send("POST", ENVIRONMENTS, norelia.input("Encore"))
        .await;
    assert_eq!(reason(&answer), (409, "copy_limit_reached"));
    let offer = claire.ok("GET", OFFER, Value::Null).await;
    assert_eq!(offer["refusal"]["reason"], "copy_limit_reached");
}

#[sqlx::test(migrations = false)]
async fn a_copy_needs_a_repository_and_resources(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = company(&db).await;
    let claire = &norelia.client;
    let refused = async |input: Value, expected: (u16, &str)| {
        let answer = claire.send("POST", ENVIRONMENTS, input).await;
        assert_eq!(reason(&answer), expected);
    };
    refused(norelia.input("Recette"), (409, "no_repository")).await;
    norelia.link().await;
    refused(norelia.input("Recette"), (409, "no_copy_resources")).await;
    let offer = claire.ok("GET", OFFER, Value::Null).await;
    assert_eq!(offer["refusal"]["reason"], "no_copy_resources");
    norelia.give(json!([norelia.main]), 3).await;
    refused(norelia.input(" "), (422, "required")).await;
    refused(norelia.input("production"), (422, "copy_name_taken")).await;
    let mut elsewhere = norelia.input("Recette");
    elsewhere["server_id"] = json!(Uuid::now_v7());
    refused(elsewhere, (409, "server_gone")).await;
    let mut unknown = norelia.input("Recette");
    unknown["source_id"] = json!(Uuid::now_v7());
    refused(unknown, (404, "")).await;

    // Nobody would enter the copy made by a program.
    let token = auth::create_token(&db, norelia.id, "test").await.unwrap();
    let program = Client {
        app: claire.app.clone(),
        token: token.secret,
        tenant: None,
    };
    let answer = program
        .send("POST", ENVIRONMENTS, norelia.input("Recette"))
        .await;
    assert_eq!(reason(&answer), (403, "person_expected"));
    // None of these changed anything.
    claire
        .ok(
            "POST",
            "/roles",
            json!({ "name": "Ventes", "permissions": [] }),
        )
        .await;
}

#[sqlx::test(migrations = false)]
async fn a_copy_that_fails_leaves_nothing(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = company(&db).await;
    let claire = &norelia.client;
    norelia.link().await;
    let dead = silent_server(&pool).await;
    norelia.give(json!([norelia.main, dead]), 3).await;
    let offer = claire.ok("GET", OFFER, Value::Null).await;
    let lyon = &offer["servers"][1];
    assert_eq!(lyon["name"], "Lyon");
    assert_eq!(lyon["problem"]["reason"], "server_unreachable");
    assert_eq!(lyon["environments"], 0);

    let mut input = norelia.input("Recette");
    input["server_id"] = json!(dead);
    claire.ok("POST", ENVIRONMENTS, input).await;
    let failed = norelia.settled("Recette").await;
    assert_eq!(failed["failure"], "unreachable");
    assert_eq!(claire.get("/auth/me").await.1["creations"], json!([]));
    let role = |name: &str| json!({ "name": name, "permissions": [] });
    let answer = claire.send("POST", "/roles", role("Ventes")).await;
    assert_eq!(reason(&answer), (409, "settings_locked"));

    // Given up: as if nothing had happened.
    let path = format!("{ENVIRONMENTS}/{}", failed["id"].as_str().unwrap());
    let shown = claire.ok("DELETE", &path, Value::Null).await;
    assert_eq!(shown["environments"].as_array().unwrap().len(), 1);
    claire.ok("POST", "/roles", role("Ventes")).await;

    // Half made, then repaired: starts again from nothing.
    let mut input = norelia.input("Recette");
    input["server_id"] = json!(dead);
    claire.ok("POST", ENVIRONMENTS, input).await;
    let failed = norelia.settled("Recette").await;
    awaken(&pool, dead).await;
    let id = failed["id"].as_str().unwrap();
    let path = format!("{ENVIRONMENTS}/{id}/retry");
    claire.ok("POST", &path, Value::Null).await;
    let copy = norelia.settled("Recette").await;
    assert_eq!(copy["open"], true, "{copy}");
    // The role added in between is there.
    let roles = norelia.within(&copy).ok("GET", "/roles", Value::Null).await;
    assert!(roles.to_string().contains("Ventes"));
}
