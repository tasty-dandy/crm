//! What a person lets applications do for them, out of their own rights.

use crm_kernel::auth;
use crm_kernel::culture::Culture;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::backups::{BACKUPS, go_back, join_as, put};
use crate::common::{Client, app, client, db, inside};
use crate::copies::count;
use crate::modules::{refusal, why};
use crate::objects::{close, id, ready};
use crate::updates::{change, prepared};
use crate::users::tenant;

const PATH: &str = "/access-profiles";

pub fn input(name: &str, permissions: &[&str]) -> Value {
    json!({ "name": name, "permissions": permissions })
}

fn path(profile: &Value) -> String {
    format!("{PATH}/{}", id(profile))
}

async fn list(client: &Client) -> Value {
    client.ok("GET", PATH, Value::Null).await
}

/// Someone with a role of their own, and how to change what it allows.
pub async fn bob(admin: &Client, permissions: &[&str]) -> (Client, String) {
    let role = admin.ok("POST", "/roles", input("Bob", permissions)).await;
    let bob = join_as(admin, "bob", &role["id"]).await;
    (bob, format!("/roles/{}", id(&role)))
}

#[sqlx::test(migrations = false)]
async fn a_person_only_gives_their_own_rights(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let (bob, role) = bob(&ada, &["accounts.write"]).await;

    // A role opens it, and that of the members does not.
    for (method, path, body) in [
        ("GET", PATH.to_owned(), Value::Null),
        ("POST", PATH.to_owned(), input("Mine", &["accounts.read"])),
    ] {
        let answer = bob.send(method, &path, body).await;
        assert_eq!(why(&answer), refusal(403, "-", "missing_permission"));
    }
    let roles = ada.get("/roles").await.1;
    assert!(!roles[1]["permissions"].to_string().contains("api."));
    // Seeing the connections of everyone is another matter.
    let rights = ["accounts.write", "api.manage_connections"];
    ada.ok("PUT", &role, input("Bob", &rights)).await;
    assert_eq!(bob.status("GET", PATH, Value::Null).await, 403);
    for one in ["api.connect_agent", "api.create_key"] {
        ada.ok("PUT", &role, input("Bob", &["accounts.write", one]))
            .await;
        let expected = json!(["accounts.read", "accounts.write"]);
        assert_eq!(list(&bob).await["available"], expected);
    }

    for refused in [
        "contacts.read",
        "accounts.archive",
        "accounts.fly",
        "admin",
        "api.create_key",
        "api.connect_agent",
        "api.manage_connections",
    ] {
        let answer = bob.send("POST", PATH, input("Mine", &[refused])).await;
        let expected = refusal(422, "permissions", "unknown_permission");
        assert_eq!(why(&answer), expected, "{refused}");
    }
    let answer = bob.send("POST", PATH, input("Mine", &[])).await;
    assert_eq!(why(&answer), refusal(422, "permissions", "nothing_allowed"));
    let answer = bob.send("POST", PATH, input(" ", &["accounts.read"])).await;
    assert_eq!(why(&answer), refusal(422, "name", "required"));

    // What needs to see the records comes with it.
    let mine = bob
        .ok("POST", PATH, input("Mine", &["accounts.write"]))
        .await;
    let expected = json!(["accounts.read", "accounts.write"]);
    assert_eq!(mine["permissions"], expected);
    let taken = bob.send("POST", PATH, input("Mine", &["accounts.read"]));
    let expected = refusal(409, "name", "access_profile_name_taken");
    assert_eq!(why(&taken.await), expected);

    // An administrator has their own, with every right but the accesses themselves.
    let all = list(&ada).await;
    assert_eq!(all["profiles"], json!([]));
    assert!(all["available"].to_string().contains("schemas.write"));
    assert!(!all["available"].to_string().contains("api."));
    let answer = ada
        .send("POST", PATH, input("Mine", &["api.create_key"]))
        .await;
    assert_eq!(why(&answer).0, 422);
    ada.ok("POST", PATH, input("Mine", &["accounts.read"]))
        .await;
    // They reach no one else's.
    let less = input("Less", &["accounts.read"]);
    assert_eq!(ada.status("PUT", &path(&mine), less.clone()).await, 404);
    assert_eq!(ada.status("DELETE", &path(&mine), Value::Null).await, 404);

    let changed = bob.ok("PUT", &path(&mine), less).await;
    assert_eq!(changed["name"], "Less");
    assert_eq!(changed["permissions"], json!(["accounts.read"]));
    assert_eq!(bob.status("DELETE", &path(&mine), Value::Null).await, 204);
    assert_eq!(bob.status("DELETE", &path(&mine), Value::Null).await, 404);
    assert_eq!(list(&bob).await["profiles"], json!([]));

    // A program is nobody: it has no space of its own.
    let program = client(&db, &app, "Other").await;
    let answer = program.get(PATH).await;
    assert_eq!(why(&answer), refusal(403, "-", "accesses_for_people"));

    // Nothing of a tenant shows up in another one.
    let other = auth::create_tenant(&db, "Third", None, Culture::DEFAULT).await;
    let elsewhere = Client {
        tenant: Some(other.unwrap().id.to_string()),
        token: ada.token.clone(),
        app: app.clone(),
    };
    assert_eq!(elsewhere.status("GET", PATH, Value::Null).await, 403);

    // The journal tells who did what.
    let events = ada.ok("GET", "/events", Value::Null).await.to_string();
    for event in ["created", "updated", "deleted"] {
        let event = format!("access_profile.{event}");
        assert!(events.contains(&event), "{event}");
    }
}

#[sqlx::test(migrations = false)]
async fn a_lost_right_comes_back_and_a_new_one_waits(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let (bob, role) = bob(&ada, &["accounts.archive", "api.create_key"]).await;
    let rights = ["accounts.read", "accounts.archive"];
    let mine = bob.ok("POST", PATH, input("Mine", &rights)).await;
    assert_eq!(mine["gained"], json!([]));

    let less = ["accounts.read", "contacts.read", "api.create_key"];
    ada.ok("PUT", &role, input("Bob", &less)).await;
    let shown = list(&bob).await;
    assert_eq!(
        shown["available"],
        json!(["accounts.read", "contacts.read"])
    );
    let kept = json!(["accounts.archive", "accounts.read"]);
    assert_eq!(shown["profiles"][0]["permissions"], kept);
    assert_eq!(shown["profiles"][0]["gained"], json!(["contacts.read"]));

    // Saved again with it, then without: only what it had can stay.
    let saved = bob.ok("PUT", &path(&mine), input("Mine", &rights)).await;
    assert_eq!(saved["permissions"], kept);
    assert_eq!(saved["gained"], json!([]));
    let answer = bob.send("POST", PATH, input("Other", &rights)).await;
    assert_eq!(why(&answer).0, 422);
    let without = input("Mine", &["accounts.read"]);
    bob.ok("PUT", &path(&mine), without).await;
    let answer = bob.send("PUT", &path(&mine), input("Mine", &rights)).await;
    assert_eq!(why(&answer).0, 422);
}

#[sqlx::test(migrations = false)]
async fn they_are_neither_settings_nor_copied(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette) = ready(&db).await;
    let claire = &norelia.client;
    // The settings of a production that has a copy are locked.
    let role = claire
        .send("POST", "/roles", input("X", &["accounts.read"]))
        .await;
    assert_eq!(why(&role), refusal(409, "-", "settings_locked"));
    claire
        .ok("POST", PATH, input("Mine", &["accounts.read"]))
        .await;

    // Nor does an open batch hold them, and a new object gets its line, unchecked.
    let mine = input("Here", &["m_sales:deal.write"]);
    let mine = recette.ok("POST", PATH, mine).await;
    let expected = json!(["m_sales:deal.read", "m_sales:deal.write"]);
    assert_eq!(mine["permissions"], expected);
    close(&recette).await;

    let second = norelia.copy(norelia.input("Essai")).await;
    let essai = norelia.within(&second);
    assert_eq!(list(&essai).await["profiles"], json!([]));
    let copied = inside(&pool, "Essai").await;
    assert_eq!(count(&copied, "kernel.access_profiles").await, 0);
    assert_eq!(copy["open"], true);
}

#[sqlx::test(migrations = false)]
async fn going_back_to_a_backup_gives_nothing_back(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy) = prepared(&db).await;
    let claire = &norelia.client;
    let recette = norelia.within(&copy);
    let base = copy["version"]["number"].as_i64().unwrap();
    let rights = ["accounts.read", "contacts.read"];
    let wide = claire.ok("POST", PATH, input("Mine", &rights)).await;
    let gone = claire.ok("POST", PATH, input("Gone", &rights)).await;
    change(&pool, &recette).await;
    put(claire, &copy, base + 1).await;

    let narrow = input("Mine", &["accounts.read"]);
    claire.ok("PUT", &path(&wide), narrow).await;
    claire.ok("DELETE", &path(&gone), Value::Null).await;
    claire
        .ok("POST", PATH, input("New", &["contacts.read"]))
        .await;
    let before = list(claire).await["profiles"].clone();
    let backups = claire.ok("GET", BACKUPS, Value::Null).await;
    go_back(claire, &backups[0]).await;
    assert_eq!(list(claire).await["profiles"], before);
}
