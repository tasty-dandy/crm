//! Several people administer the same customer account.

use crm_kernel::Db;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::common::{Client, app, db, inside};

const PASSWORD: &str = "a long enough password";

fn visitor(db: &Db) -> Client {
    Client {
        app: app(db),
        token: String::new(),
        tenant: None,
    }
}

async fn enter(db: &Db, route: &str, name: &str) -> Client {
    let mut client = visitor(db);
    let email = format!("{}@example.com", name.to_lowercase());
    let account = json!({ "name": name, "email": email, "password": PASSWORD });
    let session = client.ok("POST", route, account).await;
    client.token = session["token"].as_str().unwrap().to_owned();
    client
}

async fn reason(client: &Client, method: &str, path: &str, body: Value) -> (u16, String) {
    let (status, body) = client.send(method, path, body).await;
    let reason = body["error"]["reason"].as_str().unwrap_or_default();
    (status.as_u16(), reason.to_owned())
}

fn text(value: &Value) -> String {
    value.as_str().unwrap().to_owned()
}

struct Start {
    db: Db,
    ada: Client,
    /// Administers the customer account.
    claire: Client,
    /// Path of the customer account.
    path: String,
}

async fn start(pool: &PgPool) -> Start {
    let db = db(pool).await;
    let ada = enter(&db, "/auth/setup", "Ada").await;
    let claire = enter(&db, "/auth/sign-up", "Claire").await;
    let customer = text(&claire.customer().await);
    let path = format!("/auth/customers/{customer}");
    let main = ada.get("/auth/servers").await.1[0]["id"].clone();
    let given = json!({ "server_id": main, "limits": { "tenants": 3, "space_gb": 50 } });
    ada.ok("PUT", &format!("{path}/resources"), given).await;
    Start {
        db,
        ada,
        claire,
        path,
    }
}

impl Start {
    async fn invite(&self, by: &Client, email: &str) -> Value {
        let path = format!("{}/invitations", self.path);
        by.ok("POST", &path, json!({ "email": email })).await
    }

    /// Paul, who has no account yet, accepts an invitation.
    async fn paul(&self) -> (Client, Value) {
        let invitation = self.invite(&self.claire, "Paul@Example.com").await;
        let mut paul = visitor(&self.db);
        let accept = json!({ "token": invitation["token"], "name": "Paul", "password": PASSWORD });
        let session = paul.ok("POST", "/auth/customer-invitation", accept).await;
        paul.token = text(&session["token"]);
        (paul, session)
    }
}

#[sqlx::test(migrations = false)]
async fn someone_invited_administers_the_customer_account(pool: PgPool) {
    let start = start(&pool).await;
    let Start { claire, path, .. } = &start;
    let admins = format!("{path}/admins");
    let invitations = format!("{path}/invitations");
    let paul = json!({ "email": "paul@example.com" });

    let (status, reason_) = reason(claire, "POST", &invitations, json!({ "email": "x" })).await;
    assert_eq!((status, reason_.as_str()), (422, "invalid_email"));
    let own = json!({ "email": "claire@example.com" });
    let refused = reason(claire, "POST", &invitations, own).await;
    assert_eq!(refused, (409, "already_administrator".to_owned()));
    let first = start.invite(claire, "paul@example.com").await;
    let refused = reason(claire, "POST", &invitations, paul.clone()).await;
    assert_eq!(refused, (409, "already_invited".to_owned()));
    let listed = claire.get(&admins).await.1;
    assert_eq!(listed["admins"].as_array().unwrap().len(), 1);
    assert_eq!(listed["invitations"][0]["email"], "paul@example.com");
    assert!(
        !listed
            .to_string()
            .contains(first["token"].as_str().unwrap())
    );

    // Cancelled, then expired: neither opens anything.
    let id = first["id"].as_str().unwrap();
    let cancel = format!("{invitations}/{id}");
    assert_eq!(claire.status("DELETE", &cancel, Value::Null).await, 204);
    assert_eq!(claire.status("DELETE", &cancel, Value::Null).await, 404);
    let second = start.invite(claire, "paul@example.com").await;
    sqlx::query("UPDATE system.customer_invitations SET expires_at = now() WHERE id = $1")
        .bind(second["id"].as_str().unwrap().parse::<Uuid>().unwrap())
        .execute(&pool)
        .await
        .unwrap();
    let nobody = visitor(&start.db);
    for invitation in [&first, &second] {
        let token = json!({ "token": invitation["token"] });
        let accept = json!({ "token": invitation["token"], "name": "Paul", "password": PASSWORD });
        for (path, body) in [("/preview", token), ("", accept)] {
            let path = format!("/auth/customer-invitation{path}");
            let refused = reason(&nobody, "POST", &path, body).await;
            assert_eq!(refused, (422, "invalid_invitation".to_owned()));
        }
    }

    let third = start.invite(claire, "paul@example.com").await;
    let token = json!({ "token": third["token"] });
    let preview = nobody
        .ok("POST", "/auth/customer-invitation/preview", token)
        .await;
    assert_eq!(preview["customer"], "Group");
    assert_eq!(preview["inviter"], "Claire");
    assert_eq!(preview["has_account"], false);
    // Twice at once: only one account, and one of them is told.
    let accept = json!({ "token": third["token"], "name": "Paul", "password": PASSWORD });
    let ask = || nobody.send("POST", "/auth/customer-invitation", accept.clone());
    let (one, other) = tokio::join!(ask(), ask());
    let session = if one.0 == 200 { &one.1 } else { &other.1 };
    assert_eq!([one.0, other.0].iter().filter(|s| **s == 200).count(), 1);
    assert_eq!(session["customers"][0]["name"], "Group");

    let mut paul = visitor(&start.db);
    paul.token = text(&session["token"]);
    let listed = paul.get(&admins).await.1;
    assert_eq!(listed["admins"][0]["name"], "Claire");
    assert_eq!(listed["admins"][1]["email"], "paul@example.com");
    assert_eq!(listed["invitations"], json!([]));
    let customer = path.rsplit('/').next().unwrap();
    let tenant = json!({ "name": "Norélia", "customer_id": customer });
    let profile = paul.create_tenant(tenant).await;
    assert_eq!(profile["tenants"][0]["name"], "Norélia");
}

#[sqlx::test(migrations = false)]
async fn an_account_is_only_opened_by_its_password(pool: PgPool) {
    let start = start(&pool).await;
    let bruno = enter(&start.db, "/auth/sign-up", "Bruno").await;
    let own = bruno.customer().await;
    let invitation = start.invite(&start.claire, "bruno@example.com").await;
    let token = &invitation["token"];
    let nobody = visitor(&start.db);
    let preview = nobody
        .ok(
            "POST",
            "/auth/customer-invitation/preview",
            json!({ "token": token }),
        )
        .await;
    assert_eq!(preview["has_account"], true);
    // Whoever invites holds the link: it must not give them the account.
    let accept =
        |password: &str| json!({ "token": token, "name": "Someone", "password": password });
    let path = "/auth/customer-invitation";
    let wrong = nobody
        .status("POST", path, accept("another password"))
        .await;
    assert_eq!(wrong, 403);
    sqlx::query("UPDATE system.users SET password_hash = NULL WHERE name = 'Ada'")
        .execute(&pool)
        .await
        .unwrap();
    let other = start.invite(&start.claire, "ada@example.com").await;
    let taken = json!({ "token": other["token"], "name": "Me", "password": PASSWORD });
    let refused = reason(&nobody, "POST", path, taken).await;
    assert_eq!(refused, (409, "no_password".to_owned()));

    // Bruno administers both.
    let session = nobody.ok("POST", path, accept(PASSWORD)).await;
    assert_eq!(session["user"]["name"], "Bruno");
    let customers = session["customers"].as_array().unwrap();
    assert_eq!(customers.len(), 2);
    assert!(customers.iter().any(|customer| customer["id"] == own));
}

#[sqlx::test(migrations = false)]
async fn someone_removed_keeps_their_tenants_only(pool: PgPool) {
    let start = start(&pool).await;
    let Start { claire, path, .. } = &start;
    let admins = format!("{path}/admins");
    let (paul, session) = start.paul().await;
    let paul_id = text(&session["user"]["id"]);
    let customer = session["customers"][0]["id"].clone();
    let tenant = |name: &str| json!({ "name": name, "customer_id": customer });
    paul.create_tenant(tenant("Norélia")).await;
    let kept = start.invite(&paul, "zoe@example.com").await;

    let remove = format!("{admins}/{paul_id}");
    assert_eq!(claire.status("DELETE", &remove, Value::Null).await, 204);
    assert_eq!(claire.status("DELETE", &remove, Value::Null).await, 404);
    let profile = paul.get("/auth/me").await.1;
    assert_eq!(profile["customers"], json!([]));
    assert_eq!(profile["tenants"][0]["name"], "Norélia");
    let refused = paul.status("POST", "/auth/tenants", tenant("Lyon")).await;
    assert_eq!(refused, 404);
    assert_eq!(paul.status("GET", &admins, Value::Null).await, 404);
    // The link that they made no longer lets anyone in.
    let refused = reason(
        &visitor(&start.db),
        "POST",
        "/auth/customer-invitation/preview",
        json!({ "token": kept["token"] }),
    )
    .await;
    assert_eq!(refused, (422, "invalid_invitation".to_owned()));

    let claire_id = text(&claire.get("/auth/me").await.1["user"]["id"]);
    let last = reason(
        claire,
        "DELETE",
        &format!("{admins}/{claire_id}"),
        Value::Null,
    )
    .await;
    assert_eq!(last, (409, "last_administrator".to_owned()));
}

#[sqlx::test(migrations = false)]
async fn two_administrators_cannot_remove_each_other(pool: PgPool) {
    let start = start(&pool).await;
    let (paul, session) = start.paul().await;
    let claire_id = text(&start.claire.get("/auth/me").await.1["user"]["id"]);
    let paul_id = text(&session["user"]["id"]);
    let path = |id: &str| format!("{}/admins/{id}", start.path);
    let (paul_path, claire_path) = (path(&paul_id), path(&claire_id));
    let (one, other) = tokio::join!(
        start.claire.status("DELETE", &paul_path, Value::Null),
        paul.status("DELETE", &claire_path, Value::Null),
    );
    let mut answers = [one, other];
    answers.sort_unstable();
    assert_eq!(answers, [204, 404]);
}

#[sqlx::test(migrations = false)]
async fn an_administrator_lets_themselves_in(pool: PgPool) {
    let start = start(&pool).await;
    let created = start
        .claire
        .create_tenant(json!({ "name": "Norélia" }))
        .await;
    let tenant = text(&created["tenants"][0]["id"]);
    let (mut paul, session) = start.paul().await;
    // They see it, without entering it.
    assert_eq!(session["tenants"], json!([]));
    assert_eq!(
        session["customers"][0]["tenants"],
        json!([{ "id": tenant, "name": "Norélia", "open": true }])
    );
    paul.tenant = Some(tenant.clone());
    assert_eq!(paul.status("GET", "/users", Value::Null).await, 403);

    let access = format!("{}/tenants/{tenant}/access", start.path);
    let bruno = enter(&start.db, "/auth/sign-up", "Bruno").await;
    let own = text(&bruno.customer().await);
    // Neither someone else, nor through another customer account.
    let through_own = format!("/auth/customers/{own}/tenants/{tenant}/access");
    for path in [&access, &through_own] {
        assert_eq!(bruno.status("POST", path, Value::Null).await, 404);
        assert_eq!(start.ada.status("POST", path, Value::Null).await, 404);
    }

    let profile = paul.ok("POST", &access, Value::Null).await;
    assert_eq!(profile["tenants"][0]["id"], json!(tenant));
    let members = paul.get("/users").await.1;
    let me = members
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["name"] == "Paul");
    let profiles = paul.get("/profiles").await.1;
    assert_eq!(profiles[0]["builtin"], "admin");
    assert_eq!(me.unwrap()["profile_id"], profiles[0]["id"]);
    // Asking again changes nothing.
    paul.ok("POST", &access, Value::Null).await;
    let told: Vec<(String, String)> =
        sqlx::query_as("SELECT kind, actor FROM kernel.events WHERE kind = 'user.let_in'")
            .fetch_all(&inside(&pool, "Norélia").await)
            .await
            .unwrap();
    let paul_id = session["user"]["id"].as_str().unwrap();
    assert_eq!(
        told,
        [("user.let_in".to_owned(), format!("user:{paul_id}"))]
    );
}
