//! The terms of use and the legal notice: written and published by whoever administers the
//! CRM, accepted by everyone who has an account.

use axum::Router;
use crm_kernel::auth;
use crm_kernel::{Db, auth::create_token};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::agents;
use crate::api_keys::{key, profile};
use crate::common::{Client, app, db};
use crate::incoming::{ORDER, SECRET, Shop, give, ready, service};
use crate::users::tenant;

const PASSWORD: &str = "a long enough password";
const TEXTS: &str = "/auth/legal";
const SETTINGS: &str = "/auth/legal/settings";
const PUBLISHER: &str = "/auth/legal/settings/publisher";
const ACCEPT: &str = "/auth/legal/terms/acceptance";
const SIGN_UP: &str = "/auth/sign-up";

fn publisher() -> Value {
    json!({
        "company": "Norélia", "address": "1 rue du Port, Nantes", "registration": "RCS 123",
        "director": "Claire Morvan", "contact": "Contact@Norelia.test", "host": "OVH",
        "host_address": "2 rue Kellermann, Roubaix", "data_country": "France",
        "jurisdiction": "Droit français, tribunaux de Nantes",
    })
}

fn guest(app: &Router) -> Client {
    Client {
        app: app.clone(),
        token: String::new(),
        tenant: None,
    }
}

fn with(client: &Client, session: &Value) -> Client {
    Client {
        app: client.app.clone(),
        token: session["token"].as_str().unwrap().to_owned(),
        tenant: None,
    }
}

fn account(name: &str, terms: Value) -> Value {
    let email = format!("{}@example.com", name.to_lowercase());
    json!({ "name": name, "email": email, "password": PASSWORD, "terms": terms })
}

fn accepted(version: i32) -> Value {
    json!({ "version": version, "language": "fr" })
}

/// Status and reason of a refusal.
async fn refused(client: &Client, method: &str, path: &str, body: Value) -> (u16, String) {
    let (status, body) = client.send(method, path, body).await;
    let reason = body["error"]["reason"].as_str().unwrap_or_default();
    (status.as_u16(), reason.to_owned())
}

fn told(status: u16, reason: &str) -> (u16, String) {
    (status, reason.to_owned())
}

/// Publishes the draft as it is.
async fn publish(ada: &Client, document: &str, asks: bool) -> Value {
    let settings = ada.ok("GET", SETTINGS, Value::Null).await;
    let revision = &settings[document]["revision"];
    let body = json!({ "revision": revision, "asks": asks });
    ada.ok("POST", &format!("{TEXTS}/{document}/publication"), body)
        .await
}

/// Publishes the terms of the CRM, as this administrator of it.
pub async fn publish_terms(ada: &Client) {
    ada.ok("PUT", PUBLISHER, publisher()).await;
    publish(ada, "terms", true).await;
}

/// Replaces a draft.
async fn write(ada: &Client, draft: &str, body: &str) -> Value {
    let settings = ada.ok("GET", SETTINGS, Value::Null).await;
    let (document, language) = draft.split_once('/').unwrap();
    let drafts = settings[document]["drafts"].as_array().unwrap();
    let before = drafts.iter().find(|one| one["language"] == language);
    let input = json!({ "body": body, "before": before.unwrap()["body"] });
    ada.ok("PUT", &format!("{SETTINGS}/{draft}"), input).await
}

async fn installed(pool: &PgPool) -> (Db, Client, Client) {
    let db = db(pool).await;
    let guest = guest(&app(&db));
    let session = guest.ok("POST", "/auth/setup", account("Ada", Value::Null));
    let ada = with(&guest, &session.await);
    (db, guest, ada)
}

/// The same, with terms already published and accepted by its administrator.
async fn published(pool: &PgPool) -> (Db, Client, Client) {
    let (db, guest, ada) = installed(pool).await;
    publish_terms(&ada).await;
    ada.ok("POST", ACCEPT, accepted(1)).await;
    (db, guest, ada)
}

async fn proofs(pool: &PgPool) -> Vec<(String, i32, String)> {
    sqlx::query_as(
        "SELECT u.name, a.number, a.language
         FROM system.legal_acceptances a JOIN system.users u ON u.id = a.user_id
         ORDER BY a.accepted_at",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

fn proof(name: &str, version: i32, language: &str) -> (String, i32, String) {
    (name.to_owned(), version, language.to_owned())
}

#[sqlx::test(migrations = false)]
async fn nothing_appears_before_a_first_version(pool: PgPool) {
    let (_, guest, ada) = installed(&pool).await;
    let none = json!({ "terms": null, "notice": null });
    assert_eq!(guest.get(TEXTS).await.1, none);
    assert_eq!(guest.get("/auth/legal/terms").await.0, 404);
    assert_eq!(ada.get("/auth/me").await.1["terms_to_accept"], Value::Null);
    // As before: without a word about the terms.
    let mut claire = account("Claire", Value::Null);
    claire.as_object_mut().unwrap().remove("terms");
    let session = guest.ok("POST", SIGN_UP, claire).await;
    assert_eq!(session["terms_to_accept"], Value::Null);
    // The notice alone asks nobody for anything.
    ada.ok("PUT", PUBLISHER, publisher()).await;
    publish(&ada, "notice", true).await;
    let shown = guest.get(TEXTS).await.1;
    assert_eq!(
        (&shown["terms"], &shown["notice"]["number"]),
        (&Value::Null, &json!(1))
    );
    guest.ok("POST", SIGN_UP, account("Bob", Value::Null)).await;
    assert_eq!(ada.get(SETTINGS).await.0, 200);
    assert!(proofs(&pool).await.is_empty());
}

#[sqlx::test(migrations = false)]
async fn a_missing_information_keeps_a_text_from_being_published(pool: PgPool) {
    let (_, guest, ada) = installed(&pool).await;
    let mut partial = publisher();
    partial["host"] = json!(" ");
    partial["director"] = Value::Null;
    let settings = ada.ok("PUT", PUBLISHER, partial).await;
    assert_eq!(settings["missing"], json!(["director", "host"]));
    // Each text only needs what it names.
    let off = |document: &str| settings[document]["publish"]["off"]["fields"].clone();
    assert_eq!(off("terms"), json!(["host"]));
    assert_eq!(off("notice"), json!(["director", "host"]));
    let body = json!({ "revision": settings["terms"]["revision"], "asks": true });
    let path = "/auth/legal/terms/publication";
    let (status, answer) = ada.send("POST", path, body).await;
    assert_eq!(status, 409);
    assert_eq!(answer["error"]["reason"], "legal_information_missing");
    assert_eq!(answer["error"]["fields"], json!(["host"]));
    assert_eq!(guest.get(TEXTS).await.1["terms"], Value::Null);
    // In any language.
    write(&ada, "terms/fr", "Sans rien").await;
    write(&ada, "terms/en", "By {director}").await;
    let settings = ada.get(SETTINGS).await.1;
    let fields = &settings["terms"]["publish"]["off"]["fields"];
    assert_eq!(fields, &json!(["director"]));

    let mut wrong = publisher();
    wrong["contact"] = json!("nobody");
    let (status, answer) = ada.send("PUT", PUBLISHER, wrong).await;
    assert_eq!(
        (status.as_u16(), &answer["error"]["field"]),
        (422, &json!("contact"))
    );
}

#[sqlx::test(migrations = false)]
async fn an_account_needs_the_terms(pool: PgPool) {
    let (db, guest, ada) = published(&pool).await;
    let mut unsaid = account("Claire", Value::Null);
    let (status, answer) = guest.send("POST", SIGN_UP, unsaid.clone()).await;
    assert_eq!(status, 422);
    assert_eq!(answer["error"]["reason"], "terms_not_accepted");
    assert_eq!(answer["error"]["field"], "terms");
    unsaid.as_object_mut().unwrap().remove("terms");
    let refusal = refused(&guest, "POST", SIGN_UP, unsaid).await;
    assert_eq!(refusal, told(422, "terms_not_accepted"));
    let unknown = account("Claire", accepted(2));
    let refusal = refused(&guest, "POST", SIGN_UP, unknown).await;
    assert_eq!(refusal, told(409, "terms_outdated"));
    // Nothing of it is left: the address is still free.
    let claire = account("Claire", accepted(1));
    let session = guest.ok("POST", SIGN_UP, claire.clone()).await;
    assert_eq!(session["terms_to_accept"], Value::Null);
    let refusal = refused(&guest, "POST", SIGN_UP, claire).await;
    assert_eq!(refusal, told(409, "email_taken"));

    // Invited to a company.
    let id = auth::create_tenant(&db, "Norélia", None, crm_kernel::culture::Culture::DEFAULT)
        .await
        .unwrap()
        .id;
    let invited = auth::invite_administrator(&db, id, "bob@example.com").await;
    let mut bob = json!({ "token": invited.unwrap(), "name": "Bob", "password": PASSWORD });
    let path = "/auth/invitation";
    let refusal = refused(&guest, "POST", path, bob.clone()).await;
    assert_eq!(refusal, told(422, "terms_not_accepted"));
    bob["terms"] = accepted(1);
    let bob = guest.ok("POST", path, bob).await;
    assert_eq!(bob["tenants"][0]["name"], "Norélia");

    // Invited to administer a customer account.
    let customer = ada.customer().await;
    let path = format!("/auth/customers/{}/invitations", customer.as_str().unwrap());
    let email = json!({ "email": "paul@example.com" });
    let invited = ada.ok("POST", &path, email).await;
    let mut paul = json!({ "token": invited["token"], "name": "Paul", "password": PASSWORD });
    let path = "/auth/customer-invitation";
    let refusal = refused(&guest, "POST", path, paul.clone()).await;
    assert_eq!(refusal, told(422, "terms_not_accepted"));
    paul["terms"] = accepted(1);
    guest.ok("POST", path, paul).await;
    let all = ["Ada", "Claire", "Bob", "Paul"].map(|name| proof(name, 1, "fr"));
    assert_eq!(proofs(&pool).await, all);
}

/// Someone who has an account joins without being asked, then accepts at the opening.
#[sqlx::test(migrations = false)]
async fn an_account_from_before_accepts_when_it_opens(pool: PgPool) {
    let (db, guest, ada) = installed(&pool).await;
    guest.ok("POST", SIGN_UP, account("Bob", Value::Null)).await;
    publish_terms(&ada).await;
    let id = auth::create_tenant(&db, "Norélia", None, crm_kernel::culture::Culture::DEFAULT)
        .await
        .unwrap()
        .id;
    let invited = auth::invite_administrator(&db, id, "bob@example.com").await;
    let joining = json!({ "token": invited.unwrap(), "password": PASSWORD });
    let session = guest.ok("POST", "/auth/invitation", joining).await;
    let due = &session["terms_to_accept"];
    assert_eq!((&due["number"], &due["again"]), (&json!(1), &json!(false)));
    assert_eq!(due["accept"]["key"], "accept");
    let bob = with(&guest, &session);
    let profile = bob.ok("POST", ACCEPT, accepted(1)).await;
    assert_eq!(profile["terms_to_accept"], Value::Null);
    assert_eq!(profile["tenants"][0]["name"], "Norélia");
}

#[sqlx::test(migrations = false)]
async fn a_new_version_stops_a_session_until_it_is_accepted(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (id, mut ada) = tenant(&db, &app, "Norélia", "ada@example.com").await;
    let email = "ada@example.com";
    auth::set_crm_administrator(&db, email, true).await.unwrap();
    assert_eq!(ada.get("/accounts").await.0, 200);
    publish_terms(&ada).await;
    for path in ["/accounts", "/users", "/entrance"] {
        let refusal = refused(&ada, "GET", path, Value::Null).await;
        assert_eq!(refusal, told(403, "terms_to_accept"), "{path}");
    }
    let whole = Client {
        app: app.clone(),
        token: ada.token.clone(),
        tenant: None,
    };
    let enter = format!("/auth/access/{id}");
    for path in [enter.as_str(), "/auth/servers", "/auth/code"] {
        let refusal = refused(&whole, "GET", path, Value::Null).await;
        assert_eq!(refusal, told(403, "terms_to_accept"), "{path}");
    }
    let named = json!({ "name": "Group" });
    let refusal = refused(&whole, "POST", "/auth/customers", named).await;
    assert_eq!(refusal, told(403, "terms_to_accept"));

    // What is left: knowing it, reading, correcting, going to another address.
    assert_eq!(
        whole.get("/auth/me").await.1["terms_to_accept"]["number"],
        1
    );
    assert_eq!(whole.get("/auth/legal/terms").await.0, 200);
    let handoff = json!({ "slug": "norelia", "challenge": "0".repeat(64) });
    assert_ne!(whole.status("POST", "/auth/handoff", handoff).await, 403);
    write(&whole, "terms/fr", "Corrigé").await;
    publish(&whole, "terms", false).await;
    // The correction is what there is to accept now.
    let refusal = refused(&whole, "POST", ACCEPT, accepted(1)).await;
    assert_eq!(refusal, told(409, "terms_outdated"));
    let accept = || whole.status("POST", ACCEPT, accepted(2));
    assert_eq!(tokio::join!(accept(), accept()), (200, 200));
    assert_eq!(proofs(&pool).await, [proof("Ada", 2, "fr")]);
    assert_eq!(ada.get("/accounts").await.0, 200);

    // Asked again, she leaves.
    publish(&whole, "terms", true).await;
    let due = whole.get("/auth/me").await.1["terms_to_accept"].clone();
    assert_eq!((&due["number"], &due["again"]), (&json!(3), &json!(true)));
    let left = whole.status("POST", "/auth/logout", Value::Null).await;
    assert_eq!(left, 204);
    ada.tenant = None;
    assert_eq!(ada.get("/auth/me").await.0, 401);
}

#[sqlx::test(migrations = false)]
async fn a_correction_interrupts_nobody(pool: PgPool) {
    let (_, guest, ada) = published(&pool).await;
    let session = guest.ok("POST", SIGN_UP, account("Claire", accepted(1)));
    let claire = with(&guest, &session.await);
    write(&ada, "terms/fr", "Corrigé").await;
    let settings = publish(&ada, "terms", false).await;
    assert_eq!(
        claire.get("/auth/me").await.1["terms_to_accept"],
        Value::Null
    );
    assert_eq!(claire.get("/auth/code").await.0, 200);
    let of = |rank: usize| settings["terms"]["versions"][rank].clone();
    assert_eq!(
        (&of(0)["asks"], &of(0)["accepted"]),
        (&json!(false), &Value::Null)
    );
    assert_eq!(
        (&of(1)["asks"], &of(1)["accepted"]),
        (&json!(true), &json!(2))
    );
    // Whoever accepts the correction has accepted the version before it too.
    guest.ok("POST", SIGN_UP, account("Bob", accepted(2))).await;
    let settings = ada.get(SETTINGS).await.1;
    assert_eq!(settings["terms"]["versions"][1]["accepted"], 3);
    assert_eq!(settings["people"], 3);

    // Asked again, then corrected: the one that asked still counts.
    publish(&ada, "terms", true).await;
    publish(&ada, "terms", false).await;
    let due = claire.get("/auth/me").await.1["terms_to_accept"].clone();
    assert_eq!(due["number"], 4);
}

#[sqlx::test(migrations = false)]
async fn a_published_version_never_changes(pool: PgPool) {
    let (_, guest, ada) = published(&pool).await;
    let first = guest.get("/auth/legal/terms").await.1;
    let body = first["body"].as_str().unwrap();
    assert!(body.contains("édité par Norélia (« nous »)"));
    assert!(!body.contains('{') && body.contains("contact@norelia.test"));
    let mut other = publisher();
    other["company"] = json!("Autre");
    ada.ok("PUT", PUBLISHER, other).await;
    assert_eq!(guest.get("/auth/legal/terms").await.1, first);

    // The draft goes back to the text of the CRM, never what is published.
    write(&ada, "terms/fr", "Court, par {company}").await;
    publish(&ada, "terms", false).await;
    let back = ada.ok("DELETE", "/auth/legal/settings/terms/fr", Value::Null);
    let draft = back.await["terms"]["drafts"][0].clone();
    assert_eq!(draft["body"], draft["standard"]);
    let shown = guest.get("/auth/legal/terms?language=fr").await.1;
    assert_eq!(
        (&shown["number"], &shown["body"]),
        (&json!(2), &json!("Court, par Autre"))
    );
    assert_eq!(shown["versions"].as_array().unwrap().len(), 2);
    let before = guest.get("/auth/legal/terms?version=1").await.1;
    assert_eq!(before["body"], first["body"]);
    assert_eq!(guest.get("/auth/legal/terms?version=3").await.0, 404);

    for change in [
        "UPDATE system.legal_versions SET asks = true",
        "DELETE FROM system.legal_versions",
        "TRUNCATE system.legal_versions CASCADE",
        "UPDATE system.legal_acceptances SET language = 'en'",
        "DELETE FROM system.legal_acceptances",
        "TRUNCATE system.legal_acceptances",
    ] {
        let error = sqlx::query(change).execute(&pool).await.unwrap_err();
        assert!(error.to_string().contains("append-only"), "{error}");
    }
    // Nor does an account go with its proof.
    let gone = sqlx::query("DELETE FROM system.users").execute(&pool);
    assert!(gone.await.is_err());
}

#[sqlx::test(migrations = false)]
async fn only_the_administrator_of_the_crm_writes(pool: PgPool) {
    let (_, guest, ada) = published(&pool).await;
    let session = guest.ok("POST", SIGN_UP, account("Claire", accepted(1)));
    let claire = with(&guest, &session.await);
    let revision = ada.get(SETTINGS).await.1["terms"]["revision"].clone();
    let draft = "/auth/legal/settings/terms/fr";
    let calls = [
        ("GET", SETTINGS, Value::Null),
        ("PUT", PUBLISHER, publisher()),
        ("PUT", draft, json!({ "body": "Mine", "before": null })),
        ("DELETE", draft, Value::Null),
        (
            "POST",
            "/auth/legal/terms/publication",
            json!({ "revision": revision, "asks": false }),
        ),
    ];
    for (method, path, body) in calls {
        let refusal = refused(&claire, method, path, body.clone()).await;
        assert_eq!(refusal, told(403, "missing_permission"), "{method} {path}");
        assert_eq!(guest.status(method, path, body).await, 401);
    }
    assert_eq!(ada.get(SETTINGS).await.1["terms"]["revision"], revision);
}

#[sqlx::test(migrations = false)]
async fn a_language_without_text_shows_the_french_one(pool: PgPool) {
    let (_, guest, ada) = installed(&pool).await;
    ada.ok("PUT", PUBLISHER, publisher()).await;
    let settings = write(&ada, "terms/en", "# Terms\r\nBy {company} <b>here</b>").await;
    let draft = |language: &str| {
        let drafts = settings["terms"]["drafts"].as_array().unwrap();
        let found = drafts.iter().find(|one| one["language"] == language);
        found.unwrap().clone()
    };
    assert_eq!(draft("en")["back"]["key"], "remove_language");
    assert_eq!(draft("fr")["back"]["key"], "restore");
    assert_eq!(
        (&draft("de")["body"], &draft("de")["back"]),
        (&Value::Null, &Value::Null)
    );
    publish(&ada, "terms", true).await;
    let english = guest.get("/auth/legal/terms?language=en").await.1;
    assert_eq!(english["language"], "en");
    assert_eq!(english["body"], "# Terms\nBy Norélia <b>here</b>");
    assert_eq!(
        guest.get("/auth/legal/terms?language=de").await.1["language"],
        "fr"
    );
    // The proof has the language that was shown.
    for (name, language) in [("Claire", "de"), ("Bob", "en")] {
        let terms = json!({ "version": 1, "language": language });
        guest.ok("POST", SIGN_UP, account(name, terms)).await;
    }
    assert_eq!(
        proofs(&pool).await,
        [proof("Claire", 1, "fr"), proof("Bob", 1, "en")]
    );

    let removed = "/auth/legal/settings/terms/en";
    ada.ok("DELETE", removed, Value::Null).await;
    publish(&ada, "terms", false).await;
    let english = guest.get("/auth/legal/terms?language=en").await.1;
    assert_eq!(english["language"], "fr");
    let empty = json!({ "body": " ", "before": null });
    assert_eq!(ada.status("PUT", removed, empty).await, 422);
}

#[sqlx::test(migrations = false)]
async fn two_administrators_do_not_publish_over_each_other(pool: PgPool) {
    let (db, guest, ada) = published(&pool).await;
    let session = guest.ok("POST", SIGN_UP, account("Claire", accepted(1)));
    let claire = with(&guest, &session.await);
    let email = "claire@example.com";
    auth::set_crm_administrator(&db, email, true).await.unwrap();

    let path = "/auth/legal/terms/publication";
    let revision = ada.get(SETTINGS).await.1["terms"]["revision"].clone();
    let body = json!({ "revision": revision, "asks": false });
    let (first, second) = tokio::join!(
        refused(&ada, "POST", path, body.clone()),
        refused(&claire, "POST", path, body),
    );
    let mut answers = [first, second];
    answers.sort();
    assert_eq!(answers, [told(200, ""), told(409, "legal_text_changed")]);
    let versions = ada.get(SETTINGS).await.1["terms"]["versions"].clone();
    assert_eq!(versions.as_array().unwrap().len(), 2);

    // Something placed in the text changed since she read it.
    let settings = ada.get(SETTINGS).await.1;
    let revision = settings["terms"]["revision"].clone();
    claire.ok("PUT", PUBLISHER, publisher()).await;
    let body = json!({ "revision": revision, "asks": false });
    let refusal = refused(&ada, "POST", path, body).await;
    assert_eq!(refusal, told(409, "legal_text_changed"));

    // Nor is a draft replaced by someone who did not see it.
    let draft = "/auth/legal/settings/terms/fr";
    let before = settings["terms"]["drafts"][0]["body"].clone();
    write(&claire, "terms/fr", "Hers").await;
    let mine = json!({ "body": "Mine", "before": before });
    let refusal = refused(&ada, "PUT", draft, mine).await;
    assert_eq!(refusal, told(409, "legal_text_changed"));
}

#[sqlx::test(migrations = false)]
async fn signing_up_while_another_version_comes(pool: PgPool) {
    let (_, guest, ada) = published(&pool).await;
    // Someone publishes, and has not finished.
    let mut tx = pool.begin().await.unwrap();
    for query in [
        "UPDATE system.legal_documents SET revision = revision + 1",
        "INSERT INTO system.legal_versions (document, number, asks, texts, published_by)
         SELECT document, 2, false, texts, published_by FROM system.legal_versions",
    ] {
        sqlx::query(query).execute(&mut *tx).await.unwrap();
    }
    let asked = tokio::spawn({
        let guest = with(&guest, &json!({ "token": "" }));
        async move { refused(&guest, "POST", SIGN_UP, account("Claire", accepted(1))).await }
    });
    tokio::time::sleep(std::time::Duration::from_millis(700)).await;
    assert!(!asked.is_finished());
    tx.commit().await.unwrap();
    assert_eq!(asked.await.unwrap(), told(409, "terms_outdated"));
    assert_eq!(ada.get(SETTINGS).await.1["people"], 1);
}

#[sqlx::test(migrations = false)]
async fn programs_do_not_wait_for_the_terms(pool: PgPool) {
    let db = db(&pool).await;
    let app = agents::app(&db);
    let (id, ada) = tenant(&db, &app, "Norélia", "ada@example.com").await;
    let email = "ada@example.com";
    auth::set_crm_administrator(&db, email, true).await.unwrap();
    let reading = profile(&ada, "Reading", &["accounts.read"]).await;
    let (site, _) = key(&ada, "Site web", &reading).await;
    let agent = agents::connected(&ada, &agents::claude(&app).await, &reading).await;
    let mut software = guest(&app);
    software.token = create_token(&db, id, "test").await.unwrap().secret;

    publish_terms(&ada).await;
    assert_eq!(ada.get("/accounts").await.0, 403);
    assert_eq!(site.get("/v1/views").await.0, 200);
    assert_eq!(agents::status(&app, &agent).await, 200);
    assert_eq!(software.get("/accounts").await.0, 200);
}

#[sqlx::test(migrations = false)]
async fn messages_still_come_in(pool: PgPool) {
    let (norelia, _, recette) = ready(&pool).await;
    let made = service(&recette, "Boutique Paris", json!({})).await;
    give(&recette, &made, SECRET).await;
    let shop = Shop::of(&recette, &made, SECRET).await;
    let whole = Client {
        app: norelia.client.app.clone(),
        token: norelia.client.token.clone(),
        tenant: None,
    };
    publish_terms(&whole).await;
    assert_eq!(recette.get("/accounts").await.0, 403);
    shop.kept(ORDER).await;
}

#[sqlx::test(migrations = false)]
async fn a_tenant_cannot_take_the_addresses_of_the_texts(pool: PgPool) {
    let (db, _, _) = installed(&pool).await;
    for name in ["Mentions légales", "Conditions d'utilisation"] {
        let made = auth::create_tenant(&db, name, None, crm_kernel::culture::Culture::DEFAULT);
        let id: Uuid = made.await.unwrap().id;
        let slug: String = sqlx::query_scalar("SELECT slug FROM system.tenants WHERE id = $1")
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert!(!["mentions-legales", "conditions-utilisation"].contains(&&*slug));
    }
}
