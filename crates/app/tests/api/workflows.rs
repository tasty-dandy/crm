//! The workflows that a tenant sets in its modules, and the records that follow them.

use crm_kernel::Db;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::backups::{BACKUPS, go_back, join_as, put};
use crate::batches::{lines, open, schema};
use crate::common::{Client, db, inside};
use crate::copies::Company;
use crate::modules::{MODULES, change, files, module, refusal, why};
use crate::objects::{DEAL, DEALS, add, close, field, id, object, ready as with_deals};
use crate::removal::apply;
use crate::updates::{ended, update_of};

const WORKFLOWS: &str = "/workflows";
pub const SALES: &str = "/workflows/sales";
const INSTALLATION: &str = "/workflows/sales/installation";

/// Norelia, with a copy being changed whose module « Ventes » has opportunities and can
/// use the accounts, with a guard on each.
pub async fn ready(db: &Db) -> (Company, Value, Client) {
    let (norelia, copy, recette) = with_deals(db).await;
    let sales = format!("{MODULES}/sales");
    recette.ok("PUT", &sales, change("Ventes", &["base"])).await;
    for (name, object, field, is, value) in [
        ("Client", "account", "status", "is", json!("customer")),
        (
            "Grand",
            "account",
            "extended.headcount",
            "above",
            json!(100),
        ),
        ("Signée", DEAL, "name", "contains", json!("signée")),
    ] {
        let condition = json!({ "type": "field", "field": field, "is": is, "value": value });
        let guard = json!({ "labels": { "fr": name }, "object": object,
            "definition": { "matching": "all", "conditions": [condition] } });
        recette.ok("POST", "/guards", guard).await;
    }
    (norelia, copy, recette)
}

fn labels(name: &str) -> Value {
    json!({ "fr": name })
}

fn button(name: &str, to: &str) -> Value {
    json!({ "button": { "labels": labels(name) }, "to": to })
}

fn step(key: &str, name: &str, transitions: Value) -> Value {
    json!({ "key": key, "labels": labels(name), "transitions": transitions })
}

/// From « À préparer » to « Clôturé », on the accounts that are customers.
pub fn installation() -> Value {
    let mut ready = step("ready", "À préparer", json!([button("Lancer", "running")]));
    ready["fields"] = json!(["extended.headcount"]);
    let finish = json!({ "button": { "labels": labels("Clôturer"), "confirm": true },
        "guard": "grand", "otherwise": labels("Il faut plus de 100 personnes."), "to": "closed" });
    json!({ "key": "installation", "labels": labels("Installation"), "object": "account",
        "definition": {
            "starts": [{ "event": "account.created", "guard": "client" },
                       { "event": "account.updated", "guard": "client" }],
            "steps": [ready, step("running", "En cours", json!([finish])),
                      step("closed", "Clôturé", json!([]))],
        } })
}

fn update(version: i64, workflow: &Value) -> Value {
    json!({ "version": version, "labels": workflow["labels"],
            "definition": workflow["definition"] })
}

async fn all(client: &Client) -> Value {
    client.ok("GET", WORKFLOWS, Value::Null).await
}

/// Handles the events that are waiting, as the program does on its own.
pub async fn settle(db: &Db) {
    let dispatcher = crm_app::registry().unwrap().dispatcher(db.clone());
    dispatcher.run_pending().await.unwrap();
}

pub async fn account(client: &Client, name: &str, status: &str, headcount: i64) -> String {
    let account = json!({ "name": name, "status": status, "extended": { "headcount": headcount } });
    let made = client.ok("POST", "/accounts", account).await;
    id(&made).to_owned()
}

async fn save(client: &Client, account: &str, status: &str, headcount: i64) {
    let path = format!("/accounts/{account}");
    let before = client.ok("GET", &path, Value::Null).await;
    let account = json!({ "name": before["name"], "status": status,
                          "extended": { "headcount": headcount } });
    let body = json!({ "version": before["version"], "account": account });
    client.ok("PUT", &path, body).await;
}

pub async fn followed(client: &Client, object: &str, record: &str) -> Value {
    let path = format!("{WORKFLOWS}/records/{object}/{record}");
    client.ok("GET", &path, Value::Null).await
}

/// The step of each workflow that an account follows.
pub async fn steps(client: &Client, account: &str) -> Vec<(String, String, i64)> {
    let shown = followed(client, "account", account).await;
    let workflows = shown["workflows"].as_array().unwrap().iter();
    let text = |value: &Value| value.as_str().unwrap().to_owned();
    workflows
        .map(|one| {
            let version = one["version"].as_i64().unwrap();
            (text(&one["labels"]["fr"]), text(&one["step"]), version)
        })
        .collect()
}

fn at(step: &str, version: i64) -> Vec<(String, String, i64)> {
    vec![("Installation".to_owned(), step.to_owned(), version)]
}

/// Presses the button of this rank of a workflow, as the screen does.
pub async fn press(client: &Client, one: &Value, transition: usize) -> (u16, String, String) {
    let path = format!("{WORKFLOWS}/instances/{}/press", id(one));
    let body = json!({ "step": one["step"], "entered_at": one["entered_at"],
                       "transition": transition });
    why(&client.send("POST", &path, body).await)
}

fn done() -> (u16, String, String) {
    refusal(204, "-", "-")
}

/// What the history of a record tells of its workflows, the latest first.
async fn told(client: &Client, path: &str) -> Vec<String> {
    let path = format!("{path}/history");
    let history = client.ok("GET", &path, Value::Null).await;
    let events = history.as_array().unwrap().iter();
    let events = events.filter_map(|event| {
        let kind = event["kind"].as_str()?.strip_prefix("workflow_instance.")?;
        let mut changes = event["changes"].as_array()?.iter();
        let change = changes.find(|change| change["table_name"] == "workflows.instances")?;
        let last = &change["after"]["last"];
        let by = match last["by"]["kind"].as_str()? {
            "event" => format!(
                "{} {}",
                last["by"]["object"]["fr"], last["by"]["labels"]["fr"]
            ),
            _ => last["by"]["labels"]["fr"].to_string(),
        };
        let from = last["from"]["fr"].as_str().unwrap_or("-");
        let line = format!(
            "{kind} {} {from} {} {by}",
            last["workflow"]["fr"], last["to"]["fr"]
        );
        Some(format!(
            "{} {}",
            line.replace('"', ""),
            event["actor_name"].as_str().unwrap_or("-")
        ))
    });
    events.collect()
}

#[sqlx::test(migrations = false)]
async fn a_workflow_is_set_in_its_module(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, _, recette) = ready(&db).await;
    assert_eq!(all(&recette).await, json!([]));

    // The events that tell something of an account, those of its contacts included.
    let events = recette.ok("GET", "/workflows/events", Value::Null).await;
    let mut events = events.as_array().unwrap().iter();
    let added = events
        .find(|one| one["name"] == "contact.account_added")
        .unwrap();
    assert_eq!(added["about"], json!(["contact", "account"]));
    assert_eq!(added["object"]["fr"], "Contact");
    let made = events
        .find(|one| one["name"] == format!("{DEAL}.created"))
        .unwrap();
    assert_eq!(made["about"], json!([DEAL]));

    let made = recette.ok("POST", SALES, installation()).await;
    assert_eq!(made["version"], 1);
    assert_eq!(made["definition"]["multiple"], false);
    let button = &made["definition"]["steps"][0]["transitions"][0]["button"];
    assert_eq!(button["confirm"], false);
    let shown = all(&recette).await;
    assert_eq!(shown[0]["module"], "sales");
    assert_eq!(shown[0]["object"], "account");
    assert_eq!(shown[0]["definition"], made["definition"]);
    assert_eq!(shown[0]["in_progress"], json!([]));
    let batch = recette.ok("GET", "/environments/batch", Value::Null).await;
    assert!(
        lines(&batch).contains(&"added Workflow Installation".to_owned()),
        "{batch}"
    );

    // What to correct, and where. Nothing is saved.
    let first = |field: &str, value: Value| json!([["definition", "steps", "0", field], value]);
    for (change, status, field, reason) in [
        (json!([["key"], ""]), 422, "key", "required"),
        (json!([["key"], "Mise en route"]), 422, "key", "key_format"),
        (
            json!([["key"], "installation"]),
            409,
            "key",
            "workflow_key_taken",
        ),
        (json!([["labels"], {}]), 422, "labels.fr", "required"),
        (
            json!([["labels"], { "fr": "INSTALLATION" }]),
            409,
            "labels.fr",
            "workflow_exists",
        ),
        (
            json!([["object"], "invoice"]),
            422,
            "object",
            "unknown_record_type",
        ),
        (
            json!([["definition", "starts"], []]),
            422,
            "definition.starts",
            "start_missing",
        ),
        (
            json!([["definition", "starts", "0", "event"], ""]),
            422,
            "definition.starts[0].event",
            "required",
        ),
        (
            json!([
                ["definition", "starts", "0", "event"],
                "m_sales:deal.created"
            ]),
            422,
            "definition.starts[0].event",
            "unknown_event",
        ),
        (
            json!([["definition", "starts", "0", "guard"], "signee"]),
            422,
            "definition.starts[0].guard",
            "unknown_guard",
        ),
        (
            first("key", json!("À préparer")),
            422,
            "definition.steps[0].key",
            "key_format",
        ),
        (
            first("fields", json!(["extended.nothing"])),
            422,
            "definition.steps[0].fields[0]",
            "unknown_field",
        ),
        (
            first("transitions", json!([])),
            422,
            "definition.steps[1]",
            "step_out_of_reach",
        ),
        (
            first("transitions", json!([{ "to": "running" }])),
            422,
            "definition.steps[0].transitions[0].event",
            "trigger_missing",
        ),
    ] {
        let mut input = installation();
        input["key"] = "other".into();
        input["labels"] = labels("Autre");
        let mut place = &mut input;
        for name in change[0].as_array().unwrap() {
            let name = name.as_str().unwrap();
            place = match name.parse::<usize>() {
                Ok(rank) => &mut place[rank],
                Err(_) => &mut place[name],
            };
        }
        *place = change[1].clone();
        let answer = recette.send("POST", SALES, input).await;
        assert_eq!(why(&answer), refusal(status, field, reason), "{change}");
    }
    let mut lost = installation();
    lost["key"] = "other".into();
    lost["labels"] = labels("Autre");
    lost["definition"]["steps"][0]["transitions"] = json!([]);
    let answer = recette.send("POST", SALES, lost).await;
    assert_eq!(answer.1["error"]["name"]["fr"], "En cours");
    // The module has to say that it needs what it uses.
    let claims = module("claims", "Réclamations", &[]);
    recette.ok("POST", MODULES, claims).await;
    let answer = recette
        .send("POST", "/workflows/claims", installation())
        .await;
    assert_eq!(
        why(&answer),
        refusal(422, "object", "workflow_out_of_reach")
    );
    assert_eq!(
        recette
            .status("POST", "/workflows/none", installation())
            .await,
        404
    );
    assert_eq!(all(&recette).await.as_array().unwrap().len(), 1);
    let answer = recette
        .send("PUT", &format!("{MODULES}/sales"), change("Ventes", &[]))
        .await;
    assert_eq!(
        answer.1["error"]["uses"][0]["workflow"]["fr"], "Installation",
        "{}",
        answer.1
    );

    // Read by all, changed only with the right, and never in production.
    let role = json!({ "name": "Champs", "permissions": ["schemas.write"] });
    let role = recette.ok("POST", "/roles", role).await;
    let ines = join_as(&recette, "ines", &role["id"]).await;
    let shown = all(&ines).await;
    assert_eq!(shown[0]["key"], "installation");
    // Without the right to see the accounts, nothing tells how many there are.
    assert_eq!(shown[0]["in_progress"], Value::Null);
    let changed = update(1, &installation());
    for (method, path, body) in [
        ("POST", SALES, installation()),
        ("PUT", INSTALLATION, changed.clone()),
        ("DELETE", INSTALLATION, Value::Null),
    ] {
        let answer = ines.send(method, path, body.clone()).await;
        assert_eq!(
            why(&answer),
            refusal(403, "-", "missing_permission"),
            "{method}"
        );
        let answer = norelia.client.send(method, path, body).await;
        assert_eq!(
            why(&answer),
            refusal(409, "-", "settings_locked"),
            "{method}"
        );
    }

    recette.ok("DELETE", INSTALLATION, Value::Null).await;
    assert_eq!(all(&recette).await, json!([]));
    assert_eq!(
        recette.status("DELETE", INSTALLATION, Value::Null).await,
        404
    );
}

#[sqlx::test(migrations = false)]
async fn records_in_progress_finish_on_their_version(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    recette.ok("POST", SALES, installation()).await;
    let role = json!({ "name": "Ventes", "permissions": ["accounts.write"],
                       "scopes": { "accounts.read": "own" } });
    let role = recette.ok("POST", "/roles", role).await;
    let hugo = join_as(&recette, "hugo", &role["id"]).await;
    close(&recette).await;
    let acme = account(&recette, "ACME", "customer", 200).await;
    let quai = account(&recette, "Brasserie du Quai", "customer", 5).await;
    settle(&db).await;
    assert_eq!(steps(&recette, &acme).await, at("ready", 1));
    let shown = all(&recette).await;
    assert_eq!(
        shown[0]["in_progress"],
        json!([{ "version": 1, "records": 2 }])
    );
    // Those of the others are not counted.
    assert_eq!(all(&hugo).await[0]["in_progress"], json!([]));

    // Two people change it: the second one is told, and nothing is lost.
    open(&recette).await;
    let mut second = installation();
    second["definition"]["steps"][0]["transitions"][0]["to"] = "closed".into();
    second["definition"]["steps"]
        .as_array_mut()
        .unwrap()
        .remove(1);
    let saved = recette.ok("PUT", INSTALLATION, update(1, &second)).await;
    assert_eq!(saved["version"], 2);
    let answer = recette
        .send("PUT", INSTALLATION, update(1, &installation()))
        .await;
    assert_eq!(why(&answer), refusal(409, "-", "workflow_changed"));
    assert_eq!(answer.1["error"]["by"], "Claire");
    // The same thing again is no new version.
    let same = recette.ok("PUT", INSTALLATION, update(2, &second)).await;
    assert_eq!(same["version"], 2);

    // The former version still looks at a guard that the new one lacks.
    let guard = recette
        .ok("GET", "/workflows/with_guard/grand", Value::Null)
        .await;
    assert_eq!(guard[0]["labels"]["fr"], "Installation");
    assert_eq!(guard[0]["records"], 2);
    let none = recette
        .ok("GET", "/workflows/with_guard/signee", Value::Null)
        .await;
    assert_eq!(none, json!([]));
    close(&recette).await;

    let new = account(&recette, "Nouveau", "customer", 1).await;
    settle(&db).await;
    assert_eq!(steps(&recette, &new).await, at("ready", 2));
    let shown = all(&recette).await;
    let expected = json!([{ "version": 2, "records": 1 }, { "version": 1, "records": 2 }]);
    assert_eq!(shown[0]["in_progress"], expected);
    for (account, next) in [(&acme, "running"), (&new, "closed")] {
        let shown = followed(&recette, "account", account).await;
        assert_eq!(press(&recette, &shown["workflows"][0], 0).await, done());
        assert_eq!(steps(&recette, account).await[0].1, next);
    }
    // They finish even without the workflow, that still tells what it was.
    open(&recette).await;
    recette.ok("DELETE", INSTALLATION, Value::Null).await;
    close(&recette).await;
    let shown = followed(&recette, "account", &acme).await;
    assert_eq!(press(&recette, &shown["workflows"][0], 0).await, done());
    let shown = followed(&recette, "account", &acme).await;
    assert_eq!(shown["workflows"][0]["step"], "closed");
    assert!(shown["workflows"][0]["ended_at"].is_string());
    assert_eq!(steps(&recette, &quai).await, at("ready", 1));
    let path = format!("/accounts/{acme}");
    assert_eq!(told(&recette, &path).await.len(), 3);
}

/// Names of what refuses a deletion.
fn users_of(answer: &(axum::http::StatusCode, Value)) -> Vec<&str> {
    let users = answer.1["error"]["used_by"].as_array().unwrap().iter();
    users
        .map(|one| one["labels"]["fr"].as_str().unwrap())
        .collect()
}

#[sqlx::test(migrations = false)]
async fn what_a_followed_version_relies_on_stays(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let deals = json!({ "key": "signature", "labels": labels("Signature"), "object": DEAL,
        "definition": { "starts": [{ "event": "m_sales:deal.created" }],
            "steps": [step("draft", "Brouillon", json!([button("Signer", "signed")])),
                      step("signed", "Signée", json!([]))] } });
    recette.ok("POST", SALES, installation()).await;
    recette.ok("POST", SALES, deals).await;
    // A field with a list.
    let fields = format!(
        "/schemas/{}/fields",
        schema(&recette).await.as_str().unwrap()
    );
    let mut size = field("size", "Taille", "list");
    size["new_list"] = json!({ "labels": labels("Tailles"), "tree": false });
    let size = recette.ok("POST", &fields, size).await;
    let mut followed_one = installation();
    followed_one["definition"]["steps"][1]["fields"] = json!(["extended.size"]);
    recette
        .ok("PUT", INSTALLATION, update(1, &followed_one))
        .await;
    close(&recette).await;
    let acme = account(&recette, "ACME", "customer", 200).await;
    let deal = json!({ "name": "Usine", "assigned_user_id": null });
    let deal = recette.ok("POST", DEALS, deal).await;
    settle(&db).await;

    // The workflows no longer use any of these: only the versions still followed do.
    open(&recette).await;
    let mut other = installation();
    other["definition"] = json!({ "starts": [{ "event": "account.created" }],
                                  "steps": [step("only", "Seule", json!([]))] });
    recette.ok("PUT", INSTALLATION, update(2, &other)).await;
    recette
        .ok("DELETE", "/workflows/sales/signature", Value::Null)
        .await;
    let detail = recette
        .ok("GET", fields.trim_end_matches("/fields"), Value::Null)
        .await;
    let mut detail = detail["fields"].as_array().unwrap().iter();
    let headcount = detail.find(|one| one["key"] == "headcount").unwrap();
    let guards = recette.ok("GET", "/guards", Value::Null).await;
    let mut guards = guards.as_array().unwrap().iter();
    let client = guards.find(|one| one["key"] == "client").unwrap();
    let guard = format!("/guards/{}", id(client));
    let list = format!("/schemas/lists/{}", size["list"].as_str().unwrap());
    let object_of = format!("{MODULES}/sales/objects/deal");
    let sales = format!("{MODULES}/sales");
    let size = format!("{fields}/{}", id(&size));
    for path in [&format!("{fields}/{}", id(headcount)), &size, &guard] {
        let answer = recette.send("DELETE", path, Value::Null).await;
        assert_eq!(why(&answer), refusal(409, "-", "setting_used"), "{path}");
        assert!(
            users_of(&answer).contains(&"Installation"),
            "{path}: {}",
            answer.1
        );
    }
    let answer = recette.send("DELETE", &list, Value::Null).await;
    assert_eq!(why(&answer), refusal(409, "-", "list_used"));
    for path in [&object_of, &sales] {
        let answer = recette.send("DELETE", path, Value::Null).await;
        assert_eq!(why(&answer), refusal(409, "-", "setting_used"), "{path}");
        assert_eq!(users_of(&answer), ["Signature"]);
    }
    close(&recette).await;

    // Once finished, the old versions only serve the history.
    let shown = followed(&recette, DEAL, id(&deal)).await;
    assert_eq!(press(&recette, &shown["workflows"][0], 0).await, done());
    for _ in 0..2 {
        let shown = followed(&recette, "account", &acme).await;
        assert_eq!(press(&recette, &shown["workflows"][0], 0).await, done());
    }
    open(&recette).await;
    for path in [&size, &guard, &list, &object_of] {
        recette.ok("DELETE", path, Value::Null).await;
    }
    close(&recette).await;
    let path = format!("/accounts/{acme}");
    assert_eq!(told(&recette, &path).await.len(), 3);
    assert_eq!(steps(&recette, &acme).await, at("closed", 2));
}

#[sqlx::test(migrations = false)]
async fn a_workflow_goes_to_the_other_environments(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette) = ready(&db).await;
    let claire = &norelia.client;
    let base = copy["version"]["number"].as_i64().unwrap();
    recette.ok("POST", SALES, installation()).await;
    close(&recette).await;
    let stored = files(&pool, &norelia).await;
    assert!(stored["modules/sales/workflows.workflows.json"].is_string());
    assert!(stored["settings/workflows.workflows.json"].is_null());
    put(claire, &copy, base + 1).await;
    let there = all(claire).await;
    assert_eq!(there, all(&recette).await);
    assert_eq!(there[0]["version"], 1);

    // The records follow it there, and a new copy has them where they are.
    let acme = account(claire, "ACME", "customer", 200).await;
    settle(&db).await;
    let shown = followed(claire, "account", &acme).await;
    assert_eq!(press(claire, &shown["workflows"][0], 0).await, done());
    let essais = norelia.copy(norelia.input("Essais")).await;
    let essais = norelia.within(&essais);
    assert_eq!(all(&essais).await, all(claire).await);
    assert_eq!(steps(&essais, &acme).await, at("running", 1));
    let shown = followed(&essais, "account", &acme).await;
    assert_eq!(press(&essais, &shown["workflows"][0], 0).await, done());
    assert_eq!(steps(claire, &acme).await, at("running", 1));

    // Nobody follows it in the first copy: its guard can go away there, but not
    // from the production, where a record needs it.
    open(&recette).await;
    recette.ok("DELETE", INSTALLATION, Value::Null).await;
    let guards = recette.ok("GET", "/guards", Value::Null).await;
    let mut guards = guards.as_array().unwrap().iter();
    let grand = guards.find(|one| one["key"] == "grand").unwrap();
    recette
        .ok("DELETE", &format!("/guards/{}", id(grand)), Value::Null)
        .await;
    close(&recette).await;
    let path = update_of(&copy);
    let input = json!({ "version": base + 2, "choices": {} });
    let answer = claire.send("POST", &path, input.clone()).await;
    assert_eq!(why(&answer), refusal(409, "-", "setting_used"));
    assert_eq!(users_of(&answer), ["Installation"]);
    let shown = followed(claire, "account", &acme).await;
    assert_eq!(press(claire, &shown["workflows"][0], 0).await, done());
    claire.ok("POST", &path, input).await;
    let shown = ended(claire).await;
    assert_eq!(shown["update"]["failure"], Value::Null, "{shown}");
    assert_eq!(all(claire).await, json!([]));

    let backups = claire.ok("GET", BACKUPS, Value::Null).await;
    go_back(claire, &backups[0]).await;
    assert_eq!(all(claire).await[0]["key"], "installation");
}

#[sqlx::test(migrations = false)]
async fn an_account_goes_through_its_steps(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    recette.ok("POST", SALES, installation()).await;
    let role = json!({ "name": "Lecture", "permissions": ["accounts.read"] });
    let role = recette.ok("POST", "/roles", role).await;
    let lea = join_as(&recette, "lea", &role["id"]).await;
    let role = json!({ "name": "Ventes", "permissions": ["accounts.write"] });
    let role = recette.ok("POST", "/roles", role).await;
    let hugo = join_as(&recette, "hugo", &role["id"]).await;
    let role = json!({ "name": "Contacts", "permissions": ["contacts.read"] });
    let role = recette.ok("POST", "/roles", role).await;
    let ines = join_as(&recette, "ines", &role["id"]).await;
    close(&recette).await;

    // Not a customer: nothing starts.
    let acme = account(&recette, "ACME", "prospect", 5).await;
    assert_eq!(followed(&recette, "account", &acme).await["waiting"], true);
    settle(&db).await;
    let shown = followed(&recette, "account", &acme).await;
    assert_eq!(
        shown,
        json!({ "waiting": false, "workflows": [], "failures": [], "calls": [] })
    );
    save(&hugo, &acme, "customer", 5).await;
    settle(&db).await;
    assert_eq!(steps(&recette, &acme).await, at("ready", 1));
    let path = format!("/accounts/{acme}");
    let started = "started Installation - À préparer Compte Modification";
    let line = told(&recette, &path).await;
    assert!(line.len() == 1 && line[0].starts_with(started), "{line:?}");

    // An event with nothing to do there: it does not start twice, and the history
    // says so.
    save(&hugo, &acme, "customer", 6).await;
    settle(&db).await;
    assert_eq!(steps(&recette, &acme).await, at("ready", 1));
    let line = told(&recette, &path).await;
    assert!(
        line[0].starts_with("start_refused Installation - À préparer Compte"),
        "{line:?}"
    );
    assert_eq!(line.len(), 2);
    // Another account knows nothing of it, nor of an event without effect.
    let other = account(&recette, "Autre", "prospect", 5).await;
    settle(&db).await;
    assert_eq!(told(&recette, &format!("/accounts/{other}")).await.len(), 0);

    // Whoever only reads sees the steps, without the buttons.
    let shown = followed(&lea, "account", &acme).await;
    let one = &shown["workflows"][0];
    assert_eq!(one["buttons"], json!([]));
    assert_eq!(one["steps"][0]["labels"]["fr"], "À préparer");
    assert_eq!(
        press(&lea, one, 0).await,
        refusal(403, "-", "missing_permission")
    );
    let hidden = format!("{WORKFLOWS}/records/account/{acme}");
    assert_eq!(ines.status("GET", &hidden, Value::Null).await, 403);
    assert_eq!(press(&ines, one, 0).await.0, 403);
    assert_eq!(
        followed(&recette, "account", &acme).await["workflows"][0]["step"],
        "ready"
    );

    // Two people at once, or twice the same: it only advances once.
    let shown = followed(&hugo, "account", &acme).await;
    let one = &shown["workflows"][0];
    assert_eq!(one["buttons"][0]["labels"]["fr"], "Lancer");
    let (a, b) = tokio::join!(press(&hugo, one, 0), press(&recette, one, 0));
    let mut both = [a, b];
    both.sort();
    assert_eq!(both, [done(), refusal(409, "-", "step_changed")]);
    assert_eq!(steps(&recette, &acme).await, at("running", 1));

    // The condition is not met, then is.
    let shown = followed(&hugo, "account", &acme).await;
    let one = &shown["workflows"][0];
    assert!(one["steps"][0]["left_at"].is_string());
    assert_eq!(one["steps"][1]["left_at"], Value::Null);
    let button = &one["buttons"][0];
    assert_eq!(
        (&button["met"], &button["confirm"]),
        (&json!(false), &json!(true))
    );
    assert_eq!(button["otherwise"]["fr"], "Il faut plus de 100 personnes.");
    let answer = press(&hugo, one, 0).await;
    assert_eq!(answer, refusal(409, "-", "condition_unmet"));
    save(&hugo, &acme, "customer", 150).await;
    let shown = followed(&hugo, "account", &acme).await;
    let one = &shown["workflows"][0];
    let button = &one["buttons"][0];
    assert_eq!(
        (&button["met"], &button["otherwise"]),
        (&json!(true), &Value::Null)
    );

    // What it was when it left the step can still be read.
    let left = one["steps"][0]["left_at"].as_str().unwrap();
    let past = format!("{path}?at={}", left.replace('+', "%2B"));
    let past = recette.ok("GET", &past, Value::Null).await;
    assert_eq!(past["extended"]["headcount"], 6);

    // An archived one stays where it is.
    recette
        .ok("POST", &format!("{path}/archive"), Value::Null)
        .await;
    let shown = followed(&hugo, "account", &acme).await;
    assert_eq!(shown["workflows"][0]["buttons"], json!([]));
    let answer = press(&hugo, one, 0).await;
    assert_eq!(answer, refusal(409, "-", "followed_archived"));
    recette
        .ok("POST", &format!("{path}/restore"), Value::Null)
        .await;
    assert_eq!(press(&hugo, one, 0).await, done());
    let line = told(&recette, &path).await;
    assert_eq!(
        line[0],
        "advanced Installation En cours Clôturé Clôturer hugo"
    );
    // What was saved before the end has it start again no more than during it.
    settle(&db).await;
    assert_eq!(steps(&recette, &acme).await, at("closed", 1));
    let line = told(&recette, &path).await;
    assert!(line[0].starts_with("start_refused"), "{line:?}");

    // Once finished, it can start again.
    save(&hugo, &acme, "customer", 7).await;
    settle(&db).await;
    assert_eq!(steps(&recette, &acme).await, at("ready", 1));
}

#[sqlx::test(migrations = false)]
async fn any_type_of_record_advances_with_events(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let renamed = json!([
        { "event": "m_sales:deal.updated", "guard": "signee",
          "otherwise": labels("Pas encore signée"), "to": "won" }]);
    let follow_up = json!({ "key": "follow_up", "labels": labels("Suivi"), "object": DEAL,
        "definition": { "multiple": true,
            "starts": [{ "event": "m_sales:deal.created" }, { "event": "m_sales:deal.archived" },
                       { "event": "m_sales:deal.restored" }],
            "steps": [step("open", "Ouverte", renamed), step("won", "Gagnée", json!([]))] } });
    recette.ok("POST", SALES, follow_up).await;
    // An account that a contact is added to, and this contact.
    let welcome = |key: &str, object: &str, event: &str| {
        json!({ "key": key, "labels": labels(key), "object": object,
            "definition": { "starts": [{ "event": event }],
                "steps": [step("first", "Première", json!([
                    { "event": "contact.account_removed", "to": "last" }])),
                    step("last", "Dernière", json!([]))] } })
    };
    for (key, object) in [("known", "account"), ("met", "contact")] {
        let one = welcome(key, object, "contact.account_added");
        recette.ok("POST", SALES, one).await;
    }
    close(&recette).await;

    let deal = json!({ "name": "Usine", "assigned_user_id": null });
    let deal = recette.ok("POST", DEALS, deal).await;
    settle(&db).await;
    let deal_path = format!("{DEALS}/{}", id(&deal));
    let shown = followed(&recette, DEAL, id(&deal)).await;
    assert_eq!(
        shown["workflows"][0]["waits_for"][0]["fr"],
        "Pas encore signée"
    );
    // Several at once, since it is allowed. The archived one does not move.
    let archived = recette
        .ok("POST", &format!("{deal_path}/archive"), Value::Null)
        .await;
    settle(&db).await;
    drop(archived);
    let shown = followed(&recette, DEAL, id(&deal)).await;
    assert_eq!(shown["workflows"].as_array().unwrap().len(), 1);
    recette
        .ok("POST", &format!("{deal_path}/restore"), Value::Null)
        .await;
    settle(&db).await;
    let shown = followed(&recette, DEAL, id(&deal)).await;
    assert_eq!(shown["workflows"].as_array().unwrap().len(), 2);
    for (name, expected) in [
        ("Usine 2", ["open", "open"]),
        ("Usine signée", ["won", "won"]),
    ] {
        let before = recette.ok("GET", &deal_path, Value::Null).await;
        let record = json!({ "name": name, "assigned_user_id": null });
        let body = json!({ "version": before["version"], "record": record });
        recette.ok("PUT", &deal_path, body).await;
        settle(&db).await;
        let count =
            "SELECT count(*) FROM workflows.instances WHERE object = 'm_sales:deal' AND step = $1";
        let inside = inside(&pool, "Recette").await;
        let count: i64 = sqlx::query_scalar(count)
            .bind(expected[0])
            .fetch_one(&inside)
            .await
            .unwrap();
        assert_eq!(count, 2, "{name}");
    }
    let line = told(&recette, &deal_path).await;
    assert_eq!(line.len(), 4);
    assert!(
        line[0].starts_with("advanced Suivi Ouverte Gagnée Opportunité Modification"),
        "{line:?}"
    );

    let acme = account(&recette, "ACME", "prospect", 1).await;
    let contact = json!({ "contact": { "first_name": "Zoé", "last_name": "Dupont" } });
    let contact = recette.ok("POST", "/contacts", contact).await;
    let links = format!("/contacts/{}/accounts", id(&contact));
    let link = json!({ "account_id": acme });
    assert_eq!(recette.status("POST", &links, link).await, 204);
    let link = format!("{links}/{acme}");
    settle(&db).await;
    for (object, record, path) in [
        ("account", acme.as_str(), "/accounts"),
        ("contact", id(&contact), "/contacts"),
    ] {
        let shown = followed(&recette, object, record).await;
        assert_eq!(shown["workflows"][0]["step"], "first", "{object}");
        let line = told(&recette, &format!("{path}/{record}")).await;
        assert!(
            line[0].contains("Première Contact Ajout d'un compte"),
            "{line:?}"
        );
    }
    recette.ok("DELETE", &link, Value::Null).await;
    settle(&db).await;
    let shown = followed(&recette, "contact", id(&contact)).await;
    assert_eq!(shown["workflows"][0]["step"], "last");
}

#[sqlx::test(migrations = false)]
async fn an_object_that_goes_away_takes_its_workflows(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette) = ready(&db).await;
    let claire = &norelia.client;
    add(&recette, "sales", object("quote", "Devis", "Devis")).await;
    let quotes = json!({ "key": "sending", "labels": labels("Envoi"), "object": "m_sales:quote",
        "definition": { "starts": [{ "event": "m_sales:quote.created" }],
                        "steps": [step("sent", "Envoyé", json!([]))] } });
    recette.ok("POST", SALES, quotes).await;
    apply(&norelia, &copy, &recette, "erase").await;
    let quote = json!({ "name": "D-1", "assigned_user_id": null });
    let quote = claire.ok("POST", "/records/sales/quote", quote).await;
    settle(&db).await;
    let shown = followed(claire, "m_sales:quote", id(&quote)).await;
    assert_eq!(shown["workflows"][0]["step"], "sent");
    let left = async || -> i64 {
        let left = sqlx::query_scalar("SELECT count(*) FROM workflows.instances");
        let inside = inside(&pool, "Norélia").await;
        left.fetch_one(&inside).await.unwrap()
    };

    // Archived, it comes back with it.
    open(&recette).await;
    let path = format!("{MODULES}/sales/objects/quote");
    recette.ok("DELETE", &path, Value::Null).await;
    assert_eq!(all(&recette).await, json!([]));
    apply(&norelia, &copy, &recette, "keep").await;
    assert_eq!(all(claire).await, json!([]));
    assert_eq!(left().await, 1);
    open(&recette).await;
    recette
        .ok("POST", &format!("{path}/restore"), Value::Null)
        .await;
    assert_eq!(all(&recette).await[0]["key"], "sending");
    apply(&norelia, &copy, &recette, "erase").await;
    let shown = followed(claire, "m_sales:quote", id(&quote)).await;
    assert_eq!(shown["workflows"][0]["step"], "sent");
    // For good, nothing of its records is left behind.
    open(&recette).await;
    recette.ok("DELETE", &path, Value::Null).await;
    apply(&norelia, &copy, &recette, "erase").await;
    assert_eq!(all(claire).await, json!([]));
    assert_eq!(left().await, 0);
}

/// One step, on the records of this type whose field changes this way.
fn watching(key: &str, object: &str, change: Value) -> Value {
    json!({ "key": key, "labels": labels(key), "object": object,
        "definition": {
            "multiple": true,
            "starts": [{ "event": format!("{object}.updated"), "change": change }],
            "steps": [step("done", "Vu", json!([]))],
        } })
}

/// How many times each workflow saw a record.
async fn seen(client: &Client, object: &str, record: &str) -> Vec<String> {
    let shown = followed(client, object, record).await;
    let workflows = shown["workflows"].as_array().unwrap().iter();
    let mut keys: Vec<_> = workflows
        .map(|one| one["labels"]["fr"].as_str().unwrap().to_owned())
        .collect();
    keys.sort();
    keys
}

#[sqlx::test(migrations = false)]
async fn a_workflow_listens_to_a_change(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let (prospect, customer) = ("prospect", "customer");
    for (key, change) in [
        (
            "won",
            json!({ "field": "status", "from": prospect, "to": customer }),
        ),
        ("becomes", json!({ "field": "status", "to": customer })),
        ("leaves", json!({ "field": "status", "from": prospect })),
        ("status", json!({ "field": "status" })),
        (
            "headcount",
            json!({ "field": "extended.headcount", "from": 10, "to": 20.0 }),
        ),
    ] {
        let made = recette
            .ok("POST", SALES, watching(key, "account", change))
            .await;
        assert_eq!(made["version"], 1);
    }

    // What to correct, and where. Nothing is saved.
    for (change, field, reason) in [
        (json!({ "field": "nothing" }), "field", "unknown_field"),
        // They have events of their own.
        (json!({ "field": "addresses" }), "field", "unknown_field"),
        (json!({ "field": "" }), "field", "required"),
        (
            json!({ "field": "status", "to": "lost_for_ever" }),
            "to",
            "unknown_list_value",
        ),
        (
            json!({ "field": "extended.headcount", "from": "dix" }),
            "from",
            "unsuited_value",
        ),
        (
            json!({ "field": "status", "from": customer, "to": customer }),
            "to",
            "same_value",
        ),
    ] {
        let input = watching("other", "account", change.clone());
        let answer = recette.send("POST", SALES, input).await;
        let field = format!("definition.starts[0].change.{field}");
        assert_eq!(why(&answer), refusal(422, &field, reason), "{change}");
    }
    let mut input = watching("other", "account", json!({ "field": "status" }));
    input["definition"]["starts"][0]["event"] = "account.created".into();
    let answer = recette.send("POST", SALES, input).await;
    let field = "definition.starts[0].change.field";
    assert_eq!(why(&answer), refusal(422, field, "change_of_nothing"));

    close(&recette).await;
    let kerven = account(&recette, "Kerven", prospect, 10).await;
    let already = account(&recette, "Morel", customer, 10).await;
    settle(&db).await;
    let of = async |account: &str| {
        settle(&db).await;
        seen(&recette, "account", account).await
    };
    assert_eq!(of(&kerven).await, [""; 0]);

    // Another field, then the status.
    save(&recette, &kerven, prospect, 20).await;
    assert_eq!(of(&kerven).await, ["headcount"]);
    save(&recette, &kerven, prospect, 10).await;
    assert_eq!(of(&kerven).await, ["headcount"]);
    save(&recette, &kerven, customer, 10).await;
    let all = ["becomes", "headcount", "leaves", "status", "won"];
    assert_eq!(of(&kerven).await, all);
    // A customer already, whose name changes.
    let path = format!("/accounts/{already}");
    let mut body = recette.ok("GET", &path, Value::Null).await;
    body["name"] = "Morel SA".into();
    let body = json!({ "version": body["version"], "account": { "name": "Morel SA",
        "status": customer, "extended": { "headcount": 10 } } });
    recette.ok("PUT", &path, body).await;
    assert_eq!(of(&already).await, [""; 0]);
    // The other way: only what does not say where to.
    save(&recette, &already, prospect, 10).await;
    assert_eq!(of(&already).await, ["status"]);
    let inactive = "inactive";
    save(&recette, &already, inactive, 10).await;
    assert_eq!(of(&already).await, ["leaves", "status"]);
}

#[sqlx::test(migrations = false)]
async fn a_change_of_an_object_of_the_tenant_is_heard(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let fields = crate::objects::schema_of(&recette, "m_sales.deal").await;
    let mut tags = field("tags", "Étiquettes", "list");
    tags["multiple"] = true.into();
    tags["new_list"] = json!({ "labels": { "fr": "Étiquettes" } });
    let tags = recette.ok("POST", &fields, tags).await;
    let list = tags["list"].as_str().unwrap();
    let [urgent, fragile, heavy] = ["urgent", "fragile", "heavy"];
    for (key, name) in [(urgent, "Urgent"), (fragile, "Fragile"), (heavy, "Lourd")] {
        let path = format!("/schemas/lists/{list}/values");
        let value = json!({ "key": key, "labels": { "fr": name }, "parent_id": null });
        recette.ok("POST", &path, value).await;
    }
    let field = "extended.tags";
    for (key, change) in [
        ("gets", json!({ "field": field, "to": urgent })),
        ("loses", json!({ "field": field, "from": fragile })),
        ("named", json!({ "field": "name", "to": "usine signée" })),
    ] {
        recette.ok("POST", SALES, watching(key, DEAL, change)).await;
    }

    // From a step to another too, with a condition besides.
    let mut waits = watching("waits", DEAL, json!({ "field": field, "to": heavy }));
    waits["definition"]["starts"] = json!([{ "event": format!("{DEAL}.created") }]);
    waits["definition"]["steps"] = json!([
        step(
            "ready",
            "À préparer",
            json!([
                { "event": format!("{DEAL}.updated"), "change": { "field": field, "to": heavy },
                  "guard": "signee", "to": "done" },
            ])
        ),
        step("done", "Fait", json!([])),
    ]);
    recette.ok("POST", SALES, waits).await;
    close(&recette).await;

    let write = json!({ "name": "Usine", "extended": { "tags": [fragile] } });
    let deal = recette.ok("POST", DEALS, write).await;
    let path = format!("{DEALS}/{}", id(&deal));
    let save = async |name: &str, tags: Value| {
        let before = recette.ok("GET", &path, Value::Null).await;
        let record = json!({ "name": name, "extended": { "tags": tags } });
        let record = json!({ "version": before["version"], "record": record });
        recette.ok("PUT", &path, record).await;
        settle(&db).await;
        let shown = followed(&recette, DEAL, id(&deal)).await;
        let workflows = shown["workflows"].as_array().unwrap().iter();
        let mut seen: Vec<_> = workflows
            .map(|one| {
                let [name, step] = [&one["labels"]["fr"], &one["step"]].map(|one| one.as_str());
                format!("{} {}", name.unwrap(), step.unwrap())
            })
            .collect();
        seen.sort();
        seen
    };
    settle(&db).await;
    // One comes, among others that stay. Then they change places.
    let now = save("Usine", json!([fragile, urgent])).await;
    assert_eq!(now, ["gets done", "waits ready"]);
    let now = save("Usine", json!([urgent, fragile])).await;
    assert_eq!(now, ["gets done", "waits ready"]);
    // Its condition is not met.
    let now = save("Usine", json!([urgent, fragile, heavy])).await;
    assert_eq!(now, ["gets done", "waits ready"]);
    let now = save("Usine signée", json!([urgent])).await;
    assert_eq!(
        now,
        ["gets done", "loses done", "named done", "waits ready"]
    );
    let now = save("Usine signée", json!([urgent, heavy])).await;
    let all = ["gets done", "loses done", "named done", "waits done"];
    assert_eq!(now, all);
    // Going away, without anything instead, is none of these.
    assert_eq!(save("Usine signée", json!([])).await, all);

    // The field stays as long as a change of it is waited for.
    open(&recette).await;
    let path = format!("{fields}/{}", id(&tags));
    let answer = recette.send("DELETE", &path, Value::Null).await;
    assert_eq!(why(&answer), refusal(409, "-", "setting_used"));
    let used = answer.1["error"]["used_by"].as_array().unwrap().iter();
    let mut used: Vec<_> = used.map(|one| one["labels"]["fr"].clone()).collect();
    used.sort_by_key(Value::to_string);
    assert_eq!(used, ["gets", "loses", "waits"]);
    for key in ["gets", "loses", "waits"] {
        let path = format!("{SALES}/{key}");
        recette.ok("DELETE", &path, Value::Null).await;
    }
    // Nothing follows them any more: they all ended.
    recette.ok("DELETE", &path, Value::Null).await;
}

#[sqlx::test(migrations = false)]
async fn a_version_still_followed_keeps_the_field_it_watches(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let mut waits = watching("waits", "account", json!({ "field": "status" }));
    waits["definition"]["starts"] = json!([{ "event": "account.created" }]);
    let change = json!({ "field": "extended.headcount" });
    waits["definition"]["steps"] = json!([
        step(
            "ready",
            "À préparer",
            json!([
                { "event": "account.updated", "change": change, "to": "done" },
            ])
        ),
        step("done", "Fait", json!([])),
    ]);
    recette.ok("POST", SALES, waits).await;
    close(&recette).await;
    account(&recette, "Kerven", "prospect", 10).await;
    settle(&db).await;

    open(&recette).await;
    let path = format!("{SALES}/waits");
    recette.ok("DELETE", &path, Value::Null).await;
    let guard = recette.ok("GET", "/guards", Value::Null).await;
    let mut guards = guard.as_array().unwrap().iter();
    let big = guards.find(|one| one["key"] == "grand").unwrap();
    let path = format!("/guards/{}", id(big));
    recette.ok("DELETE", &path, Value::Null).await;
    let fields = crate::objects::schema_of(&recette, "accounts").await;
    let schema = recette.ok("GET", "/schemas", Value::Null).await;
    let schema = schema.as_array().unwrap().iter();
    let mut all = schema.flat_map(|one| one["fields"].as_array().unwrap());
    let headcount = all.find(|one| one["key"] == "headcount").unwrap();
    let path = format!("{fields}/{}", id(headcount));
    let answer = recette.send("DELETE", &path, Value::Null).await;
    assert_eq!(why(&answer), refusal(409, "-", "setting_used"));
}

#[sqlx::test(migrations = false)]
async fn moving_a_step_makes_no_version(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let made = recette.ok("POST", SALES, installation()).await;
    // Made before anyone could move one: the screen places them all.
    assert_eq!(made["places"], json!({}));
    let mut moved = update(1, &made);
    moved["places"] = json!({ "running": { "x": 420, "y": 160 }, "gone": { "x": 1, "y": 1 } });
    let saved = recette.ok("PUT", INSTALLATION, moved.clone()).await;
    assert_eq!(saved["version"], 1);
    let places = json!({ "running": { "x": 420, "y": 160 } });
    assert_eq!(saved["places"], places);
    // Whoever knows nothing of the drawing leaves it as it is.
    let mut renamed = update(1, &made);
    renamed["labels"]["fr"] = json!("Mise en service");
    let saved = recette.ok("PUT", INSTALLATION, renamed).await;
    assert_eq!((&saved["version"], &saved["places"]), (&json!(2), &places));
}

#[sqlx::test(migrations = false)]
async fn a_button_can_lead_to_its_own_step(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let mut input = installation();
    let ways = input["definition"]["steps"][0]["transitions"].as_array_mut();
    ways.unwrap().push(button("Relancer", "ready"));
    recette.ok("POST", SALES, input).await;
    close(&recette).await;
    let acme = account(&recette, "ACME", "customer", 10).await;
    settle(&db).await;
    let before = followed(&recette, "account", &acme).await["workflows"][0].clone();
    assert_eq!(press(&recette, &before, 1).await, done());
    let after = followed(&recette, "account", &acme).await["workflows"][0].clone();
    assert_eq!(after["step"], "ready");
    assert_ne!(after["entered_at"], before["entered_at"]);
    // It goes on from there as before.
    assert_eq!(press(&recette, &after, 0).await, done());
    assert_eq!(steps(&recette, &acme).await, at("running", 1));
}
