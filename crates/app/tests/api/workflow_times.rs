//! How long the records stay at their steps, and those that stay there for too long.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::batches::open;
use crate::common::{Client, db, inside};
use crate::exports::cells;
use crate::modules::{refusal, why};
use crate::objects::{close, field, id, schema_of};
use crate::widgets::{add as add_widget, widget};
use crate::workflow_actions::{
    SUPPORT, TICKET, account, at, button, followed, labels, passages, press, ready, settle, step,
};

const INSTALLATION: &str = "/workflows/support/installation";
const PAGES: &str = "/widgets/pages";
const SCREEN: &str = "/widgets/screens/m_support:page:follow_up";
const STEP: &str = "workflow.support.installation.step";
const SINCE: &str = "workflow.support.installation.since";
const LATE: &str = "workflow.support.installation.late";
const AT_QUOTE: &str = "workflow.support.installation.time.quote";

/// A quote is normal up to some days, and can be sent back.
fn quoting(key: &str, days: Option<i64>) -> Value {
    let mut quote = step(
        "quote",
        "Devis",
        json!([button("Renvoyer", "new"), button("Finir", "done")]),
    );
    if let Some(days) = days {
        quote["normal"] = json!({ "amount": days, "unit": "day" });
    }
    json!({ "key": key, "labels": labels("Installation"), "object": "account",
        "definition": { "starts": [{ "event": "account.created" }], "steps": [
            step("new", "À qualifier", json!([button("Chiffrer", "quote")])),
            quote,
            step("done", "Terminé", json!([])),
        ] } })
}

/// As if it had come to its step some days before.
async fn earlier(company: &PgPool, account: &str, days: i32) {
    let mut tx = company.begin().await.unwrap();
    for sql in [
        "ALTER TABLE workflows.instances DISABLE TRIGGER USER",
        "ALTER TABLE workflows.instances ENABLE TRIGGER USER",
    ] {
        sqlx::query(sql).execute(&mut *tx).await.unwrap();
        if sql.contains("DISABLE") {
            sqlx::query(
                "UPDATE workflows.instances SET
                     entered_at = entered_at - make_interval(days => $2),
                     arrived_at = arrived_at - make_interval(days => $2)
                 WHERE record_id = $1::uuid",
            )
            .bind(account)
            .bind(days)
            .execute(&mut *tx)
            .await
            .unwrap();
        }
    }
    tx.commit().await.unwrap();
}

/// How many times each record was told as late.
async fn told(client: &Client, account: &str) -> usize {
    let passages = passages(client, &format!("/accounts/{account}")).await;
    let late = passages.iter().filter(|(kind, ..)| kind == "overdue");
    late.count()
}

async fn measures(client: &Client, account: &str) -> Value {
    let columns = [STEP, SINCE, LATE, AT_QUOTE].join(",");
    let path = format!("/views/account/measures?ids={account}&columns={columns}");
    client.ok("GET", &path, Value::Null).await[account].clone()
}

fn days(value: &Value) -> i64 {
    #[expect(clippy::cast_possible_truncation)]
    let whole = value.as_f64().unwrap().round() as i64;
    whole
}

async fn listed(client: &Client, query: &str) -> Vec<String> {
    let page = client
        .ok("GET", &format!("/accounts?{query}"), Value::Null)
        .await;
    let items = page["items"].as_array().unwrap().iter();
    items
        .map(|one| one["name"].as_str().unwrap().to_owned())
        .collect()
}

#[sqlx::test(migrations = false)]
async fn a_record_that_stays_too_long_is_told_once_and_stays_there(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    recette
        .ok("POST", SUPPORT, quoting("installation", Some(5)))
        .await;
    close(&recette).await;
    let company = inside(&pool, "Recette").await;
    let acme = account(&recette, "ACME", None).await;
    settle(&db).await;
    assert_eq!(press(&recette, &acme, 0).await.0, 204);
    earlier(&company, &acme, 4).await;
    settle(&db).await;
    assert_eq!(told(&recette, &acme).await, 0);
    let shown = followed(&recette, "account", &acme).await;
    assert_eq!(shown["workflows"][0]["limit"]["is_late"], false);

    earlier(&company, &acme, 5).await;
    settle(&db).await;
    settle(&db).await;
    assert_eq!(told(&recette, &acme).await, 1);
    assert_eq!(at(&recette, &acme).await, "quote");
    let shown = followed(&recette, "account", &acme).await;
    assert_eq!(shown["workflows"][0]["limit"]["is_late"], true);
    let found = measures(&recette, &acme).await;
    assert_eq!(found[STEP], "quote");
    assert_eq!(found[LATE], true);
    assert_eq!(days(&found[SINCE]), 9);

    // It comes back there: « since » starts again, the total goes on, and it can be told again.
    assert_eq!(press(&recette, &acme, 0).await.0, 204);
    assert_eq!(press(&recette, &acme, 0).await.0, 204);
    let found = measures(&recette, &acme).await;
    assert_eq!((days(&found[SINCE]), days(&found[AT_QUOTE])), (0, 9));
    assert_eq!(found[LATE], false);
    let shown = followed(&recette, "account", &acme).await;
    let stays = shown["workflows"][0]["stays"].as_array().unwrap().iter();
    let stays: Vec<_> = stays.map(|stay| stay["step"].as_str().unwrap()).collect();
    assert_eq!(stays, ["new", "quote", "new", "quote"]);
    earlier(&company, &acme, 6).await;
    settle(&db).await;
    assert_eq!(told(&recette, &acme).await, 2);

    // Nobody waits for it any more.
    assert_eq!(press(&recette, &acme, 1).await.0, 204);
    let found = measures(&recette, &acme).await;
    assert_eq!(found[SINCE], Value::Null);
    assert_eq!(found[LATE], false);
}

#[sqlx::test(migrations = false)]
async fn a_limit_that_changes_counts_for_those_that_are_there(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let made = recette
        .ok("POST", SUPPORT, quoting("installation", None))
        .await;
    close(&recette).await;
    let company = inside(&pool, "Recette").await;
    let acme = account(&recette, "ACME", None).await;
    let old = account(&recette, "Ancienne", None).await;
    settle(&db).await;
    for one in [&acme, &old] {
        assert_eq!(press(&recette, one, 0).await.0, 204);
        earlier(&company, one, 30).await;
    }
    recette
        .ok("POST", &format!("/accounts/{old}/archive"), Value::Null)
        .await;
    settle(&db).await;
    assert_eq!(told(&recette, &acme).await, 0);
    assert_eq!(measures(&recette, &acme).await[LATE], false);

    open(&recette).await;
    let mut limited = quoting("installation", Some(5));
    let update = |workflow: &Value| {
        json!({ "version": made["version"], "labels": workflow["labels"],
                "definition": workflow["definition"] })
    };
    // Longer than the expiration, it would never be told.
    let mut never = limited.clone();
    never["definition"]["steps"][1]["expiration"] =
        json!({ "after": { "amount": 3, "unit": "day" }, "to": "done" });
    let refused = recette.send("PUT", INSTALLATION, update(&never)).await;
    let path = "definition.steps[1].normal.amount";
    assert_eq!(why(&refused), refusal(422, path, "normal_after_expiration"));
    limited["definition"]["steps"][2]["normal"] = json!({ "amount": 3, "unit": "day" });
    let refused = recette.send("PUT", INSTALLATION, update(&limited)).await;
    let path = "definition.steps[2].normal.amount";
    assert_eq!(why(&refused), refusal(422, path, "never_late"));

    let limited = quoting("installation", Some(5));
    recette.ok("PUT", INSTALLATION, update(&limited)).await;
    close(&recette).await;
    settle(&db).await;
    // It still follows the version that had no limit.
    assert_eq!(told(&recette, &acme).await, 1);
    assert_eq!(measures(&recette, &acme).await[LATE], true);
    // Nobody works on what is archived.
    assert_eq!(told(&recette, &old).await, 0);

    // Another version, at the same step: it goes on.
    let shown = followed(&recette, "account", &acme).await;
    let one = &shown["workflows"][0];
    let path = format!("/workflows/instances/{}/move", id(one));
    let body = json!({ "step": one["step"], "entered_at": one["entered_at"], "version": 2,
                       "to": "quote", "reason": "Essai" });
    let moved = recette.send("POST", &path, body).await;
    assert!(moved.0.is_success(), "{moved:?}");
    settle(&db).await;
    assert_eq!(told(&recette, &acme).await, 1);
    assert_eq!(days(&measures(&recette, &acme).await[SINCE]), 30);
    let shown = followed(&recette, "account", &acme).await;
    let stays = shown["workflows"][0]["stays"].as_array().unwrap().len();
    assert_eq!(stays, 2);
}

#[sqlx::test(migrations = false)]
async fn lists_guards_and_widgets_have_these_times(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let workflow = quoting("installation", Some(5));
    recette.ok("POST", SUPPORT, workflow.clone()).await;
    let condition = json!({ "type": "field", "field": SINCE, "is": "above", "value": 7 });
    let guard = json!({ "labels": labels("Plus de 7 jours"), "object": "account",
        "definition": { "matching": "all", "conditions": [condition] } });
    let guard = recette.ok("POST", "/guards", guard).await;
    let at_quote = json!({ "type": "field", "field": STEP, "is": "is", "value": "quote" });
    let at_quote = json!({ "labels": labels("Au devis"), "object": "account",
        "definition": { "matching": "all", "conditions": [at_quote] } });
    recette.ok("POST", "/guards", at_quote).await;
    let places = json!({ "step": [{ "type": "information", "key": STEP }] });
    let times = widget(
        "Temps",
        "step_times",
        "account",
        json!({ "places": places }),
    );
    let times = add_widget(&recette, times).await;
    // Another workflow has times of its own, that the list of a page can show.
    let mut handling = quoting("handling", Some(2));
    handling["object"] = json!(TICKET);
    handling["labels"] = labels("Traitement");
    handling["definition"]["starts"] = json!([{ "event": format!("{TICKET}.created") }]);
    recette.ok("POST", SUPPORT, handling).await;
    let page = json!({ "key": "follow_up", "labels": labels("Suivi") });
    recette.ok("POST", &format!("{PAGES}/support"), page).await;
    let page = recette.ok("GET", PAGES, Value::Null).await;
    let page = page.as_array().unwrap()[0].clone();
    let layout = recette
        .ok("GET", &format!("{SCREEN}/layout"), Value::Null)
        .await;
    let content = json!([
        { "type": "widget", "key": "times", "widget": times["key"], "path": [], "from": "account" },
        { "type": "list", "key": "tickets", "object": TICKET,
          "columns": ["workflow.support.handling.late", "workflow.support.handling.time.quote"] },
    ]);
    let sections =
        json!([{ "key": "top", "width": "full", "arrangement": "top", "content": content }]);
    let input = json!({
        "version": page["version"], "labels": page["labels"], "in_menu": page["in_menu"],
        "follows": page["follows"], "roles": page["roles"],
        "layout": { "version": layout["version"], "sections": sections },
    });
    let path = format!("{PAGES}/support/follow_up");
    recette.ok("PUT", &path, input).await;
    let refused = recette
        .send("DELETE", "/workflows/support/handling", Value::Null)
        .await;
    assert_eq!(refused.0, 409, "{refused:?}");

    // What they look at cannot go away.
    let refused = recette.send("DELETE", INSTALLATION, Value::Null).await;
    assert_eq!(refused.0, 409, "{refused:?}");
    let mut shorter = workflow.clone();
    let steps = shorter["definition"]["steps"].as_array_mut().unwrap();
    steps.remove(1);
    steps[0]["transitions"] = json!([button("Finir", "done")]);
    let body =
        json!({ "version": 1, "labels": shorter["labels"], "definition": shorter["definition"] });
    let refused = recette.send("PUT", INSTALLATION, body).await;
    assert_eq!(refused.0, 409, "{refused:?}");
    close(&recette).await;

    let company = inside(&pool, "Recette").await;
    let fresh = account(&recette, "Nouvelle", None).await;
    let short = account(&recette, "Courte", None).await;
    let long = account(&recette, "Longue", None).await;
    settle(&db).await;
    for (one, days) in [(&short, 2), (&long, 10)] {
        assert_eq!(press(&recette, one, 0).await.0, 204);
        earlier(&company, one, days).await;
    }
    earlier(&company, &fresh, 1).await;

    let by_time = format!("sort={SINCE}&descending=true");
    assert_eq!(
        listed(&recette, &by_time).await,
        ["Longue", "Courte", "Nouvelle"]
    );
    let by_time = format!("sort={SINCE}");
    assert_eq!(
        listed(&recette, &by_time).await,
        ["Nouvelle", "Courte", "Longue"]
    );
    assert_eq!(listed(&recette, &format!("{LATE}=true")).await, ["Longue"]);
    assert_eq!(
        listed(&recette, &format!("{STEP}=quote&sort={SINCE}")).await,
        ["Courte", "Longue"]
    );
    let met = format!("guard={}", guard["key"].as_str().unwrap());
    assert_eq!(listed(&recette, &met).await, ["Longue"]);

    let view = recette.ok("GET", "/views/account", Value::Null).await;
    let keys = |of: &str| -> Vec<String> {
        let all = view[of].as_array().unwrap().iter();
        let measured = all.filter(|one| !one["measured"].is_null());
        measured
            .map(|one| one["key"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(keys("columns"), [STEP, SINCE]);
    assert!(keys("more").contains(&AT_QUOTE.to_owned()));
    let path = format!("/views/account/export?sort=-{SINCE}");
    let cells = cells(&recette, &path, &[]).await;
    let header = cells[0].iter().map(ToString::to_string);
    let since = header
        .into_iter()
        .position(|name| name == "À cette étape depuis (jours)")
        .unwrap();
    let first = cells[1][since].to_string().parse::<f64>().unwrap();
    assert!((first - 10.0).abs() < 0.1, "{first}");

    let path = &format!("{SCREEN}/data/times");
    let data = recette.ok("GET", path, Value::Null).await;
    let rows = data["rows"].as_array().unwrap();
    let quote = rows.iter().find(|row| row["values"][0] == "quote").unwrap();
    assert_eq!(days(&quote["values"][1]), 6);
    assert_eq!(days(&quote["values"][2]), 10);
}

#[sqlx::test(migrations = false)]
async fn a_calculated_field_follows_the_steps(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    recette
        .ok("POST", SUPPORT, quoting("installation", Some(5)))
        .await;
    let long = json!({ "type": "field", "field": STEP, "is": "is", "value": "quote" });
    let guard = json!({ "labels": labels("Au devis"), "object": "account",
        "definition": { "matching": "all", "conditions": [long] } });
    let guard = recette.ok("POST", "/guards", guard).await;
    let fields = schema_of(&recette, "accounts").await;
    let read = |key: &str| json!({ "kind": "field", "key": key });
    let number = |value: &str| json!({ "kind": "number", "value": value });
    let chosen = json!({ "kind": "if", "when": { "kind": "guard", "guard": guard["key"] },
                         "then": [number("1")], "otherwise": [number("0")] });
    for (key, kind, formula) in [
        ("spent", "number", json!([read(AT_QUOTE)])),
        ("late", "boolean", json!([read(LATE)])),
        ("quoted", "number", json!([chosen])),
    ] {
        let mut calculated = field(key, key, kind);
        calculated["formula"] = formula;
        recette.ok("POST", &fields, calculated).await;
    }
    let choices = recette
        .ok("GET", "/schemas/formulas/accounts", Value::Null)
        .await;
    let choices = choices["fields"].as_array().unwrap().iter();
    let measured = choices.filter(|one| one["key"].as_str().unwrap().starts_with("workflow."));
    // Only of the record itself, though an account leads to another one.
    assert!(measured.clone().count() >= 3);
    assert!(measured.clone().all(|one| one["link"].is_null()));
    let mut names = measured.map(|one| one["labels"]["fr"].as_str().unwrap());
    assert!(names.any(|name| name == "À cette étape depuis (jours)"));
    let mut shorter = quoting("installation", None);
    shorter["definition"]["steps"]
        .as_array_mut()
        .unwrap()
        .remove(1);
    shorter["definition"]["steps"][0]["transitions"] = json!([button("Finir", "done")]);
    let body =
        json!({ "version": 1, "labels": shorter["labels"], "definition": shorter["definition"] });
    let refused = recette.send("PUT", INSTALLATION, body).await;
    assert_eq!(why(&refused).2, "setting_used", "{refused:?}");
    close(&recette).await;

    let company = inside(&pool, "Recette").await;
    let acme = account(&recette, "ACME", None).await;
    settle(&db).await;
    let path = format!("/accounts/{acme}");
    let now = async || recette.ok("GET", &path, Value::Null).await["extended"].clone();
    let found = now().await;
    assert_eq!(found["spent"], Value::Null);
    assert_eq!((&found["late"], days(&found["quoted"])), (&json!(false), 0));
    assert_eq!(press(&recette, &acme, 0).await.0, 204);
    settle(&db).await;
    let found = now().await;
    assert_eq!((days(&found["spent"]), days(&found["quoted"])), (0, 1));

    // Nothing happened to it, but the day is another one.
    earlier(&company, &acme, 8).await;
    for change in [
        "UPDATE schemas.calculation SET day = day - 1",
        "UPDATE schemas.computed SET signature = ''",
    ] {
        sqlx::query(change).execute(&company).await.unwrap();
    }
    settle(&db).await;
    let found = now().await;
    assert_eq!((days(&found["spent"]), &found["late"]), (8, &json!(true)));
}
