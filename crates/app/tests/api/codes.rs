//! The code asked besides the password, played here without a phone.

use crm_kernel::auth;
use hmac::{Hmac, KeyInit, Mac};
use serde_json::{Value, json};
use sha1::Sha1;
use sqlx::PgPool;

use crate::common::{Client, app, db};

pub const PASSWORD: &str = "a long enough password";
const LOGIN: &str = "/auth/login";

/// What a phone shows now.
pub fn shown(key: &str) -> String {
    let letters = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let bits: String = key
        .chars()
        .map(|letter| format!("{:05b}", letters.find(letter).unwrap()))
        .collect();
    let bytes: Vec<u8> = (0..bits.len() / 8)
        .map(|at| u8::from_str_radix(&bits[at * 8..at * 8 + 8], 2).unwrap())
        .collect();
    let mut mac = Hmac::<Sha1>::new_from_slice(&bytes).unwrap();
    mac.update(&(chrono::Utc::now().timestamp() / 30).to_be_bytes());
    let digest = mac.finalize().into_bytes();
    let start = usize::from(digest[19] & 0xf);
    let number = u32::from_be_bytes(digest[start..start + 4].try_into().unwrap()) & 0x7fff_ffff;
    format!("{:06}", number % 1_000_000)
}

/// As if the last code had been used long ago: tests do not wait half a minute.
pub async fn later(pool: &PgPool) {
    sqlx::query("UPDATE system.second_factors SET last_step = 0")
        .execute(pool)
        .await
        .unwrap();
}

/// Creates the code of this person. Returns its key and the backup codes.
pub async fn activate(pool: &PgPool, client: &Client) -> (String, Vec<String>) {
    let prepared = client
        .ok("POST", "/auth/code/prepare", json!({ "password": null }))
        .await;
    let key = prepared["key"].as_str().unwrap().to_owned();
    let code = json!({ "code": shown(&key) });
    let made = client.ok("POST", "/auth/code/activate", code).await;
    later(pool).await;
    (key, serde_json::from_value(made["codes"].clone()).unwrap())
}

pub fn login(email: &str, code: Option<&str>) -> Value {
    json!({ "email": email, "password": PASSWORD, "code": code })
}

pub async fn reason(client: &Client, method: &str, path: &str, body: Value) -> Value {
    client.send(method, path, body).await.1["error"]["reason"].clone()
}

/// The first person of the CRM, in a tenant of their own.
async fn ada(pool: &PgPool) -> (Client, Client) {
    let db = db(pool).await;
    let guest = Client {
        app: app(&db),
        token: String::new(),
        tenant: None,
    };
    let account = json!({ "name": "Ada", "email": "ada@example.com", "password": PASSWORD });
    let session = guest.ok("POST", "/auth/setup", account).await;
    let mut ada = with(&guest, &session, None);
    let profile = ada.create_tenant(json!({ "name": "Norélia" })).await;
    ada.tenant = Some(profile["tenants"][0]["id"].as_str().unwrap().to_owned());
    (guest, ada)
}

fn with(guest: &Client, session: &Value, tenant: Option<&str>) -> Client {
    Client {
        app: guest.app.clone(),
        token: session["token"].as_str().unwrap().to_owned(),
        tenant: tenant.map(str::to_owned),
    }
}

#[sqlx::test(migrations = false)]
async fn a_code_is_asked_after_the_password(pool: PgPool) {
    let (guest, ada) = ada(&pool).await;
    let other = guest
        .ok("POST", LOGIN, login("ada@example.com", None))
        .await;
    let other = with(&guest, &other, None);
    let state = ada.get("/auth/code").await.1;
    assert_eq!(
        state,
        json!({ "since": null, "codes_left": 0, "by_provider": false })
    );

    // Nothing changes until the phone proves that it has the key.
    let prepare = "/auth/code/prepare";
    let none = json!({ "password": null });
    let prepared = ada.ok("POST", prepare, none.clone()).await;
    let address = prepared["address"].as_str().unwrap();
    assert!(address.starts_with("otpauth://totp/CRM:ada%40example.com?secret="));
    let (activating, wrong) = ("/auth/code/activate", json!({ "code": "abc" }));
    let refused = reason(&ada, "POST", activating, wrong).await;
    assert_eq!(refused, "wrong_code");
    guest
        .ok("POST", LOGIN, login("ada@example.com", None))
        .await;

    let (key, codes) = activate(&pool, &ada).await;
    assert_eq!(codes.len(), 8);
    let state = ada.get("/auth/code").await.1;
    assert!(state["since"].is_string() && state["codes_left"] == 8);
    // Opened with the password alone: closed. The one that made the code goes on.
    assert_eq!(other.get("/auth/me").await.0, 401);
    assert_eq!(ada.get("/auth/me").await.0, 200);
    // Neither the key nor the codes are kept as they are.
    let kept: (Vec<u8>, String) = sqlx::query_as(
        "SELECT f.secret, b.code_hash FROM system.second_factors f
         JOIN system.backup_codes b USING (user_id) LIMIT 1",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(!String::from_utf8_lossy(&kept.0).contains(&key));
    assert!(!codes.iter().any(|code| kept.1.contains(&code[..4])));

    let refused = reason(&guest, "POST", LOGIN, login("ada@example.com", None)).await;
    assert_eq!(refused, "code_expected");
    // A wrong password says nothing of the code.
    let body = json!({ "email": "ada@example.com", "password": "wrong", "code": null });
    assert_eq!(
        reason(&guest, "POST", LOGIN, body).await,
        "wrong_credentials"
    );
    let good = login("ada@example.com", Some(&shown(&key)));
    let session = guest.ok("POST", LOGIN, good.clone()).await;
    assert!(session["codes_left"].is_null());
    // Each is good once.
    assert_eq!(reason(&guest, "POST", LOGIN, good).await, "wrong_code");

    let backup = login("ada@example.com", Some(&codes[0].to_lowercase()));
    let session = guest.ok("POST", LOGIN, backup.clone()).await;
    assert_eq!(session["codes_left"], 7);
    assert_eq!(reason(&guest, "POST", LOGIN, backup).await, "wrong_code");

    // Another phone: the password is asked, and the former codes are over.
    assert_eq!(ada.status("POST", prepare, none).await, 422);
    let asked = json!({ "password": PASSWORD });
    let prepared = ada.ok("POST", prepare, asked).await;
    let code = json!({ "code": shown(prepared["key"].as_str().unwrap()) });
    ada.ok("POST", activating, code).await;
    let former = login("ada@example.com", Some(&codes[1]));
    assert_eq!(reason(&guest, "POST", LOGIN, former).await, "wrong_code");

    let withdraw = "/auth/code/withdraw";
    let wrong = json!({ "password": "wrong" });
    assert_eq!(ada.status("POST", withdraw, wrong).await, 403);
    let right = json!({ "password": PASSWORD });
    assert_eq!(ada.status("POST", withdraw, right).await, 204);
    guest
        .ok("POST", LOGIN, login("ada@example.com", None))
        .await;
}

#[sqlx::test(migrations = false)]
async fn codes_cannot_be_guessed(pool: PgPool) {
    let (guest, ada) = ada(&pool).await;
    let (key, _) = activate(&pool, &ada).await;
    let wrong = login("ada@example.com", Some("AAAA-AAAA"));
    for _ in 0..5 {
        assert_eq!(guest.status("POST", LOGIN, wrong.clone()).await, 403);
    }
    // Not even with the right one.
    let right = login("ada@example.com", Some(&shown(&key)));
    assert_eq!(guest.status("POST", LOGIN, right).await, 429);
}

#[sqlx::test(migrations = false)]
async fn a_company_requires_a_code(pool: PgPool) {
    let (guest, ada) = ada(&pool).await;
    let first = ada.tenant.clone().unwrap();
    let profile = ada.create_tenant(json!({ "name": "Other" })).await;
    let tenants = profile["tenants"].as_array().unwrap();
    let id = |tenant: &Value| tenant["id"].as_str().unwrap().to_owned();
    let second = tenants.iter().map(id).find(|id| *id != first).unwrap();
    let there = with(&guest, &json!({ "token": ada.token }), Some(&second));

    let rules = ada.get("/entrance").await.1;
    assert_eq!(
        rules,
        json!({
            "requires_code": false, "only_provider": null, "members": 1, "without_code": 1,
            "providers": [],
        })
    );
    let wanted = json!({ "requires_code": true, "only_provider": null });
    ada.ok("PUT", "/entrance", wanted).await;

    // Nothing opens, at once. The other company still does.
    for path in ["/accounts", "/entrance"] {
        let refused = reason(&ada, "GET", path, Value::Null).await;
        assert_eq!(refused, "code_required");
    }
    let access = format!("/auth/access/{first}");
    assert_eq!(
        reason(&ada, "GET", &access, Value::Null).await,
        "code_required"
    );
    assert_eq!(there.get("/accounts").await.0, 200);

    // Creating it is enough: no need to sign in again.
    activate(&pool, &ada).await;
    assert_eq!(ada.get("/accounts").await.0, 200);
    assert_eq!(ada.get("/entrance").await.1["without_code"], 0);
    let journal = ada.get("/events?event=tenant.entrance_changed").await.1;
    assert!(journal.to_string().contains("tenant.entrance_changed"));

    // Done without again: closed again.
    let password = json!({ "password": PASSWORD });
    ada.status("POST", "/auth/code/withdraw", password).await;
    let refused = reason(&ada, "GET", "/accounts", Value::Null).await;
    assert_eq!(refused, "code_required");
}

#[sqlx::test(migrations = false)]
async fn an_operator_removes_the_code_of_the_last_administrator(pool: PgPool) {
    let (guest, ada) = ada(&pool).await;
    activate(&pool, &ada).await;
    let db = db(&pool).await;
    auth::remove_code(&db, "Ada@example.com").await.unwrap();
    assert_eq!(ada.get("/auth/me").await.0, 401);
    guest
        .ok("POST", LOGIN, login("ada@example.com", None))
        .await;
    assert!(auth::remove_code(&db, "ada@example.com").await.is_err());
}
