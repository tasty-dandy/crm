//! The outside services that a workflow calls when a record enters a step or leaves it.

use std::time::Duration;

use axum::http::StatusCode;
use chrono::{DateTime, Utc};
use crm_kernel::Db;
use crm_kernel::auth::{Oidc, OidcConfig};
use crm_kernel::events::Dispatcher;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool};

use crate::backups::join_as;
use crate::batches::open;
use crate::common::{Client, db, inside, secret_key};
use crate::copies::{Company, count};
use crate::modules::{MODULES, change, module, refusal, why};
use crate::objects::{close, id};
use crate::services::{KEY, Site, Trouble, deliver, sms};
use crate::workflow_actions::{
    SUPPORT, TICKET, TICKETS, account, at, button, constant, copy, create, followed, labels, made,
    press, ready, step,
};

pub const SMS: &str = "m_postal:send_sms";

/// What handles the events and calls the services, as the server does.
pub fn server(db: &Db) -> Dispatcher {
    let config = OidcConfig {
        public_url: "https://crm.example.com".to_owned(),
        secret_key: secret_key(),
        allow_private_network: true,
    };
    let registry = crm_app::registry().unwrap();
    registry
        .dispatcher(db.clone())
        .calling(&Oidc::new(config).unwrap())
}

pub async fn settle(db: &Db) {
    server(db).run_pending().await.unwrap();
}

fn send(key: &str, message: Value) -> Value {
    json!({ "key": key, "service": SMS, "context": {},
            "values": { "number": constant(json!("0601020304")), "message": message } })
}

/// « Lancer » sends a text, then makes a ticket. « Clôturer » sends another one.
fn installation() -> Value {
    let mut running = step("running", "En cours", json!([button("Clôturer", "closed")]));
    let folder = json!({ "extended.folder": copy("record.extended.folder") });
    running["actions"] = json!([
        send("tell", copy("record.fields.name")),
        create("ticket", TICKET, "Livrer la tireuse", folder),
    ]);
    running["exit_actions"] = json!([send("thank", constant(json!("Merci")))]);
    json!({ "key": "installation", "labels": labels("Installation"), "object": "account",
        "definition": {
            "starts": [{ "event": "account.created" }],
            "steps": [step("ready", "À préparer", json!([button("Lancer", "running")])),
                      running, step("closed", "Clôturé", json!([]))],
        } })
}

/// The module « Support » needs the one of the service. `live`: the test really calls it.
pub async fn set(pool: &PgPool, db: &Db, live: bool) -> (Company, Client, Site, Value) {
    let (norelia, recette) = ready(db).await;
    let site = Site::start(pool).await;
    let postal = module("postal", "Adresses postales", &["base"]);
    recette.ok("POST", MODULES, postal).await;
    site.contract(&recette, "postal", "Site", &site.url).await;
    let service = recette.ok("POST", "/services", sms()).await;
    let path = format!("/services/{}", id(&service));
    let key = json!({ "access_key": KEY });
    recette.ok("PUT", &format!("{path}/key"), key).await;
    if live {
        let live = json!({ "live": true });
        recette.ok("PUT", &format!("{path}/live"), live).await;
    }
    let needs = change("Support", &["base", "postal"]);
    let path = format!("{MODULES}/support");
    recette.ok("PUT", &path, needs).await;
    recette.ok("POST", SUPPORT, installation()).await;
    (norelia, recette, site, service)
}

/// ACME is « À préparer ».
async fn acme(db: &Db, client: &Client, folder: Option<&str>) -> String {
    let acme = account(client, "ACME", folder).await;
    settle(db).await;
    acme
}

async fn waiting(client: &Client, account: &str) -> Vec<Value> {
    let shown = followed(client, "account", account).await;
    shown["calls"].as_array().unwrap().clone()
}

/// What its history tells of the calls, the first one first: what happened, the row then,
/// and who did it.
async fn told(client: &Client, account: &str) -> Vec<(String, Value, Value)> {
    let path = format!("/accounts/{account}/history");
    let history = client.ok("GET", &path, Value::Null).await;
    let events = history.as_array().unwrap().iter().rev();
    let events = events.filter_map(|event| {
        let kind = event["kind"].as_str()?.strip_prefix("workflow_call.")?;
        let after = event["changes"][0]["after"].clone();
        Some((kind.to_owned(), after, event.clone()))
    });
    events.collect()
}

/// The next attempts are due then, whatever the time that the test takes.
async fn due(company: &PgPool, minutes: i32) {
    let sql = "UPDATE workflows.waiting_calls
               SET next_attempt_at = now() + make_interval(mins => $1)";
    sqlx::query(sql)
        .bind(minutes)
        .execute(company)
        .await
        .unwrap();
}

pub fn trouble(site: &Site, trouble: Option<Trouble>) {
    *site.trouble.lock().unwrap() = trouble;
}

/// The ids that the site received, in order.
pub fn ids(site: &Site) -> Vec<String> {
    let received = site.received.lock().unwrap();
    let of = |headers: &String| {
        let (_, rest) = headers.split_once("\"idempotency-key\": \"").unwrap();
        rest.split('"').next().unwrap().to_owned()
    };
    received
        .iter()
        .map(|(_, _, headers, _)| of(headers))
        .collect()
}

pub fn bodies(site: &Site) -> Vec<Value> {
    let received = site.received.lock().unwrap();
    let bodies = received.iter();
    bodies
        .map(|(.., body)| serde_json::from_str(body).unwrap())
        .collect()
}

#[sqlx::test(migrations = false)]
async fn a_service_is_called_once_the_passage_is_saved(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette, site, _) = set(&pool, &db, true).await;
    let role = json!({ "name": "Ventes", "permissions": ["accounts.write"] });
    let role = recette.ok("POST", "/roles", role).await;
    let hugo = join_as(&recette, "hugo", &role["id"]).await;
    close(&recette).await;
    let acme = acme(&db, &hugo, Some("D-7")).await;

    // Whoever presses does not wait for the service: all the rest is done already.
    assert_eq!(press(&hugo, &acme, 0).await.0, 204);
    assert_eq!(site.calls(), 0);
    assert_eq!(at(&hugo, &acme).await, "running");
    assert_eq!(made(&recette, TICKETS).await.len(), 1);
    let calls = waiting(&hugo, &acme).await;
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0]["service"]["fr"], "Envoyer un SMS");
    assert_eq!(
        (&calls[0]["failed_at"], &calls[0]["reason"]),
        (&Value::Null, &Value::Null)
    );

    settle(&db).await;
    let sent = json!({ "to": "0601020304", "text": "ACME" });
    assert_eq!(bodies(&site), [sent]);
    assert_eq!(ids(&site), [id(&calls[0])]);
    // No transaction was open while it answered.
    assert_eq!(*site.waiting.lock().unwrap(), 0);
    assert_eq!(waiting(&hugo, &acme).await, [] as [Value; 0]);
    let history = told(&hugo, &acme).await;
    assert_eq!(history.len(), 1);
    let (kind, call, event) = &history[0];
    assert_eq!(kind, "done");
    assert_eq!(call["labels"]["fr"], "Installation");
    assert_eq!(call["step"]["fr"], "En cours");
    assert_eq!(call["service"]["fr"], "Envoyer un SMS");
    assert_eq!(
        (&call["moment"], &call["example"]),
        (&json!("enter"), &json!(false))
    );
    // The system did it, because of Hugo.
    assert_eq!(event["actor"], "system:workflows");
    assert_eq!(event["origin_name"], "hugo");

    // The same on leaving the step.
    assert_eq!(press(&hugo, &acme, 0).await.0, 204);
    assert_eq!(at(&hugo, &acme).await, "closed");
    assert_eq!(site.calls(), 1);
    settle(&db).await;
    assert_eq!(bodies(&site)[1]["text"], "Merci");
    assert_eq!(told(&hugo, &acme).await[1].1["moment"], "exit");
    settle(&db).await;
    assert_eq!(site.calls(), 2);
}

#[sqlx::test(migrations = false)]
async fn no_service_is_called_if_another_action_fails(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette, site, _) = set(&pool, &db, true).await;
    close(&recette).await;
    let company = inside(&pool, "Recette").await;
    // The ticket comes after the call, and lacks its folder.
    let acme = acme(&db, &recette, None).await;
    let answer = press(&recette, &acme, 0).await;
    assert_eq!(why(&answer), refusal(409, "-", "action_failed"));
    settle(&db).await;
    assert_eq!(at(&recette, &acme).await, "ready");
    assert_eq!(site.calls(), 0);
    assert_eq!(count(&company, "workflows.calls").await, 0);
    assert_eq!(count(&company, "workflows.waiting_calls").await, 0);
}

#[sqlx::test(migrations = false)]
async fn a_service_that_does_not_answer_is_called_again(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette, site, _) = set(&pool, &db, true).await;
    let role = json!({ "name": "Lecture", "permissions": ["accounts.read"] });
    let role = recette.ok("POST", "/roles", role).await;
    let lea = join_as(&recette, "lea", &role["id"]).await;
    close(&recette).await;
    let company = inside(&pool, "Recette").await;
    let acme = acme(&db, &recette, Some("D-7")).await;

    trouble(&site, Some(Trouble::Silent));
    press(&recette, &acme, 0).await;
    settle(&db).await;
    assert_eq!(at(&recette, &acme).await, "running");
    assert_eq!(made(&recette, TICKETS).await.len(), 1);
    let call = waiting(&lea, &acme).await.remove(0);
    assert_eq!(call["reason"], json!({ "reason": "service_silent" }));
    assert!(call["failed_at"].is_string());
    let next: DateTime<Utc> = call["next_attempt_at"].as_str().unwrap().parse().unwrap();
    let failed: DateTime<Utc> = call["failed_at"].as_str().unwrap().parse().unwrap();
    assert_eq!((next - failed).num_seconds(), 10);
    // Not before.
    due(&company, 5).await;
    settle(&db).await;
    assert_eq!(site.calls(), 1);

    // As many times as an event. Its history tells each reason once.
    trouble(
        &site,
        Some(Trouble::Refuses(StatusCode::SERVICE_UNAVAILABLE)),
    );
    for calls in 2..=6 {
        assert!(waiting(&recette, &acme).await[0]["next_attempt_at"].is_string());
        due(&company, 0).await;
        settle(&db).await;
        assert_eq!(site.calls(), calls);
    }
    let call = waiting(&recette, &acme).await.remove(0);
    let refused = json!({ "reason": "service_refuses", "status": 503 });
    assert_eq!(call["reason"], refused);
    assert_eq!(call["next_attempt_at"], Value::Null);
    let history = told(&recette, &acme).await;
    let kinds: Vec<_> = history.iter().map(|(kind, ..)| kind.as_str()).collect();
    assert_eq!(kinds, ["failed", "failed"]);
    assert_eq!(history[1].1["reason"], refused);
    due(&company, 0).await;
    settle(&db).await;
    assert_eq!(site.calls(), 6);

    // Someone who can change the record asks for it.
    let retry = format!("/workflows/calls/{}/retry", id(&call));
    assert_eq!(lea.status("POST", &retry, Value::Null).await, 403);
    trouble(&site, None);
    recette.ok("POST", &retry, Value::Null).await;
    settle(&db).await;
    assert_eq!(site.calls(), 7);
    assert_eq!(waiting(&recette, &acme).await, [] as [Value; 0]);
    let history = told(&recette, &acme).await;
    assert_eq!(history[2].0, "done");
    assert_eq!(history[2].1["reason"], Value::Null);
    // It was the same call each time.
    assert!(ids(&site).iter().all(|one| one == id(&call)));
    // Once it went through, asking again does nothing.
    recette.ok("POST", &retry, Value::Null).await;
    settle(&db).await;
    assert_eq!(site.calls(), 7);
}

#[sqlx::test(migrations = false)]
async fn a_passage_calls_its_service_once(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette, site, _) = set(&pool, &db, true).await;
    close(&recette).await;
    let company = inside(&pool, "Recette").await;
    let mut all = Vec::new();
    for rank in 0..5 {
        all.push(account(&recette, &format!("Client {rank}"), Some("D-7")).await);
    }
    settle(&db).await;
    for one in &all {
        assert_eq!(press(&recette, one, 0).await.0, 204);
    }
    // Several servers at work, started and stopped meanwhile.
    let (one, other) = (server(&db).start(), server(&db).start());
    let (a, b) = (server(&db), server(&db));
    let (a, b) = tokio::join!(a.run_pending(), b.run_pending());
    a.unwrap();
    b.unwrap();
    one.stop().await;
    other.stop().await;
    let after = server(&db).start();
    settle(&db).await;
    after.stop().await;
    assert_eq!(count(&company, "workflows.waiting_calls").await, 0);
    let mut sent = ids(&site);
    sent.sort();
    sent.dedup();
    assert_eq!((sent.len(), site.calls()), (5, 5));

    // A server is cut while the service answers: nobody else calls it at once.
    let acme = acme(&db, &recette, Some("D-7")).await;
    trouble(&site, Some(Trouble::Silent));
    press(&recette, &acme, 0).await;
    let cut = tokio::spawn({
        let server = server(&db);
        async move { server.run_pending().await }
    });
    while site.calls() == 5 {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    cut.abort();
    assert!(cut.await.is_err());
    trouble(&site, None);
    settle(&db).await;
    let retry = format!(
        "/workflows/calls/{}/retry",
        id(&waiting(&recette, &acme).await[0])
    );
    recette.ok("POST", &retry, Value::Null).await;
    settle(&db).await;
    assert_eq!(site.calls(), 6);
    // Then another one takes over. The site can tell that it is the same call.
    sqlx::query("UPDATE workflows.waiting_calls SET claimed_until = now()")
        .execute(&company)
        .await
        .unwrap();
    settle(&db).await;
    settle(&db).await;
    let sent = ids(&site);
    assert_eq!(sent.len(), 7);
    assert_eq!(sent[5], sent[6]);
    let history = told(&recette, &acme).await;
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].0, "done");
}

#[sqlx::test(migrations = false)]
async fn the_module_needs_the_one_of_the_service(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette, _, service) = set(&pool, &db, true).await;
    let support = format!("{MODULES}/support");
    let service = format!("/services/{}", id(&service));
    let used = |answer: &(StatusCode, Value), reason: &str| {
        assert_eq!(why(answer), refusal(409, "-", reason));
        assert_eq!(
            answer.1["error"]["used_by"][0]["labels"]["fr"],
            "Installation"
        );
    };
    // Neither the module nor the service go away without naming the workflow.
    let alone = change("Support", &["base"]);
    let answer = recette.send("PUT", &support, alone.clone()).await;
    assert_eq!(why(&answer), refusal(409, "needs.postal", "module_in_use"));
    let told = &answer.1["error"]["uses"];
    assert!(told.to_string().contains("Installation"), "{told}");
    used(
        &recette.send("DELETE", &service, Value::Null).await,
        "setting_used",
    );
    let shown = recette.ok("GET", &service, Value::Null).await;
    assert_eq!(shown["used_by"][0]["labels"]["fr"], "Installation");

    let path = format!("{SUPPORT}/installation");
    recette.ok("DELETE", &path, Value::Null).await;
    recette.ok("PUT", &support, alone).await;
    let answer = recette.send("POST", SUPPORT, installation()).await;
    let field = "definition.steps[1].actions[0].service";
    assert_eq!(why(&answer), refusal(422, field, "workflow_out_of_reach"));
    assert_eq!(answer.1["error"]["module"], "postal");
    let both = change("Support", &["base", "postal"]);
    recette.ok("PUT", &support, both).await;
    let mut wrong = installation();
    wrong["definition"]["steps"][1]["actions"][0]["service"] = json!("m_postal:nothing");
    let answer = recette.send("POST", SUPPORT, wrong).await;
    assert_eq!(why(&answer), refusal(422, field, "unknown_service"));
    // What it is given is checked as for the other actions.
    for (message, reason) in [
        (constant(json!("a".repeat(2001))), "too_long"),
        (copy("record.fields.nothing"), "unknown_source"),
    ] {
        let mut wrong = installation();
        wrong["definition"]["steps"][1]["actions"][0]["values"]["message"] = message;
        let answer = recette.send("POST", SUPPORT, wrong).await;
        let field = "definition.steps[1].actions[0].values.message";
        assert_eq!(why(&answer), refusal(422, field, reason));
    }
    recette.ok("POST", SUPPORT, installation()).await;
    close(&recette).await;

    // A record that still follows a version relies on it too.
    acme(&db, &recette, Some("D-7")).await;
    open(&recette).await;
    recette.ok("DELETE", &path, Value::Null).await;
    used(
        &recette.send("DELETE", &service, Value::Null).await,
        "setting_used",
    );
}

#[sqlx::test(migrations = false)]
async fn no_history_has_a_key(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette, site, _) = set(&pool, &db, true).await;
    close(&recette).await;
    let company = inside(&pool, "Recette").await;
    let acme = acme(&db, &recette, Some("D-7")).await;
    trouble(&site, Some(Trouble::Refuses(StatusCode::UNAUTHORIZED)));
    press(&recette, &acme, 0).await;
    settle(&db).await;
    let call = waiting(&recette, &acme).await.remove(0);
    assert_eq!(call["reason"], json!({ "reason": "service_key_refused" }));
    trouble(&site, None);
    due(&company, 0).await;
    settle(&db).await;
    let (.., headers, _) = site.received.lock().unwrap()[1].clone();
    assert!(headers.contains(KEY));

    // Nowhere in the database of the company. What was sent is in no history either.
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT format('%I.%I', n.nspname, c.relname) FROM pg_class c
             JOIN pg_namespace n ON n.oid = c.relnamespace
         WHERE c.relkind = 'r' AND n.nspname NOT IN ('pg_catalog', 'information_schema')",
    )
    .fetch_all(&company)
    .await
    .unwrap();
    assert!(tables.iter().any(|name| name == "workflows.calls_history"));
    for table in tables {
        let has = |text: &str| {
            let sql = format!("SELECT count(*) FROM {table} t WHERE strpos(t::text, '{text}') > 0");
            let company = company.clone();
            async move {
                let found = sqlx::query_scalar::<_, i64>(AssertSqlSafe(sql));
                found.fetch_one(&company).await.unwrap()
            }
        };
        assert_eq!(has(KEY).await, 0, "{table}");
        if table.starts_with("workflows.calls") {
            assert_eq!(has("0601020304").await, 0, "{table}");
        }
    }
    let history = recette
        .ok("GET", &format!("/accounts/{acme}/history"), Value::Null)
        .await;
    assert!(!history.to_string().contains(KEY));
}

#[sqlx::test(migrations = false)]
async fn a_test_calls_like_anything_else_there(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, recette, site, service) = set(&pool, &db, false).await;
    close(&recette).await;
    // Nothing really leaves the test, unless someone says so.
    let acme = acme(&db, &recette, Some("D-7")).await;
    press(&recette, &acme, 0).await;
    settle(&db).await;
    assert_eq!(site.calls(), 0);
    let history = told(&recette, &acme).await;
    assert_eq!(
        (&*history[0].0, &history[0].1["example"]),
        ("done", &json!(true))
    );
    let live = format!("/services/{}/live", id(&service));
    recette.ok("PUT", &live, json!({ "live": true })).await;
    press(&recette, &acme, 0).await;
    settle(&db).await;
    assert_eq!(site.calls(), 1);
    assert_eq!(told(&recette, &acme).await[1].1["example"], false);

    // What waits when the settings change goes on after.
    let quai = account(&recette, "Quai", Some("D-8")).await;
    settle(&db).await;
    press(&recette, &quai, 0).await;
    open(&recette).await;
    settle(&db).await;
    assert_eq!((site.calls(), waiting(&recette, &quai).await.len()), (1, 1));
    close(&recette).await;
    settle(&db).await;
    assert_eq!((site.calls(), waiting(&recette, &quai).await.len()), (2, 0));

    // In the production, an administrator accepted it and gave its key.
    let claire = &norelia.client;
    let shown = claire.ok("GET", "/environments", Value::Null).await;
    let copy = crate::copies::named(&shown, "Recette");
    let number = copy["version"]["number"].as_i64().unwrap();
    let keys = json!({ id(&service): KEY });
    deliver(claire, &copy, number, keys).await;
    let real = account(claire, "ACME", Some("D-7")).await;
    settle(&db).await;
    trouble(&site, Some(Trouble::Refuses(StatusCode::BAD_GATEWAY)));
    press(claire, &real, 0).await;
    settle(&db).await;
    assert_eq!((site.calls(), waiting(claire, &real).await.len()), (3, 1));

    let production = inside(&pool, "Norélia").await;
    due(&production, 60).await;

    // A copy made now has nothing to send of what waits there.
    let other = norelia.copy(norelia.input("Formation")).await;
    let other = norelia.within(&other);
    let formation = inside(&pool, "Formation").await;
    assert_eq!(count(&formation, "workflows.calls").await, 0);
    assert_eq!(count(&formation, "workflows.waiting_calls").await, 0);
    let accounts = other.ok("GET", "/accounts", Value::Null).await;
    for one in accounts["items"].as_array().unwrap() {
        assert_eq!(waiting(&other, id(one)).await, [] as [Value; 0]);
    }
    settle(&db).await;
    assert_eq!(site.calls(), 3);
}

#[sqlx::test(migrations = false)]
async fn how_a_call_went_is_saved_whatever_happens_meanwhile(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette, site, _) = set(&pool, &db, true).await;
    close(&recette).await;
    let acme = acme(&db, &recette, Some("D-7")).await;
    trouble(&site, Some(Trouble::Silent));
    press(&recette, &acme, 0).await;
    // The settings start to change while the site is waited for: the records are locked.
    let calling = settle(&db);
    let opening = async {
        while site.calls() == 0 {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        open(&recette).await;
    };
    tokio::join!(calling, opening);
    let call = waiting(&recette, &acme).await.remove(0);
    assert_eq!(call["reason"]["reason"], "service_silent");
    assert_eq!(told(&recette, &acme).await.len(), 1);
}
