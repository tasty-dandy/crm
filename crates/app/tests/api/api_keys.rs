//! The keys that a person gives to programs that work for them.

use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::Request;
use crm_kernel::auth;
use crm_kernel::culture::Culture;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

use crate::access_profiles::{bob, input};
use crate::backups::{BACKUPS, go_back, join_as, put};
use crate::common::{Client, app, as_tenant, db, db_of, inside, registry};
use crate::copies::{company, count};
use crate::modules::{refusal, why};
use crate::objects::id;
use crate::updates::{change, prepared};
use crate::users::tenant;

const PATH: &str = "/connections";
const PROFILES: &str = "/access-profiles";
/// Those of everyone.
const ALL: &str = "/connections/all";
const LIMIT: &str = "/connections/limit";
/// What programs call.
const VIEWS: &str = "/v1/views";
const ACCOUNTS: &str = "/v1/views/accounts/records";
const CONTACTS: &str = "/v1/views/contacts/records";

pub async fn profile(client: &Client, name: &str, permissions: &[&str]) -> Value {
    client.ok("POST", PROFILES, input(name, permissions)).await
}

fn asking(name: &str, profile: &Value, end: Value) -> Value {
    json!({ "name": name, "access_profile_id": profile["id"], "end": end })
}

/// A key without end, and the program that has it.
pub async fn key(client: &Client, name: &str, profile: &Value) -> (Client, Value) {
    made(client, asking(name, profile, json!("never"))).await
}

/// The same, for less than a year.
pub async fn key_for_now(client: &Client, name: &str, profile: &Value) -> (Client, Value) {
    let day = chrono::Utc::now().date_naive() + chrono::Duration::days(300);
    made(client, asking(name, profile, json!({ "last_day": day }))).await
}

async fn made(client: &Client, asked: Value) -> (Client, Value) {
    let made = client.ok("POST", PATH, asked).await;
    let program = Client {
        app: client.app.clone(),
        token: made["key"].as_str().unwrap().to_owned(),
        tenant: None,
    };
    (program, made["connection"].clone())
}

fn per_minute(calls: Value) -> Value {
    json!({ "calls_per_minute": calls })
}

fn path(connection: &Value) -> String {
    format!("{PATH}/{}", id(connection))
}

async fn states(client: &Client) -> Vec<(String, String)> {
    let shown = client.ok("GET", PATH, Value::Null).await;
    let text = |one: &Value, key: &str| one[key].as_str().unwrap().to_owned();
    let all = shown.as_array().unwrap().iter();
    all.map(|one| (text(one, "name"), text(one, "state")))
        .collect()
}

fn state(name: &str, state: &str) -> (String, String) {
    (name.to_owned(), state.to_owned())
}

/// Whether it is let in. Every key that is not gets the same answer.
async fn works(program: &Client) -> bool {
    let (status, answer) = program.get(VIEWS).await;
    let unknown = Client {
        app: program.app.clone(),
        token: format!("crmkey_{}", "0".repeat(64)),
        tenant: None,
    };
    if status == 200 {
        return true;
    }
    assert_eq!((status, answer), unknown.get(VIEWS).await);
    assert_eq!(status, 401);
    false
}

/// Adds a role to someone: see [`bob`].
async fn allow(admin: &Client, role: &str, permissions: &[&str]) {
    admin.ok("PUT", role, input("Bob", permissions)).await;
}

#[sqlx::test(migrations = false)]
async fn a_key_does_what_its_profile_allows(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (tenant_id, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let all = ["accounts.write", "contacts.read", "api.create_key"];
    let (bob, role) = bob(&ada, &all).await;
    let reading = profile(&bob, "Reading", &["accounts.read"]).await;
    let (site, shown) = key(&bob, "Site web", &reading).await;
    assert_eq!(shown["state"], "active");
    assert_eq!(shown["access_profile"], "Reading");
    assert_eq!(shown["last_used_at"], Value::Null);

    assert!(works(&site).await);
    assert_eq!(site.get(ACCOUNTS).await.0, 200);
    // What it does not see does not exist.
    let answer = site.get(CONTACTS).await;
    assert_eq!(why(&answer), refusal(404, "view", "unknown_view"));

    // A profile of more, then of less: known at the next request.
    let changed = format!("{PROFILES}/{}", id(&reading));
    let more = input("Reading", &["accounts.write", "contacts.read"]);
    let more = bob.ok("PUT", &changed, more).await;
    assert_eq!(more["used_by"], json!(["Site web"]));
    assert_eq!(site.get(CONTACTS).await.0, 200);
    allow(&ada, &role, &["accounts.write", "api.create_key"]).await;
    assert_eq!(site.get(CONTACTS).await.0, 404);

    // Nothing of what the screens call, whatever the method, the accesses included.
    let refused = refusal(403, "-", "for_screens");
    let account = json!({ "name": "X", "status": "prospect" });
    for (method, path, body) in [
        ("GET", "/accounts".to_owned(), Value::Null),
        ("POST", "/accounts".to_owned(), account),
        ("GET", "/views/account".to_owned(), Value::Null),
        ("GET", PATH.to_owned(), Value::Null),
        (
            "POST",
            PATH.to_owned(),
            asking("X", &reading, json!("never")),
        ),
        ("DELETE", path(&shown), Value::Null),
        ("GET", path(&shown), Value::Null),
        ("GET", ALL.to_owned(), Value::Null),
        ("GET", LIMIT.to_owned(), Value::Null),
        ("PUT", LIMIT.to_owned(), per_minute(json!(5))),
        ("GET", PROFILES.to_owned(), Value::Null),
        ("POST", PROFILES.to_owned(), input("X", &["accounts.read"])),
        ("PUT", changed.clone(), input("X", &["accounts.read"])),
        ("DELETE", changed.clone(), Value::Null),
    ] {
        let answer = site.send(method, &path, body).await;
        assert_eq!(why(&answer), refused, "{method} {path}");
    }
    let (_, answer) = site.get("/accounts").await;
    let message = answer["error"]["message"].as_str().unwrap();
    assert!(message.contains("/api/v1"), "{message}");
    let of_sessions = format!("/auth/access/{tenant_id}");
    assert_eq!(site.status("GET", &of_sessions, Value::Null).await, 401);

    // Nobody gets the key again, and only its hash is kept.
    let secret = &site.token;
    let shown = bob.ok("GET", PATH, Value::Null).await;
    assert!(!shown.to_string().contains(secret));
    assert!(shown[0]["last_used_at"].is_string());
    let kept: String = sqlx::query_scalar("SELECT key_hash FROM system.connection_keys")
        .fetch_one(&mut *as_tenant(&pool, tenant_id).await)
        .await
        .unwrap();
    assert!(!kept.contains(secret) && !secret.contains(&kept));
    let events = ada.ok("GET", "/events", Value::Null).await;
    assert!(!events.to_string().contains(secret) && !events.to_string().contains(&kept));
}

#[sqlx::test(migrations = false)]
async fn that_of_an_administrator_administers_nothing(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let all = ada.ok("GET", PROFILES, Value::Null).await["available"].clone();
    let everything = json!({ "name": "Everything", "permissions": all });
    let everything = ada.ok("POST", PROFILES, everything).await;
    // One that reads for reports lasts a year at most.
    let (program, _) = key_for_now(&ada, "All", &everything).await;
    assert_eq!(program.get(CONTACTS).await.0, 200);
    for (method, path, body) in [
        ("GET", "/users/invitations", Value::Null),
        ("POST", "/roles", input("X", &["accounts.read"])),
        (
            "PUT",
            "/tenant/timezone",
            json!({ "timezone": "Europe/Paris" }),
        ),
        ("GET", "/environments", Value::Null),
        ("GET", "/events", Value::Null),
    ] {
        let answer = program.send(method, path, body).await;
        let refused = refusal(403, "-", "for_screens");
        assert_eq!(why(&answer), refused, "{method} {path}");
    }
}

#[sqlx::test(migrations = false)]
async fn it_only_sees_what_its_owner_sees(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let (bob, role) = bob(&ada, &["accounts.write", "api.create_key"]).await;
    let own = json!({ "name": "Bob", "permissions": ["accounts.write", "api.create_key"],
                      "scopes": { "accounts.read": "own" } });
    ada.ok("PUT", &role, own).await;
    let hidden = ada.create("Hidden", None).await;
    let person = bob.ok("GET", "/auth/me", Value::Null).await["user"]["id"].clone();
    let of_bob = json!({ "name": "Mine", "status": "prospect", "assigned_user_id": person });
    let mine = bob.ok("POST", "/accounts", of_bob).await;
    let mine = id(&mine).to_owned();
    let reading = profile(&bob, "Reading", &["accounts.read"]).await;
    let (program, _) = key(&bob, "Site web", &reading).await;
    let listed = program.ok("GET", ACCOUNTS, Value::Null).await;
    assert_eq!(listed["total"], 1);
    assert_eq!(listed["records"][0]["key"], json!(mine));
    let opened = async |id: &str| program.get(&format!("{ACCOUNTS}/{id}")).await.0.as_u16();
    assert_eq!((opened(&mine).await, opened(&hidden).await), (200, 404));
}

#[sqlx::test(migrations = false)]
async fn it_stops_with_its_end_its_cut_or_the_right(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let allowed = ["accounts.read", "api.create_key"];
    let (bob, role) = bob(&ada, &allowed).await;
    let reading = profile(&bob, "Reading", &["accounts.read"]).await;
    let (first, shown) = key(&bob, "First", &reading).await;
    let (second, _) = key(&bob, "Second", &reading).await;

    // Losing the right suspends them, and their owner still sees them.
    allow(&ada, &role, &["accounts.read"]).await;
    assert!(!works(&first).await);
    let suspended = [state("Second", "suspended"), state("First", "suspended")];
    assert_eq!(states(&bob).await, suspended);
    let answer = bob.send("POST", PATH, asking("X", &reading, json!("never")));
    let expected = refusal(403, "-", "missing_permission");
    assert_eq!(why(&answer.await), expected);
    assert_eq!(bob.status("DELETE", &path(&shown), Value::Null).await, 204);
    // The other right is not for keys.
    allow(&ada, &role, &["accounts.read", "api.connect_agent"]).await;
    assert!(!works(&second).await);
    allow(&ada, &role, &allowed).await;
    assert!(works(&second).await && !works(&first).await);
    assert_eq!(bob.status("DELETE", &path(&shown), Value::Null).await, 204);
    assert_eq!(
        states(&bob).await,
        [state("Second", "active"), state("First", "cut")]
    );

    // The last day counts, and the next one does not.
    let today: String =
        sqlx::query_scalar("SELECT (now() AT TIME ZONE 'Europe/Paris')::date::text")
            .fetch_one(&pool)
            .await
            .unwrap();
    for (end, status) in [
        (json!({ "last_day": "2020-01-01" }), 422),
        (Value::Null, 400),
        (json!({ "last_day": today }), 201),
    ] {
        let made = asking("Short", &reading, end.clone());
        assert_eq!(bob.status("POST", PATH, made).await, status, "{end}");
    }
    let inside = inside(&pool, "Tenant").await;
    let age = "ALTER TABLE kernel.connections DISABLE TRIGGER USER;
               UPDATE kernel.connections SET last_day = now()::date - 2 WHERE name = 'Second';
               ALTER TABLE kernel.connections ENABLE TRIGGER USER";
    sqlx::raw_sql(age).execute(&inside).await.unwrap();
    assert!(!works(&second).await);
    assert!(states(&bob).await.contains(&state("Second", "ended")));
    // What no longer works does not use the profile any more.
    let profiles = bob.ok("GET", PROFILES, Value::Null).await;
    assert_eq!(profiles["profiles"][0]["used_by"], json!(["Short"]));

    // Hers are not those of someone else.
    assert_eq!(states(&ada).await, []);
    let theirs = ada.send("POST", PATH, asking("X", &reading, json!("never")));
    let expected = refusal(422, "access_profile_id", "unknown_access_profile");
    assert_eq!(why(&theirs.await), expected);
}

#[sqlx::test(migrations = false)]
async fn whoever_leaves_loses_them_for_good(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (tenant_id, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let (bob, _) = bob(&ada, &["accounts.read", "api.create_key"]).await;
    let reading = profile(&bob, "Reading", &["accounts.read"]).await;
    let (program, _) = key(&bob, "Site web", &reading).await;

    // A new password changes nothing for it.
    let password = json!({ "current": "a long enough password", "new": "another long password" });
    bob.ok("PUT", "/auth/password", password).await;
    assert!(works(&program).await);

    let members = ada.ok("GET", "/users", Value::Null).await;
    let members = members.as_array().unwrap();
    let person = members.iter().find(|one| one["name"] == "bob").unwrap();
    let person = format!("/users/{}", id(person));
    assert_eq!(ada.status("DELETE", &person, Value::Null).await, 204);
    assert!(!works(&program).await);
    ada.ok("POST", &format!("{person}/restore"), Value::Null)
        .await;
    assert!(!works(&program).await);
    assert_eq!(states(&bob).await, [state("Site web", "cut")]);
    let cut = ada
        .ok("GET", &format!("{ALL}?state=cut"), Value::Null)
        .await;
    let cut = &cut["items"][0];
    assert_eq!(
        (&cut["owner"], &cut["cut_by"]),
        (&json!("bob"), &json!("Ada"))
    );
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM system.connection_keys")
        .fetch_one(&mut *as_tenant(&pool, tenant_id).await)
        .await
        .unwrap();
    assert_eq!(left, 0);
}

#[sqlx::test(migrations = false)]
async fn a_used_profile_is_replaced(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let (bob, _) = bob(&ada, &["accounts.write", "api.create_key"]).await;
    let reading = profile(&bob, "Reading", &["accounts.read"]).await;
    let (program, shown) = key(&bob, "Site web", &reading).await;
    let (_, gone) = key(&bob, "Gone", &reading).await;
    assert_eq!(bob.status("DELETE", &path(&gone), Value::Null).await, 204);
    let old = format!("{PROFILES}/{}", id(&reading));
    let answer = bob.send("DELETE", &old, Value::Null).await;
    assert_eq!(why(&answer), refusal(409, "-", "last_access_profile"));

    let writing = profile(&bob, "Writing", &["accounts.write"]).await;
    let others = profile(&ada, "Hers", &["accounts.read"]).await;
    let answer = bob.send("DELETE", &old, Value::Null).await;
    assert_eq!(why(&answer), refusal(422, "successor", "required"));
    for wrong in [&reading, &others] {
        let wrong = format!("{old}?successor={}", id(wrong));
        let answer = bob.send("DELETE", &wrong, Value::Null).await;
        let expected = refusal(422, "successor", "unknown_access_profile");
        assert_eq!(why(&answer), expected);
    }
    let replaced = format!("{old}?successor={}", id(&writing));
    assert_eq!(bob.status("DELETE", &replaced, Value::Null).await, 204);
    assert!(works(&program).await);
    let all = bob.ok("GET", PATH, Value::Null).await;
    assert_eq!(all[0]["access_profile"], Value::Null);
    assert_eq!(all[1]["access_profile"], "Writing");

    // Once nothing uses it, even the last one goes.
    assert_eq!(bob.status("DELETE", &path(&shown), Value::Null).await, 204);
    let last = format!("{PROFILES}/{}", id(&writing));
    assert_eq!(bob.status("DELETE", &last, Value::Null).await, 204);
}

#[sqlx::test(migrations = false)]
async fn the_history_tells_who_and_through_what(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let writing = profile(&ada, "Writing", &["accounts.write"]).await;
    let (_, shown) = key(&ada, "Site web", &writing).await;
    let by_her = ada.create("Hers", None).await;
    let by_it = ada.create("Its", None).await;
    // As if the program had made it.
    let made = format!(
        "ALTER TABLE kernel.events DISABLE TRIGGER USER;
         UPDATE kernel.events SET connection_id = '{}' WHERE entity_id = '{by_it}';
         ALTER TABLE kernel.events ENABLE TRIGGER USER",
        id(&shown)
    );
    let inside = inside(&pool, "Tenant").await;
    sqlx::raw_sql(sqlx::AssertSqlSafe(made))
        .execute(&inside)
        .await
        .unwrap();
    assert_eq!(ada.status("DELETE", &path(&shown), Value::Null).await, 204);
    for (account, connection) in [(by_her, Value::Null), (by_it.clone(), json!("Site web"))] {
        let history = format!("/accounts/{account}/history");
        let history = ada.ok("GET", &history, Value::Null).await;
        assert_eq!(history[0]["connection"], connection);
        assert!(history[0]["actor"].as_str().unwrap().starts_with("user:"));
        assert!(history[0]["actor_name"].is_string());
    }
    let events = ada.ok("GET", "/events", Value::Null).await;
    let text = events.to_string();
    for event in ["connection.created", "connection.cut"] {
        assert!(text.contains(event), "{event}");
    }
    let lists = [events.as_array(), events["events"].as_array()];
    let all = lists.into_iter().flatten().next().unwrap();
    let made = all
        .iter()
        .find(|one| one["object_id"] == json!(by_it))
        .unwrap();
    assert_eq!(made["connection"], "Site web");
}

#[sqlx::test(migrations = false)]
async fn a_key_in_an_address_is_refused(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let reading = profile(&ada, "Reading", &["accounts.read"]).await;
    let (program, _) = key(&ada, "Site web", &reading).await;
    let written = format!("{VIEWS}?key={}", program.token);
    let expected = refusal(422, "-", "key_in_address");
    assert_eq!(why(&program.get(&written).await), expected);
    // Nor does it replace the header.
    let bare = async |app: &Router| {
        let request = Request::get(format!("/api{written}")).body(Body::empty());
        let response = app.clone().oneshot(request.unwrap()).await.unwrap();
        response.status()
    };
    assert_eq!(bare(&app).await, 422);
}

#[sqlx::test(migrations = false)]
async fn it_opens_a_single_environment(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = company(&db).await;
    let claire = &norelia.client;
    let reading = profile(claire, "Reading", &["accounts.read"]).await;
    let (program, _) = key(claire, "Site web", &reading).await;
    norelia.link().await;
    norelia.give(json!([norelia.main]), 1).await;
    let copy = norelia.copy(norelia.input("Recette")).await;
    let other = auth::create_tenant(&db, "Third", None, Culture::DEFAULT).await;
    for elsewhere in [id(&copy).to_owned(), other.unwrap().id.to_string()] {
        let elsewhere = Client {
            app: program.app.clone(),
            token: program.token.clone(),
            tenant: Some(elsewhere),
        };
        let answer = elsewhere.get(VIEWS).await;
        assert_eq!(why(&answer), refusal(403, "-", "other_tenant_token"));
    }
    let copied = inside(&pool, "Recette").await;
    assert_eq!(count(&copied, "kernel.connections").await, 0);
}

#[sqlx::test(migrations = false)]
async fn going_back_to_a_backup_opens_nothing_again(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy) = prepared(&db).await;
    let claire = &norelia.client;
    let recette = norelia.within(&copy);
    let base = copy["version"]["number"].as_i64().unwrap();
    let reading = profile(claire, "Reading", &["accounts.read"]).await;
    let (cut, shown) = key(claire, "Cut", &reading).await;
    change(&pool, &recette).await;
    put(claire, &copy, base + 1).await;

    assert_eq!(
        claire.status("DELETE", &path(&shown), Value::Null).await,
        204
    );
    let (kept, _) = key(claire, "Kept", &reading).await;
    assert!(works(&kept).await);
    claire.ok("PUT", LIMIT, per_minute(json!(77))).await;
    let before = claire.ok("GET", PATH, Value::Null).await;
    let backups = claire.ok("GET", BACKUPS, Value::Null).await;
    go_back(claire, &backups[0]).await;
    assert_eq!(claire.ok("GET", PATH, Value::Null).await, before);
    assert!(works(&kept).await && !works(&cut).await);
    // Lowered while a program gets carried away, for instance.
    let limit = claire.ok("GET", LIMIT, Value::Null).await;
    assert_eq!(limit["calls_per_minute"], 77);
}

#[sqlx::test(migrations = false)]
async fn those_of_everyone_are_managed_with_a_right(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let empty = ada.ok("GET", ALL, Value::Null).await;
    assert_eq!(empty, json!({ "items": [], "total": 0, "has_any": false }));

    let allowed = ["accounts.write", "contacts.read", "api.create_key"];
    let (bob, role) = bob(&ada, &allowed).await;
    let manager = input("Manager", &["api.manage_connections"]);
    let manager = ada.ok("POST", "/roles", manager).await;
    let carol = join_as(&ada, "carol", &manager["id"]).await;
    let dan = input("Dan", &["accounts.read"]);
    let dan = ada.ok("POST", "/roles", dan).await;
    let dan = join_as(&ada, "dan", &dan["id"]).await;

    let wide = ["accounts.write", "contacts.read"];
    let wide = profile(&bob, "Wide", &wide).await;
    let hers = profile(&ada, "Hers", &["accounts.read"]).await;
    let (first, shown) = key(&bob, "Site web", &wide).await;
    let (second, other) = key(&bob, "Export", &wide).await;
    let (_, of_ada) = key(&ada, "100%", &hers).await;

    // Only with the right. Without it, those of the others do not exist.
    for client in [&bob, &dan] {
        let answer = client.get(ALL).await;
        assert_eq!(why(&answer), refusal(403, "-", "missing_permission"));
    }
    for method in ["GET", "DELETE"] {
        let status = dan.status(method, &path(&shown), Value::Null).await;
        assert_eq!(status, 404, "{method}");
    }
    assert!(works(&first).await);

    let found = async |query: &str| {
        let page = carol.ok("GET", &format!("{ALL}{query}"), Value::Null).await;
        assert_eq!(page["has_any"], true, "{query}");
        let items = page["items"].as_array().unwrap();
        let names = items.iter().map(|one| one["name"].as_str().unwrap());
        (names.collect::<Vec<_>>().join(" "), page["total"].clone())
    };
    for (query, names, total) in [
        ("", "100% Export Site web", 3),
        ("?search=%20BOB", "Export Site web", 2),
        ("?search=site", "Site web", 1),
        ("?search=%25", "100%", 1),
        ("?kind=agent", "", 0),
        ("?kind=key&state=active&limit=1&offset=1", "Export", 3),
        ("?state=cut", "", 0),
    ] {
        assert_eq!(
            found(query).await,
            (names.to_owned(), json!(total)),
            "{query}"
        );
    }
    for wrong in ["limit=0", "limit=201", "offset=-1", "search=%00"] {
        let wrong = format!("{ALL}?{wrong}");
        assert_eq!(
            carol.status("GET", &wrong, Value::Null).await,
            422,
            "{wrong}"
        );
    }

    // What it may do today: within what its owner may do, and only the records they see.
    let whole = json!(["accounts.read", "accounts.write", "contacts.read"]);
    let seen = carol.ok("GET", &path(&shown), Value::Null).await;
    let mut permissions = seen["permissions"].clone();
    permissions
        .as_array_mut()
        .unwrap()
        .sort_by_key(ToString::to_string);
    assert_eq!((&seen["owner"], permissions), (&json!("bob"), whole));
    assert!(!seen.to_string().contains(&first.token) && !seen.to_string().contains("hash"));
    let mut less = input("Bob", &["accounts.read", "api.create_key"]);
    less["scopes"] = json!({ "accounts.read": "own" });
    ada.ok("PUT", &role, less).await;
    let seen = carol.ok("GET", &path(&shown), Value::Null).await;
    assert_eq!(seen["permissions"], json!(["accounts.read"]));
    assert_eq!(seen["scopes"], json!({ "accounts.read": "own" }));

    // The state is that of its owner, not of who looks.
    allow(&ada, &role, &["accounts.read"]).await;
    assert_eq!(found("?state=suspended").await.1, 2);
    assert_eq!(found("?state=active").await.0, "100%");
    allow(&ada, &role, &allowed).await;

    // Cut off by someone else, then again: the first one stays who did it.
    for client in [&carol, &ada] {
        let status = client.status("DELETE", &path(&shown), Value::Null).await;
        assert_eq!(status, 204);
    }
    assert!(!works(&first).await && works(&second).await);
    let mine = bob.ok("GET", PATH, Value::Null).await;
    assert_eq!(mine[1]["cut_by"], "carol");
    assert_eq!(mine[0]["cut_by"], Value::Null);
    let seen = carol.ok("GET", &path(&shown), Value::Null).await;
    assert!(seen["cut_at"].is_string());
    assert_eq!(seen["permissions"], json!([]));
    let inside = inside(&pool, "Tenant").await;
    let told = "SELECT count(*) FROM kernel.events WHERE kind = 'connection.cut'";
    let told: i64 = sqlx::query_scalar(told).fetch_one(&inside).await.unwrap();
    assert_eq!(told, 1);

    // Even that of an administrator, and the right opens nothing else.
    assert_eq!(
        carol.status("DELETE", &path(&of_ada), Value::Null).await,
        204
    );
    let profile = format!("{PROFILES}/{}", id(&wide));
    for (method, path) in [("DELETE", profile.as_str()), ("GET", PROFILES)] {
        assert_eq!(carol.status(method, path, Value::Null).await, 403);
    }
    assert_eq!(found("?state=active").await.0, "Export");
    assert_eq!(bob.status("DELETE", &path(&other), Value::Null).await, 204);
}

#[sqlx::test(migrations = false)]
async fn one_that_calls_too_much_waits(pool: PgPool) {
    let db = db_of(&pool, &registry().with_calls(200)).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let (bob, _) = bob(&ada, &["accounts.write", "api.create_key"]).await;
    let manager = input("Manager", &["api.manage_connections"]);
    let manager = ada.ok("POST", "/roles", manager).await;
    let carol = join_as(&ada, "carol", &manager["id"]).await;
    let writing = profile(&bob, "Writing", &["accounts.write"]).await;
    let (site, shown) = key(&bob, "Site web", &writing).await;
    let (other, _) = key(&bob, "Export", &writing).await;

    // A limit for the tenant, under that of the program.
    let limit = carol.ok("GET", LIMIT, Value::Null).await;
    assert_eq!(limit, json!({ "calls_per_minute": 120, "most": 200 }));
    for method in ["GET", "PUT"] {
        let answer = bob.send(method, LIMIT, per_minute(json!(5))).await;
        assert_eq!(why(&answer), refusal(403, "-", "missing_permission"));
    }
    let big = json!(5_000_000_000_i64);
    for wrong in [Value::Null, json!(0), json!(-3), json!(201), big] {
        let answer = carol.send("PUT", LIMIT, per_minute(wrong.clone())).await;
        let refused = refusal(422, "calls_per_minute", "out_of_range");
        assert_eq!(why(&answer), refused, "{wrong}");
        assert_eq!(answer.1["error"]["max"], 200);
    }
    carol.ok("PUT", LIMIT, per_minute(json!(200))).await;
    let limit = carol.ok("PUT", LIMIT, per_minute(json!(2))).await;
    assert_eq!(limit, json!({ "calls_per_minute": 2, "most": 200 }));

    let inside = inside(&pool, "Tenant").await;
    assert!(works(&site).await && works(&site).await);
    let written = async || {
        let history = count(&inside, "kernel.tracking").await;
        (history, count(&inside, "kernel.events").await)
    };
    let before = written().await;
    for _ in 0..3 {
        let (status, answer) = site.get(ACCOUNTS).await;
        assert_eq!(status, 429);
        assert_eq!(answer["error"]["code"], "too_many_calls");
        let wait = answer["error"]["retry_after"].as_u64().unwrap();
        assert!((1..=60).contains(&wait), "{wait}");
    }
    let request = Request::get(format!("/api{VIEWS}"))
        .header("authorization", format!("Bearer {}", site.token))
        .body(Body::empty());
    let answer = app.clone().oneshot(request.unwrap()).await.unwrap();
    assert!(answer.headers().contains_key("retry-after"));

    // Nobody else waits, not even what the same person has.
    assert!(works(&other).await);
    for _ in 0..4 {
        bob.ok("GET", "/accounts", Value::Null).await;
    }

    // The first refusal is written at once, the others together a little later.
    let mut seen = Value::Null;
    for _ in 0..100 {
        seen = carol.ok("GET", &path(&shown), Value::Null).await;
        if seen["refused_today"] == 4 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    assert_eq!(seen["refused_today"], 4);
    assert!(seen["last_refused_at"].is_string());
    assert_eq!(
        (&seen["blocked"], &seen["state"]),
        (&json!(true), &json!("active"))
    );
    let all = carol.ok("GET", ALL, Value::Null).await;
    let blocked = all["items"].as_array().unwrap().iter();
    let blocked = blocked.map(|one| one["blocked"].as_bool().unwrap());
    assert_eq!(blocked.collect::<Vec<_>>(), [false, true]);
    assert_eq!(written().await, before);

    // Another day, nothing of it is left.
    sqlx::query("UPDATE kernel.connection_refusals SET day = day - 1, until = now()")
        .execute(&inside)
        .await
        .unwrap();
    let seen = carol.ok("GET", &path(&shown), Value::Null).await;
    assert_eq!(
        (&seen["refused_today"], &seen["blocked"]),
        (&json!(0), &json!(false))
    );
}
