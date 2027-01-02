//! Signing in, invitations, roles and permissions.

use axum::Router;
use crm_kernel::Db;
use crm_kernel::auth;
use crm_kernel::culture::Culture;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool};
use uuid::Uuid;

use crate::common::{Client, app, as_tenant, client, db, inside};

const PASSWORD: &str = "a long enough password";

/// Calls made before signing in.
fn anonymous(app: &Router) -> Client {
    Client {
        app: app.clone(),
        token: String::new(),
        tenant: None,
    }
}

pub async fn accept(app: &Router, token: &str, name: &str) -> (u16, Value) {
    let body = json!({ "token": token, "password": PASSWORD, "name": name });
    let (status, body) = anonymous(app).send("POST", "/auth/invitation", body).await;
    (status.as_u16(), body)
}

/// Signed in, without any tenant.
fn with(app: &Router, session: &Value) -> Client {
    Client {
        app: app.clone(),
        token: session["token"].as_str().unwrap().to_owned(),
        tenant: None,
    }
}

pub fn member(app: &Router, session: &Value, tenant: Uuid) -> Client {
    Client {
        app: app.clone(),
        token: session["token"].as_str().unwrap().to_owned(),
        tenant: Some(tenant.to_string()),
    }
}

/// A tenant and its first administrator.
pub async fn tenant(db: &Db, app: &Router, name: &str, email: &str) -> (Uuid, Client) {
    let id = auth::create_tenant(db, name, None, Culture::DEFAULT)
        .await
        .unwrap()
        .id;
    let token = auth::invite_administrator(db, id, email).await.unwrap();
    let (status, session) = accept(app, &token, "Ada").await;
    assert_eq!(status, 200, "{session}");
    (id, member(app, &session, id))
}

pub async fn invite(admin: &Client, email: &str, profile: &Value) -> String {
    let body = json!({ "email": email, "profile_id": profile["id"] });
    let invitation = admin.ok("POST", "/users/invitations", body).await;
    invitation["token"].as_str().unwrap().to_owned()
}

async fn login(app: &Router, email: &str, password: &str) -> (u16, Value) {
    let body = json!({ "email": email, "password": password });
    let (status, body) = anonymous(app).send("POST", "/auth/login", body).await;
    (status.as_u16(), body)
}

#[sqlx::test(migrations = false)]
async fn changes_carry_the_name_of_the_person(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (tenant_id, _) = tenant(&db, &app, "Tenant", "Ada@Example.com ").await;

    let (status, session) = login(&app, "ada@example.COM", PASSWORD).await;
    assert_eq!(status, 200);
    assert_eq!(session["user"]["name"], "Ada");
    assert_eq!(session["tenants"][0]["name"], "Tenant");
    assert_eq!(session["tenants"][0]["slug"], "tenant");

    let ada = member(&app, &session, tenant_id);
    let id = ada.create("ACME", None).await;
    let history = ada.get(&format!("/accounts/{id}/history")).await.1;
    assert_eq!(history[0]["actor_name"], "Ada");
    assert_eq!(
        history[0]["actor"],
        format!("user:{}", session["user"]["id"].as_str().unwrap())
    );

    assert_eq!(ada.status("POST", "/auth/logout", Value::Null).await, 204);
    assert_eq!(ada.status("GET", "/accounts", Value::Null).await, 401);
}

#[sqlx::test(migrations = false)]
async fn roles_limit_what_members_can_do(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (tenant_id, admin) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let id = admin.create("ACME", None).await;

    let unknown = json!({ "name": "Sales", "permissions": ["accounts.fly"] });
    assert_eq!(admin.status("POST", "/roles", unknown).await, 422);
    let reader = json!({ "name": "Reader", "permissions": ["accounts.read"] });
    let role = admin.ok("POST", "/roles", reader.clone()).await;
    assert_eq!(admin.status("POST", "/roles", reader).await, 409);
    let profile = json!({ "name": "Reader", "role_id": role["id"] });
    let profile = admin.ok("POST", "/profiles", profile).await;

    let token = invite(&admin, "bob@example.com", &profile).await;
    let bob = member(&app, &accept(&app, &token, "Bob").await.1, tenant_id);
    let account = json!({ "name": "New", "status": "prospect" });
    let path = format!("/accounts/{id}");
    assert_eq!(bob.status("GET", &path, Value::Null).await, 200);
    assert_eq!(bob.status("GET", "/users", Value::Null).await, 200);
    for (method, path, body) in [
        ("POST", "/accounts".to_owned(), account.clone()),
        ("POST", format!("{path}/archive"), Value::Null),
        ("PUT", "/schemas/tables/accounts".to_owned(), Value::Null),
        ("POST", "/schemas".to_owned(), json!({ "name": "x" })),
        (
            "POST",
            "/roles".to_owned(),
            json!({ "name": "x", "permissions": [] }),
        ),
        ("GET", "/users/invitations".to_owned(), Value::Null),
        (
            "POST",
            "/accounts/address-types".to_owned(),
            json!({ "labels": { "fr": "x" } }),
        ),
    ] {
        assert_eq!(
            bob.status(method, &path, body).await,
            403,
            "{method} {path}"
        );
    }

    // A change of role applies at once.
    let role_path = format!("/roles/{}", role["id"].as_str().unwrap());
    let writer = json!({ "name": "Sales", "permissions": ["accounts.read", "accounts.write"] });
    admin.ok("PUT", &role_path, writer).await;
    assert_eq!(bob.status("POST", "/accounts", account).await, 201);
    // Changing the accounts is not enough to change the types of address.
    let types = bob.ok("GET", "/accounts/address-types", Value::Null).await;
    let path = format!(
        "/accounts/address-types/{}",
        types[0]["id"].as_str().unwrap()
    );
    let label = json!({ "labels": { "fr": "x" } });
    assert_eq!(bob.status("PUT", &path, label).await, 403);
    let path = format!("{path}/archive");
    assert_eq!(bob.status("POST", &path, Value::Null).await, 403);

    // So does a removal.
    let users = admin.get("/users").await.1;
    let find = |name: &str| {
        let users = users.as_array().unwrap();
        users.iter().find(|u| u["name"] == name).unwrap().clone()
    };
    let bob_path = format!("/users/{}", find("Bob")["id"].as_str().unwrap());
    assert_eq!(admin.status("DELETE", &bob_path, Value::Null).await, 204);
    assert_eq!(bob.status("GET", "/accounts", Value::Null).await, 403);
    assert_eq!(bob.get("/auth/me").await.1["tenants"], json!([]));

    // The last administrator cannot be removed, nor demoted.
    let ada_path = format!("/users/{}", find("Ada")["id"].as_str().unwrap());
    assert_eq!(admin.status("DELETE", &ada_path, Value::Null).await, 409);
    let demoted = json!({ "profile_id": profile["id"] });
    assert_eq!(admin.status("PUT", &ada_path, demoted).await, 409);
    // The administrator role cannot be weakened.
    let admin_role = admin.get("/roles").await.1[0]["id"].clone();
    let admin_role = format!("/roles/{}", admin_role.as_str().unwrap());
    let weakened = json!({ "name": "x", "permissions": [] });
    assert_eq!(admin.status("PUT", &admin_role, weakened).await, 404);
}

#[sqlx::test(migrations = false)]
async fn one_person_works_with_several_tenants(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (first, ada) = tenant(&db, &app, "First", "ada@example.com").await;
    let (second, eve) = tenant(&db, &app, "Second", "eve@example.com").await;
    let id = ada.create("ACME", None).await;

    // Not a member yet: nothing is visible, whatever tenant is asked.
    let mut elsewhere = member(&app, &json!({ "token": ada.token }), second);
    assert_eq!(elsewhere.status("GET", "/accounts", Value::Null).await, 403);
    elsewhere.tenant = None;
    assert_eq!(elsewhere.status("GET", "/accounts", Value::Null).await, 422);

    let profile = eve.get("/profiles").await.1[0].clone();
    let token = invite(&eve, "ada@example.com", &profile).await;
    // The account exists: its own password is needed, not a new one.
    let wrong = json!({ "token": token, "password": "another long password", "name": "X" });
    let guest = anonymous(&app);
    assert_eq!(guest.status("POST", "/auth/invitation", wrong).await, 403);
    let (status, session) = accept(&app, &token, "ignored").await;
    assert_eq!(status, 200, "{session}");
    assert_eq!(session["user"]["name"], "Ada");
    assert_eq!(session["tenants"].as_array().unwrap().len(), 2);

    let in_second = member(&app, &session, second);
    assert_eq!(in_second.get("/accounts").await.1["total"], 0);
    let path = format!("/accounts/{id}");
    assert_eq!(in_second.status("GET", &path, Value::Null).await, 404);
    let in_first = member(&app, &session, first);
    assert_eq!(in_first.status("GET", &path, Value::Null).await, 200);

    // Members and roles of the other tenant stay out of reach.
    assert_eq!(ada.get("/users").await.1.as_array().unwrap().len(), 1);
    let eve_id = eve.get("/auth/me").await.1["user"]["id"].clone();
    let user_path = format!("/users/{}", eve_id.as_str().unwrap());
    let own = ada.get("/profiles").await.1[0]["id"].clone();
    let update = json!({ "profile_id": own });
    assert_eq!(ada.status("PUT", &user_path, update).await, 404);
    assert_eq!(ada.status("DELETE", &user_path, Value::Null).await, 404);
    let restore = format!("{user_path}/restore");
    assert_eq!(ada.status("POST", &restore, Value::Null).await, 404);
    let foreign = json!({ "email": "x@example.com", "profile_id": profile["id"] });
    assert_eq!(ada.status("POST", "/users/invitations", foreign).await, 422);

    // An API token belongs to a single tenant.
    let mut software = client(&db, &app, "Third").await;
    software.tenant = Some(first.to_string());
    assert_eq!(software.status("GET", "/accounts", Value::Null).await, 403);
}

#[sqlx::test(migrations = false)]
async fn invitations_work_once(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (tenant_id, admin) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let profile = admin.get("/profiles").await.1[0].clone();

    let token = invite(&admin, "bob@example.com", &profile).await;
    let twice = json!({ "email": " Bob@example.com", "profile_id": profile["id"] });
    let (status, refused) = admin.send("POST", "/users/invitations", twice).await;
    assert_eq!(status, 409);
    assert_eq!(refused["error"]["reason"], "already_invited");
    assert_eq!(refused["error"]["field"], "email");
    // Whoever installed the CRM can always make another one.
    let second_link = auth::invite_administrator(&db, tenant_id, "bob@example.com")
        .await
        .unwrap();
    let short = json!({ "token": token, "password": "short", "name": "Bob" });
    let guest = anonymous(&app);
    assert_eq!(guest.status("POST", "/auth/invitation", short).await, 422);
    assert_eq!(accept(&app, &token, "Bob").await.0, 200);
    assert_eq!(accept(&app, &token, "Bob").await.0, 422);
    // Another link for an active member changes nothing.
    assert_eq!(accept(&app, &second_link, "Bob").await.0, 409);
    let again = json!({ "email": "bob@example.com", "profile_id": profile["id"] });
    assert_eq!(admin.status("POST", "/users/invitations", again).await, 409);

    let token = invite(&admin, "cid@example.com", &profile).await;
    let pending = admin.get("/users/invitations").await.1;
    let pending = pending.as_array().unwrap();
    let cid = pending.iter().find(|i| i["email"] == "cid@example.com");
    assert!(cid.unwrap().get("token_hash").is_none());
    let path = format!(
        "/users/invitations/{}",
        cid.unwrap()["id"].as_str().unwrap()
    );
    assert_eq!(admin.status("DELETE", &path, Value::Null).await, 204);
    assert_eq!(accept(&app, &token, "Cid").await.0, 422);
}

#[sqlx::test(migrations = false)]
async fn passwords_can_be_changed_but_not_guessed(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let other = login(&app, "ada@example.com", PASSWORD).await.1;

    let new = "an even longer password";
    let wrong = json!({ "current": "not my password", "new": new });
    assert_eq!(ada.status("PUT", "/auth/password", wrong).await, 403);
    let change = json!({ "current": PASSWORD, "new": new });
    assert_eq!(ada.status("PUT", "/auth/password", change).await, 204);
    // The other sessions are closed.
    let mut other_client = anonymous(&app);
    other_client.token = other["token"].as_str().unwrap().to_owned();
    assert_eq!(
        other_client.status("GET", "/auth/me", Value::Null).await,
        401
    );
    assert_eq!(ada.status("GET", "/auth/me", Value::Null).await, 200);
    assert_eq!(login(&app, "ada@example.com", PASSWORD).await.0, 403);

    let reset = auth::reset_password(&db, "ada@example.com").await.unwrap();
    assert_eq!(ada.status("GET", "/auth/me", Value::Null).await, 401);
    assert_eq!(login(&app, "ada@example.com", &reset).await.0, 200);

    // Known or not, an address gives the same answers.
    let known = login(&app, "ada@example.com", "wrong").await;
    assert_eq!(login(&app, "nobody@example.com", "wrong").await, known);
    for _ in 0..9 {
        assert_eq!(login(&app, "ada@example.com", "wrong").await.0, 403);
    }
    assert_eq!(login(&app, "ada@example.com", &reset).await.0, 429);
}

#[sqlx::test(migrations = false)]
async fn records_have_a_member_in_charge(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, admin) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let (_, stranger) = tenant(&db, &app, "Other", "eve@example.com").await;
    let profile = admin.get("/profiles").await.1[0].clone();
    let token = invite(&admin, "bob@example.com", &profile).await;
    let bob = accept(&app, &token, "Bob").await.1["user"]["id"].clone();
    let eve = stranger.get("/auth/me").await.1["user"]["id"].clone();

    let account =
        |user: &Value| json!({ "name": "ACME", "status": "customer", "assigned_user_id": user });
    assert_eq!(admin.status("POST", "/accounts", account(&eve)).await, 422);
    let created = admin.ok("POST", "/accounts", account(&bob)).await;
    assert_eq!(created["assigned_user_id"], bob);
    admin.create("Nobody's", None).await;
    let contact =
        |user: &Value| json!({ "contact": { "last_name": "Diallo", "assigned_user_id": user } });
    let (status, body) = admin.send("POST", "/contacts", contact(&eve)).await;
    assert_eq!(status, 422);
    assert_eq!(body["error"]["field"], "assigned_user_id");
    let person = admin.ok("POST", "/contacts", contact(&bob)).await;
    assert_eq!(person["assigned_user_id"], bob);
    admin.ok("POST", "/contacts", contact(&bob)).await;
    let nobody = admin.ok("POST", "/contacts", contact(&Value::Null)).await;
    assert_eq!(nobody["assigned_user_id"], Value::Null);
    for (kind, total) in [("accounts", 1), ("contacts", 2)] {
        let filter = format!("/{kind}?assigned_user_id={}", bob.as_str().unwrap());
        assert_eq!(admin.get(&filter).await.1["total"], total, "{kind}");
    }

    // Bob leaves: what they were in charge of goes to someone else.
    let path = format!("/accounts/{}", created["id"].as_str().unwrap());
    let bob_path = format!("/users/{}", bob.as_str().unwrap());
    let assigned = format!("{bob_path}/assigned");
    assert_eq!(
        admin.get(&assigned).await.1,
        json!([{ "object": "account", "count": 1, "field": null }, { "object": "contact", "count": 2, "field": null }])
    );
    let leave = |successor: &Value| format!("{bob_path}?successor={}", successor.as_str().unwrap());
    for refused in [&eve, &bob] {
        let (status, body) = admin.send("DELETE", &leave(refused), Value::Null).await;
        assert_eq!(status, 422);
        assert_eq!(body["error"]["reason"], "unknown_member");
    }
    let person = format!("/contacts/{}", person["id"].as_str().unwrap());
    assert_eq!(admin.get(&path).await.1["version"], 1);
    assert_eq!(admin.get(&person).await.1["version"], 1);
    let ada = admin.get("/auth/me").await.1["user"]["id"].clone();
    assert_eq!(admin.status("DELETE", &leave(&ada), Value::Null).await, 204);
    let kept = admin.get(&path).await.1;
    assert_eq!(kept["assigned_user_id"], ada);
    assert_eq!(kept["version"], 2);
    let history = admin.get(&format!("{path}/history")).await.1;
    assert_eq!(history[0]["kind"], "account.updated");
    assert_eq!(history[0]["actor_name"], "Ada");
    let kept = admin.get(&person).await.1;
    assert_eq!(kept["assigned_user_id"], ada);
    assert_eq!(kept["version"], 2);
    let history = admin.get(&format!("{person}/history")).await.1;
    assert_eq!(history[0]["kind"], "contact.updated");
    // Neither the account nor the other contact, changed at the same time.
    assert_eq!(history[0]["changes"].as_array().unwrap().len(), 1);
    let change = &history[0]["changes"][0];
    assert_eq!(change["before"]["assigned_user_id"], bob);
    assert_eq!(change["after"]["assigned_user_id"], ada);
    assert_eq!(admin.get(&assigned).await.1, json!([]));
    assert_eq!(admin.status("POST", "/accounts", account(&bob)).await, 422);
    assert_eq!(admin.status("POST", "/contacts", contact(&bob)).await, 422);

    // Back with the same profile, but not with the accounts.
    let back = admin
        .ok("POST", &format!("{bob_path}/restore"), Value::Null)
        .await;
    assert_eq!(back["active"], true);
    assert_eq!(back["profile_id"], profile["id"]);
    assert_eq!(admin.get(&assigned).await.1, json!([]));
    admin.ok("POST", "/accounts", account(&bob)).await;
    let person = admin.ok("POST", "/contacts", contact(&bob)).await;
    // Nobody has to take over.
    assert_eq!(admin.status("DELETE", &bob_path, Value::Null).await, 204);
    let alone = admin.get("/accounts?q=ACME").await.1;
    let mut owners = alone["items"].as_array().unwrap().iter();
    assert!(owners.any(|a| a["assigned_user_id"].is_null()));
    let person = format!("/contacts/{}", person["id"].as_str().unwrap());
    let person = admin.get(&person).await.1;
    assert_eq!(person["assigned_user_id"], Value::Null);
}

#[sqlx::test(migrations = false)]
async fn every_tenant_has_a_role_for_its_members(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (tenant_id, admin) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let roles = admin.get("/roles").await.1;
    let role = &roles[1];
    assert_eq!(role["name"], "Membre");
    assert_eq!(role["is_default"], true);
    assert_eq!(role["is_admin"], false);

    // And a profile that gives it.
    let profiles = admin.get("/profiles").await.1;
    let profile = &profiles[1];
    assert_eq!(profile["builtin"], "default");
    assert_eq!(profile["role_id"], role["id"]);
    let path = format!("/profiles/{}", profile["id"].as_str().unwrap());
    let changed = json!({ "name": "x", "role_id": roles[0]["id"] });
    assert_eq!(admin.status("PUT", &path, changed).await, 404);
    assert_eq!(admin.status("DELETE", &path, Value::Null).await, 404);

    let token = invite(&admin, "bob@example.com", profile).await;
    let bob = member(&app, &accept(&app, &token, "Bob").await.1, tenant_id);
    // On all the records, but no setting.
    let id = bob.create("ACME", None).await;
    bob.ok("POST", &format!("/accounts/{id}/archive"), Value::Null)
        .await;
    let contact = json!({ "contact": { "last_name": "Morvan" } });
    assert_eq!(bob.status("POST", "/contacts", contact).await, 201);
    let settings = json!({ "name": "x", "slug": "x" });
    assert_eq!(bob.status("PUT", "/tenant", settings).await, 403);
    let schemas = "/schemas/tables/accounts";
    assert_eq!(bob.status("PUT", schemas, Value::Null).await, 403);
    let ada = admin.get("/auth/me").await.1["user"]["id"].clone();
    let path = format!("/users/{}", ada.as_str().unwrap());
    assert_eq!(bob.status("DELETE", &path, Value::Null).await, 403);
    let assigned = format!("{path}/assigned");
    assert_eq!(bob.status("GET", &assigned, Value::Null).await, 403);

    // The CRM looks after it: new modules complete it.
    let path = format!("/roles/{}", role["id"].as_str().unwrap());
    let changed = json!({ "name": "x", "permissions": [] });
    assert_eq!(admin.status("PUT", &path, changed).await, 404);
}

#[sqlx::test(migrations = false)]
async fn a_role_is_deleted_for_another_one(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (tenant_id, admin) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let grants = admin.ok("GET", "/permissions", Value::Null).await;
    let archive = json!({ "name": "accounts.archive", "needs": "accounts.read", "scoped": false, "part": null });
    assert!(grants.as_array().unwrap().contains(&archive));
    let read = json!({ "name": "accounts.read", "needs": null, "scoped": true, "part": null });
    assert!(grants.as_array().unwrap().contains(&read));
    assert!(grants.as_array().unwrap().contains(
        &json!({ "name": "schemas.write", "needs": null, "scoped": false, "part": null })
    ));

    // What needs to see the records comes with it.
    let role = json!({ "name": "Sales", "permissions": ["accounts.write"] });
    let role = admin.ok("POST", "/roles", role).await;
    let expected = json!(["accounts.read", "accounts.write"]);
    assert_eq!(role["permissions"], expected);
    let path = format!("/roles/{}", role["id"].as_str().unwrap());
    let archivist = json!({ "name": "Sales", "permissions": ["contacts.archive"] });
    let changed = admin.ok("PUT", &path, archivist).await;
    let expected = json!(["contacts.archive", "contacts.read"]);
    assert_eq!(changed["permissions"], expected);

    // A profile gives it, and someone has that profile.
    let profile = json!({ "name": "Seller", "role_id": role["id"] });
    let profile = admin.ok("POST", "/profiles", profile).await;
    let token = invite(&admin, "bob@example.com", &profile).await;
    let bob = member(&app, &accept(&app, &token, "Bob").await.1, tenant_id);
    let account = json!({ "name": "ACME", "status": "prospect" });
    let answer = bob.status("POST", "/accounts", account).await;
    assert_eq!(answer, 403);

    assert_eq!(bob.status("DELETE", &path, Value::Null).await, 403);
    let (status, refused) = admin.send("DELETE", &path, Value::Null).await;
    assert_eq!(status, 422);
    assert_eq!(refused["error"]["field"], "successor", "{refused}");
    let roles = admin.get("/roles").await.1;
    let default = roles[1]["id"].as_str().unwrap();
    for wrong in [role["id"].as_str().unwrap(), &Uuid::now_v7().to_string()] {
        let to_wrong = format!("{path}?successor={wrong}");
        assert_eq!(admin.status("DELETE", &to_wrong, Value::Null).await, 422);
    }
    let to_default = format!("{path}?successor={default}");
    let deleted = admin.status("DELETE", &to_default, Value::Null).await;
    assert_eq!(deleted, 204);
    let again = admin.status("DELETE", &to_default, Value::Null).await;
    assert_eq!(again, 404);
    let profiles = admin.get("/profiles").await.1;
    assert_eq!(profiles[2]["name"], "Seller");
    assert_eq!(profiles[2]["role_id"], roles[1]["id"]);
    bob.create("ACME", None).await;

    // Nothing gives this one, and those of the CRM stay.
    let unused = json!({ "name": "Sales", "permissions": [] });
    let unused = admin.ok("POST", "/roles", unused).await;
    let unused = format!("/roles/{}", unused["id"].as_str().unwrap());
    assert_eq!(admin.status("DELETE", &unused, Value::Null).await, 204);
    for kept in [&roles[0], &roles[1]] {
        let kept = format!("/roles/{}", kept["id"].as_str().unwrap());
        assert_eq!(admin.status("DELETE", &kept, Value::Null).await, 404);
    }
}

#[sqlx::test(migrations = false)]
async fn a_profile_puts_people_in_a_team(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (tenant_id, admin) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let role = admin.get("/roles").await.1[1]["id"].clone();
    let north = admin
        .ok("POST", "/teams", json!({ "name": " North " }))
        .await;
    assert_eq!(north["name"], "North");
    let (status, refused) = admin
        .send("POST", "/teams", json!({ "name": "North" }))
        .await;
    assert_eq!(status, 409);
    assert_eq!(refused["error"]["reason"], "team_name_taken");
    assert_eq!(refused["error"]["field"], "name");

    let input = |team: Value| json!({ "name": "Sales", "role_id": role, "team_id": team });
    let nowhere = input(json!(Uuid::now_v7()));
    let (status, refused) = admin.send("POST", "/profiles", nowhere).await;
    assert_eq!(status, 422);
    assert_eq!(refused["error"]["reason"], "unknown_team");
    assert_eq!(refused["error"]["field"], "team_id");
    let sales = admin
        .ok("POST", "/profiles", input(north["id"].clone()))
        .await;
    assert_eq!(sales["team_id"], north["id"]);
    let profile = format!("/profiles/{}", sales["id"].as_str().unwrap());
    let alone = admin.ok("PUT", &profile, input(Value::Null)).await;
    assert_eq!(alone["team_id"], Value::Null);
    admin.ok("PUT", &profile, input(north["id"].clone())).await;

    let token = invite(&admin, "bob@example.com", &sales).await;
    let bob = member(&app, &accept(&app, &token, "Bob").await.1, tenant_id);
    let team = format!("/teams/{}", north["id"].as_str().unwrap());
    let south = json!({ "name": "South" });
    assert_eq!(bob.get("/teams").await.1, json!([north]));
    assert_eq!(bob.status("POST", "/teams", south.clone()).await, 403);
    assert_eq!(bob.status("PUT", &team, south.clone()).await, 403);
    assert_eq!(bob.status("DELETE", &team, Value::Null).await, 403);
    assert_eq!(admin.ok("PUT", &team, south.clone()).await["name"], "South");

    // Its profiles stay, in no team.
    assert_eq!(admin.status("DELETE", &team, Value::Null).await, 204);
    assert_eq!(admin.status("DELETE", &team, Value::Null).await, 404);
    assert_eq!(admin.status("PUT", &team, south).await, 404);
    let profiles = admin.get("/profiles").await.1;
    assert_eq!(profiles[2]["id"], sales["id"]);
    assert_eq!(profiles[2]["team_id"], Value::Null);
    assert_eq!(admin.get("/teams").await.1, json!([]));
}

#[sqlx::test(migrations = false)]
async fn a_profile_gives_its_role_at_once(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (tenant_id, admin) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let roles = admin.get("/roles").await.1;
    let reader = json!({ "name": "Reader", "permissions": ["accounts.read"] });
    let reader = admin.ok("POST", "/roles", reader).await;
    let input = |name: &str, role: &Value| json!({ "name": name, "role_id": role["id"] });
    let profile = admin
        .ok("POST", "/profiles", input("Office", &reader))
        .await;
    assert_eq!(profile["builtin"], Value::Null);
    let path = format!("/profiles/{}", profile["id"].as_str().unwrap());

    let nowhere = json!({ "name": "x", "role_id": Uuid::now_v7() });
    let (status, refused) = admin.send("POST", "/profiles", nowhere).await;
    assert_eq!(status, 422);
    assert_eq!(refused["error"]["reason"], "unknown_role");
    let (status, refused) = admin
        .send("POST", "/profiles", input("Office", &reader))
        .await;
    assert_eq!(status, 409);
    assert_eq!(refused["error"]["reason"], "profile_name_taken");
    assert_eq!(refused["error"]["field"], "name");

    let token = invite(&admin, "bob@example.com", &profile).await;
    let bob = member(&app, &accept(&app, &token, "Bob").await.1, tenant_id);
    let account = json!({ "name": "ACME", "status": "prospect" });
    let refused = bob.status("POST", "/accounts", account).await;
    assert_eq!(refused, 403);
    assert_eq!(bob.status("GET", "/profiles", Value::Null).await, 200);
    let stronger = input("Office", &roles[0]);
    let refused = bob.status("PUT", &path, stronger.clone()).await;
    assert_eq!(refused, 403);
    admin.ok("PUT", &path, stronger).await;
    bob.create("ACME", None).await;
    assert_eq!(
        bob.status("GET", &path_of_ada(&bob).await, Value::Null)
            .await,
        200
    );

    // Bob is the only one left who administers, through that profile.
    let ada = path_of_ada(&bob).await.replace("/assigned", "");
    let profiles = admin.get("/profiles").await.1;
    let weaker = json!({ "profile_id": profiles[1]["id"] });
    bob.ok("PUT", &ada, weaker).await;
    let (status, refused) = bob.send("PUT", &path, input("Office", &reader)).await;
    assert_eq!(status, 409);
    assert_eq!(refused["error"]["reason"], "last_administrator");
    let to_default = format!("{path}?successor={}", profiles[1]["id"].as_str().unwrap());
    assert_eq!(bob.status("DELETE", &to_default, Value::Null).await, 409);
    let to_admin = format!("{path}?successor={}", profiles[0]["id"].as_str().unwrap());
    assert_eq!(bob.status("DELETE", &to_admin, Value::Null).await, 204);
}

/// What only an administrator may read.
async fn path_of_ada(client: &Client) -> String {
    let users = client.get("/users").await.1;
    let mut users = users.as_array().unwrap().iter();
    let ada = users.find(|user| user["name"] == "Ada").unwrap();
    format!("/users/{}/assigned", ada["id"].as_str().unwrap())
}

#[sqlx::test(migrations = false)]
async fn a_profile_is_deleted_for_another_one(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (tenant_id, admin) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let profile = admin.profile("Sales", &["contacts.read"]).await;
    let path = format!("/profiles/{}", profile["id"].as_str().unwrap());

    // Someone who has it, someone who had left with it, and an invitation.
    let token = invite(&admin, "bob@example.com", &profile).await;
    let bob = member(&app, &accept(&app, &token, "Bob").await.1, tenant_id);
    let token = invite(&admin, "eve@example.com", &profile).await;
    let (_, eve) = accept(&app, &token, "Eve").await;
    let eve = format!("/users/{}", eve["user"]["id"].as_str().unwrap());
    assert_eq!(admin.status("DELETE", &eve, Value::Null).await, 204);
    let waiting = invite(&admin, "paul@example.com", &profile).await;

    assert_eq!(bob.status("DELETE", &path, Value::Null).await, 403);
    let (status, refused) = admin.send("DELETE", &path, Value::Null).await;
    assert_eq!(status, 422);
    assert_eq!(refused["error"]["field"], "successor", "{refused}");
    let profiles = admin.get("/profiles").await.1;
    let default = profiles[1]["id"].as_str().unwrap();
    for wrong in [profile["id"].as_str().unwrap(), &Uuid::now_v7().to_string()] {
        let to_wrong = format!("{path}?successor={wrong}");
        assert_eq!(admin.status("DELETE", &to_wrong, Value::Null).await, 422);
    }
    let to_default = format!("{path}?successor={default}");
    let deleted = admin.status("DELETE", &to_default, Value::Null).await;
    assert_eq!(deleted, 204);
    let again = admin.status("DELETE", &to_default, Value::Null).await;
    assert_eq!(again, 404);

    let users = admin.get("/users").await.1;
    for user in users.as_array().unwrap() {
        let has_default = user["profile_id"] == default;
        assert_eq!(has_default, user["name"] != "Ada", "{user}");
    }
    bob.create("ACME", None).await;
    let (status, session) = accept(&app, &waiting, "Paul").await;
    assert_eq!(status, 200, "{session}");
    let paul = member(&app, &session, tenant_id);
    paul.create("Brasserie", None).await;

    // Nobody has this one.
    let unused = admin.profile("Unused", &[]).await;
    let unused = format!("/profiles/{}", unused["id"].as_str().unwrap());
    assert_eq!(admin.status("DELETE", &unused, Value::Null).await, 204);

    // Nothing keeps the profile that is gone.
    let left: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM system.invitations
         WHERE profile_id = $1 AND accepted_at IS NULL AND revoked_at IS NULL",
    )
    .bind(Uuid::parse_str(profile["id"].as_str().unwrap()).unwrap())
    .fetch_one(&mut *as_tenant(&pool, tenant_id).await)
    .await
    .unwrap();
    assert_eq!(left, 0);
}

/// Whichever comes first, the invitation gets a profile that exists.
#[sqlx::test(migrations = false)]
async fn a_profile_is_not_given_while_it_is_deleted(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (tenant_id, admin) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let default = admin.get("/profiles").await.1[1]["id"].clone();
    for turn in 0..8 {
        let profile = admin.profile(&format!("Profile {turn}"), &[]).await;
        let first = invite(&admin, &format!("a{turn}@example.com"), &profile).await;
        let path = format!(
            "/profiles/{}?successor={}",
            profile["id"].as_str().unwrap(),
            default.as_str().unwrap()
        );
        let email = format!("b{turn}@example.com");
        let body = json!({ "email": email, "profile_id": profile["id"] });
        let (deleted, (joined, session), (invited, invitation)) = tokio::join!(
            admin.status("DELETE", &path, Value::Null),
            accept(&app, &first, "Bob"),
            admin.send("POST", "/users/invitations", body),
        );
        assert_eq!(deleted, 204);
        assert_eq!(joined, 200, "{session}");
        let bob = member(&app, &session, tenant_id);
        bob.create("ACME", None).await;
        if invited == 201 {
            let token = invitation["token"].as_str().unwrap();
            let (status, session) = accept(&app, token, "Eve").await;
            assert_eq!(status, 200, "{session}");
        } else {
            assert_eq!(invited, 422, "{invitation}");
        }
    }
}

#[sqlx::test(migrations = false)]
async fn changes_of_access_are_tracked(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (tenant_id, _) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    auth::create_token(&db, tenant_id, "test").await.unwrap();
    let inside = inside(&pool, "Tenant").await;
    for (database, schema, expected) in [
        (
            &pool,
            "system",
            &["accesses", "api_tokens", "invitations", "tenants"][..],
        ),
        (
            &inside,
            "kernel",
            &["members", "profiles", "roles", "settings"],
        ),
    ] {
        let tables: Vec<String> = sqlx::query_scalar(AssertSqlSafe(format!(
            "SELECT DISTINCT split_part(table_name, '.', 2) AS name FROM {schema}.tracking
             WHERE table_name LIKE '{schema}.%' ORDER BY name"
        )))
        .fetch_all(&mut *as_tenant(database, tenant_id).await)
        .await
        .unwrap();
        assert_eq!(tables, expected);
    }
}

#[sqlx::test(migrations = false)]
async fn each_tenant_has_its_own_address(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let create = async |name, slug| auth::create_tenant(&db, name, slug, Culture::DEFAULT).await;
    let slug = async |name| create(name, None).await.unwrap().slug;

    assert_eq!(slug("Café Œuvre & Fils").await, "cafe-oeuvre-fils");
    assert_eq!(slug("Cafe oeuvre fils").await, "cafe-oeuvre-fils-2");
    assert_eq!(slug("API").await, "api-2");
    assert_eq!(slug("株式会社").await, "entreprise");
    let long = "long ".repeat(20);
    assert_eq!(slug(&long).await.len(), 32);

    let norelia = create("Norélia SAS", Some("norelia")).await.unwrap();
    for refused in ["norelia", "api", "Norelia", "no relia", "-a", "a", ""] {
        assert!(create("Autre", Some(refused)).await.is_err(), "{refused}");
    }

    let guest = anonymous(&app);
    let page = guest.ok("GET", "/auth/tenants/Norelia", Value::Null).await;
    assert_eq!(
        page,
        json!({ "id": norelia.id, "name": "Norélia SAS", "slug": "norelia", "providers": [], "by_email": false, "only_provider": null, "production": null })
    );

    auth::set_slug(&db, norelia.id, "norelia-france")
        .await
        .unwrap();
    assert!(auth::set_slug(&db, norelia.id, "api-2").await.is_err());
    assert_eq!(guest.get("/auth/tenants/unknown").await.0, 404);
    // The former address leads to the new one.
    for slug in ["norelia", "norelia-france"] {
        let page = guest.get(&format!("/auth/tenants/{slug}")).await.1;
        assert_eq!(page["slug"], "norelia-france");
    }
}

#[sqlx::test(migrations = false)]
async fn screens_know_what_the_person_may_do(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, admin) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let (_, other) = tenant(&db, &app, "Other", "eve@example.com").await;
    let profile = admin.profile("Lecture", &["accounts.read"]).await;
    let token = invite(&admin, "bob@example.com", &profile).await;

    let preview = |token: &str| json!({ "token": token });
    let previews = "/auth/invitation/preview";
    let seen = anonymous(&app).ok("POST", previews, preview(&token)).await;
    assert_eq!(seen["tenant"]["name"], "Tenant");
    assert_eq!(seen["profile_name"], "Lecture");
    assert_eq!(seen["email"], "bob@example.com");
    assert_eq!(seen["profile_builtin"], Value::Null);
    assert_eq!(seen["has_account"], false);
    let guess = preview("inv_unknown");
    assert_eq!(anonymous(&app).status("POST", previews, guess).await, 422);

    let (_, session) = accept(&app, &token, "Bob").await;
    let tenant = session["tenants"][0]["id"].as_str().unwrap();
    let bob = with(&app, &session);
    let path = format!("/auth/access/{tenant}");
    let access = bob.ok("GET", &path, Value::Null).await;
    assert_eq!(access["name"], "Tenant");
    assert_eq!(access["cultures"], json!(["fr-FR"]));
    assert_eq!(access["profile_name"], "Lecture");
    assert_eq!(access["is_admin"], false);
    assert_eq!(access["permissions"], json!(["accounts.read"]));

    // Several tenants, each with its own profile.
    let profiles = other.ok("GET", "/profiles", Value::Null).await;
    let token = invite(&other, "bob@example.com", &profiles[0]).await;
    let seen = anonymous(&app).ok("POST", previews, preview(&token)).await;
    assert_eq!(seen["has_account"], true);
    let (status, session) = accept(&app, &token, "Bob").await;
    assert_eq!(status, 200, "{session}");
    let bob = with(&app, &session);
    let mut admins = Vec::new();
    for tenant in session["tenants"].as_array().unwrap() {
        let path = format!("/auth/access/{}", tenant["id"].as_str().unwrap());
        let access = bob.ok("GET", &path, Value::Null).await;
        admins.push((access["name"].clone(), access["is_admin"].clone()));
    }
    assert_eq!(json!(admins), json!([["Other", true], ["Tenant", false]]));
}

/// Names of the records of a page, whose total must be right.
async fn names(client: &Client, path: &str, key: &str) -> Vec<String> {
    let page = client.ok("GET", path, Value::Null).await;
    let items = page["items"].as_array().unwrap();
    assert_eq!(page["total"], items.len());
    let names = items.iter().map(|item| item[key].as_str().unwrap());
    names.map(str::to_owned).collect()
}

#[sqlx::test(migrations = false)]
async fn a_role_limits_the_records_seen(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (tenant_id, admin) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let all = ["read", "write", "archive"];
    let permissions: Vec<String> = ["accounts", "contacts"]
        .iter()
        .flat_map(|module| all.map(|action| format!("{module}.{action}")))
        .collect();
    let role =
        |scopes: Value| json!({ "name": "Sales", "permissions": permissions, "scopes": scopes });

    // Only what has someone in charge can be limited.
    let refused = role(json!({ "schemas.write": "own" }));
    let (status, refused) = admin.send("POST", "/roles", refused).await;
    assert_eq!(status, 422);
    assert_eq!(refused["error"]["field"], "scopes");
    let wrong = role(json!({ "accounts.read": "all" }));
    assert_eq!(admin.status("POST", "/roles", wrong).await, 422);
    // It says nothing without the permission itself.
    let useless = json!({ "name": "x", "permissions": [], "scopes": { "accounts.read": "own" } });
    let useless = admin.ok("POST", "/roles", useless).await;
    assert_eq!(useless["scopes"], json!({}));

    let team = json!({ "accounts.read": "team", "contacts.read": "team" });
    let sales = admin.ok("POST", "/roles", role(team.clone())).await;
    assert_eq!(sales["scopes"], team);
    let mut profiles = Vec::new();
    for name in ["North", "South"] {
        let team = admin.ok("POST", "/teams", json!({ "name": name })).await;
        let input = json!({ "name": name, "role_id": sales["id"], "team_id": team["id"] });
        profiles.push(admin.ok("POST", "/profiles", input).await);
    }
    let mut people = Vec::new();
    for (name, profile) in [("Bob", 0), ("Eve", 0), ("Zoe", 1)] {
        let token = invite(&admin, &format!("{name}@example.com"), &profiles[profile]).await;
        let session = accept(&app, &token, name).await.1;
        let id = session["user"]["id"].clone();
        people.push((member(&app, &session, tenant_id), id));
    }
    let [(bob, bobs), (eve, eves), (zoe, zoes)] = &people[..] else {
        unreachable!()
    };

    let input = |name: &str, owner: &Value, parent: &Value| {
        json!({ "name": name, "status": "prospect", "assigned_user_id": owner,
                "parent_id": parent })
    };
    let id = |record: &Value| record["id"].as_str().unwrap().to_owned();
    let account = async |client: &Client, name: &str, owner: &Value, parent: &Value| {
        id(&client
            .ok("POST", "/accounts", input(name, owner, parent))
            .await)
    };
    let nobody = Value::Null;
    let of_nobody = account(&admin, "Nobody's", &nobody, &nobody).await;
    let of_bob = account(bob, "Bob's", bobs, &nobody).await;
    account(eve, "Eve's", eves, &nobody).await;
    let of_zoe = account(zoe, "Zoe's", zoes, &nobody).await;

    // Lists and their totals.
    let seen = async |client: &Client| names(client, "/accounts", "name").await;
    assert_eq!(seen(bob).await, ["Bob's", "Eve's"]);
    assert_eq!(seen(eve).await, ["Bob's", "Eve's"]);
    assert_eq!(seen(zoe).await, ["Zoe's"]);
    assert_eq!(seen(&admin).await.len(), 4);
    let of_hers = format!("/accounts?assigned_user_id={}", zoes.as_str().unwrap());
    assert!(names(bob, &of_hers, "name").await.is_empty());

    // What is not seen does not exist, whatever is asked.
    let address = json!({ "kind": "billing", "line1": "1 rue", "city": "Lyon",
                          "postal_code": "69001", "country": "FR" });
    let detail = zoe
        .ok(
            "POST",
            &format!("/accounts/{of_zoe}/addresses"),
            address.clone(),
        )
        .await;
    let inner = format!("/addresses/{}", detail["id"].as_str().unwrap());
    let update = json!({ "version": 1, "account": input("Mine", bobs, &nobody) });
    for hidden in [&of_zoe, &of_nobody] {
        let past = "?at=2999-01-01T00:00:00Z";
        for (method, path, body) in [
            ("GET", "", Value::Null),
            ("GET", past, Value::Null),
            ("GET", "/history", Value::Null),
            ("PUT", "", update.clone()),
            ("POST", "/archive", Value::Null),
            ("POST", "/restore", Value::Null),
            ("POST", "/addresses", address.clone()),
            ("PUT", &inner, address.clone()),
            ("DELETE", &inner, Value::Null),
        ] {
            let path = format!("/accounts/{hidden}{path}");
            assert_eq!(
                bob.status(method, &path, body).await,
                404,
                "{method} {path}"
            );
        }
    }

    // Whoever saves a record still sees it.
    for owner in [zoes, &nobody] {
        let refused = input("Lost", owner, &nobody);
        let (status, refused) = bob.send("POST", "/accounts", refused).await;
        assert_eq!(status, 422);
        assert_eq!(refused["error"]["reason"], "owner_out_of_sight");
        assert_eq!(refused["error"]["field"], "assigned_user_id");
    }
    let path = format!("/accounts/{of_bob}");
    let change = |version: i64, owner: &Value, parent: &Value| json!({ "version": version, "account": input("Bob's", owner, parent) });
    assert_eq!(
        bob.status("PUT", &path, change(1, zoes, &nobody)).await,
        422
    );
    bob.ok("PUT", &path, change(1, eves, &nobody)).await;

    // A group that is not seen can stay, not be chosen.
    let hidden = json!(of_zoe);
    let refused = bob.send("PUT", &path, change(2, eves, &hidden)).await.1;
    assert_eq!(refused["error"]["reason"], "unknown_account");
    admin.ok("PUT", &path, change(2, eves, &hidden)).await;
    bob.ok("PUT", &path, change(3, bobs, &hidden)).await;

    // Contacts, and the accounts behind them.
    let contact = |owner: &Value, account: &str| {
        json!({ "contact": { "last_name": "Diallo", "assigned_user_id": owner },
                "phones": [{ "kind": "mobile", "value": "+33612345678" }],
                "account": { "account_id": account } })
    };
    let refused = bob
        .send("POST", "/contacts", contact(bobs, &of_zoe))
        .await
        .1;
    assert_eq!(refused["error"]["reason"], "unknown_account");
    let of_team = id(&admin.ok("POST", "/contacts", contact(bobs, &of_zoe)).await);
    let other = id(&admin.ok("POST", "/contacts", contact(zoes, &of_bob)).await);
    let contacts = async |query: &str| names(bob, &format!("/contacts{query}"), "last_name").await;
    assert_eq!(contacts("").await.len(), 1);
    assert!(contacts(&format!("?account_id={of_zoe}")).await.is_empty());
    assert!(contacts(&format!("?account_id={of_bob}")).await.is_empty());
    let path = format!("/contacts/{of_team}");
    let shown = bob.ok("GET", &path, Value::Null).await;
    assert_eq!(shown["accounts"], json!([]));
    let past = bob
        .ok(
            "GET",
            &format!("{path}?at=2999-01-01T00:00:00Z"),
            Value::Null,
        )
        .await;
    assert_eq!(past["accounts"], json!([]));
    let links = async |client: &Client| {
        let history = client
            .ok("GET", &format!("{path}/history"), Value::Null)
            .await;
        history.to_string().matches("\"contacts.links\"").count()
    };
    assert_eq!((links(&admin).await, links(bob).await), (1, 0));
    let link = format!("{path}/accounts/{of_zoe}");
    assert_eq!(
        bob.status("PUT", &link, json!({ "job_title": "x" })).await,
        404
    );
    assert_eq!(bob.status("DELETE", &link, Value::Null).await, 404);

    let hers = zoe
        .ok("GET", &format!("/contacts/{other}"), Value::Null)
        .await;
    let phone = format!("/phones/{}", hers["phones"][0]["id"].as_str().unwrap());
    let reach = json!({ "kind": "mobile", "value": "+33698765432" });
    let update = json!({ "version": 1, "contact": { "last_name": "x", "assigned_user_id": bobs } });
    for (method, inner, body) in [
        ("GET", "", Value::Null),
        ("GET", "/history", Value::Null),
        ("GET", "?at=2999-01-01T00:00:00Z", Value::Null),
        ("PUT", "", update),
        ("POST", "/archive", Value::Null),
        ("POST", "/phones", reach.clone()),
        ("PUT", &phone, reach),
        ("DELETE", &phone, Value::Null),
        ("POST", "/accounts", json!({ "account_id": of_bob })),
        (
            "PUT",
            &format!("/accounts/{of_bob}"),
            json!({ "job_title": "x" }),
        ),
        ("DELETE", &format!("/accounts/{of_bob}"), Value::Null),
    ] {
        let path = format!("/contacts/{other}{inner}");
        assert_eq!(
            bob.status(method, &path, body).await,
            404,
            "{method} {path}"
        );
    }

    // Changes apply at once: their own records, then no team, then all.
    let path = format!("/roles/{}", id(&sales));
    let own = role(json!({ "accounts.read": "own" }));
    admin.ok("PUT", &path, own).await;
    assert_eq!(seen(bob).await, ["Bob's"]);
    assert_eq!(names(bob, "/contacts", "last_name").await.len(), 2);
    admin.ok("PUT", &path, role(team)).await;
    let access = bob
        .ok("GET", &format!("/auth/access/{tenant_id}"), Value::Null)
        .await;
    let owners = access["owners_seen"]["accounts.read"].as_array().unwrap();
    assert_eq!(owners.len(), 2);
    // Bob takes over, then has no team: only his own are left.
    let gone = format!("/users/{}", eves.as_str().unwrap());
    admin
        .ok(
            "DELETE",
            &format!("{gone}?successor={}", bobs.as_str().unwrap()),
            Value::Null,
        )
        .await;
    assert_eq!(seen(bob).await, ["Bob's", "Eve's"]);
    let alone = json!({ "name": "North", "role_id": sales["id"], "team_id": null });
    admin
        .ok("PUT", &format!("/profiles/{}", id(&profiles[0])), alone)
        .await;
    assert_eq!(seen(bob).await, ["Bob's", "Eve's"]);
    admin.ok("PUT", &path, role(json!({}))).await;
    assert_eq!(seen(bob).await.len(), 4);
}
