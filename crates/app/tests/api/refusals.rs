//! « Refuser une action »: what a company keeps people from doing to some of its records, and
//! who can go on anyway.

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::backups::join_as;
use crate::batches::open;
use crate::common::{Client, app, db};
use crate::mcp;
use crate::modules::{refusal, why};
use crate::objects::{DEAL, DEALS, close, field, id, ready, schema_of};
use crate::removal::{apply, delete, get};
use crate::users::tenant;
use crate::views::program;
use crate::workflow_actions as support;

const RULES: &str = "/refusals/rules";

pub fn rule(object: &str, name: &str, action: &str, guard: &str) -> Value {
    json!({ "object": object, "labels": { "fr": name }, "action": action, "guard": guard,
            "message": { "fr": format!("Non : {name}.") } })
}

fn with(mut rule: Value, key: &str, value: Value) -> Value {
    rule[key] = value;
    rule
}

/// The same without what never changes.
fn update(mut rule: Value) -> Value {
    rule.as_object_mut().unwrap().remove("object");
    rule
}

/// Makes a guard. Returns its key.
async fn guard(client: &Client, object: &str, name: &str, condition: Value) -> String {
    let guard = json!({ "labels": { "fr": name }, "object": object,
        "definition": { "matching": "all", "conditions": [condition] } });
    let made = client.ok("POST", "/guards", guard).await;
    made["key"].as_str().unwrap().to_owned()
}

fn is(field: &str, value: &str) -> Value {
    json!({ "type": "field", "field": field, "is": "is", "value": value })
}

/// What is wrong, and the message of each rule that says so.
fn refused((status, body): &(StatusCode, Value)) -> Vec<String> {
    let error = &body["error"];
    assert_eq!(status.as_u16(), 409, "{body}");
    assert_eq!(error["reason"], "refused_by_rules", "{body}");
    let rules = error["rules"].as_array().unwrap().iter();
    rules
        .map(|one| one["message"]["fr"].as_str().unwrap().to_owned())
        .collect()
}

async fn add(client: &Client, name: &str, status: &str, more: Value) -> String {
    let mut account = json!({ "name": name, "status": status });
    for (key, value) in more.as_object().into_iter().flatten() {
        account[key] = value.clone();
    }
    id(&client.ok("POST", "/accounts", account).await).to_owned()
}

/// What changes an account, from what it is.
async fn changing(client: &Client, account: &str, more: Value) -> (String, Value) {
    let path = format!("/accounts/{account}");
    let now = get(client, &path).await;
    let mut input = json!({ "name": now["name"], "status": now["status"],
        "parent_id": now["parent_id"], "extended": now["extended"] });
    for (key, value) in more.as_object().unwrap() {
        input[key] = value.clone();
    }
    (path, json!({ "version": now["version"], "account": input }))
}

async fn change(client: &Client, account: &str, more: Value) -> (StatusCode, Value) {
    let (path, body) = changing(client, account, more).await;
    client.send("PUT", &path, body).await
}

async fn turn(client: &Client, account: &str, how: &str) -> (StatusCode, Value) {
    let path = format!("/accounts/{account}/{how}");
    client.send("POST", &path, Value::Null).await
}

#[sqlx::test(migrations = false)]
async fn each_action_is_refused_on_the_records_that_meet_the_guard(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let inactive = guard(&ada, "account", "Inactif", is("status", "inactive")).await;
    let prospect = guard(&ada, "account", "Prospect", is("status", "prospect")).await;
    let old = add(&ada, "Ancien", "inactive", Value::Null).await;
    let durand = add(&ada, "Durand", "customer", Value::Null).await;

    // Created: what was typed is what counts, and nothing is kept.
    let made = ada
        .ok(
            "POST",
            RULES,
            rule("account", "Pas d'inactif", "create", &inactive),
        )
        .await;
    let typed = json!({ "name": "Petit", "status": "inactive" });
    let answer = ada.send("POST", "/accounts", typed.clone()).await;
    assert_eq!(refused(&answer), ["Non : Pas d'inactif."]);
    assert_eq!(answer.1["error"]["rules"][0]["key"], made["key"]);
    assert_eq!(answer.1["error"]["may_override"], false);
    assert_eq!(get(&ada, "/accounts").await["total"], 2);
    add(&ada, "Martin", "customer", Value::Null).await;

    // Changed: what it was before counts, not what it becomes.
    let edit = rule("account", "Figé", "edit", &inactive);
    let edit = ada.ok("POST", RULES, edit).await;
    let answer = change(&ada, &old, json!({ "status": "customer" })).await;
    assert_eq!(refused(&answer), ["Non : Figé."]);
    assert_eq!(get(&ada, &format!("/accounts/{old}")).await["version"], 1);
    assert_eq!(change(&ada, &old, json!({})).await.0, 200);
    let gone = change(&ada, &durand, json!({ "status": "inactive" })).await;
    assert_eq!(gone.0, 200);
    let address = json!({ "kind": "billing", "line1": "1 rue X", "city": "Lyon",
                          "country": "FR" });
    let addresses = format!("/accounts/{old}/addresses");
    let answer = ada.send("POST", &addresses, address.clone()).await;
    assert_eq!(refused(&answer), ["Non : Figé."]);

    // Only some of its fields: the others stay free.
    let only = with(
        rule("account", "Figé", "edit", &inactive),
        "fields",
        json!(["name", "parts.addresses"]),
    );
    let path = format!("{RULES}/{}", id(&edit));
    ada.ok("PUT", &path, update(only)).await;
    let answer = change(&ada, &old, json!({ "name": "Autre" })).await;
    assert_eq!(refused(&answer), ["Non : Figé."]);
    let answer = ada.send("POST", &addresses, address.clone()).await;
    assert_eq!(refused(&answer), ["Non : Figé."]);
    let freed = change(&ada, &old, json!({ "status": "prospect" })).await;
    assert_eq!(freed.0, 200);
    ada.ok("POST", &addresses, address).await;

    // Archived, then restored. All that refuses is told at once.
    for name in ["Encore ouvert", "Trop tôt"] {
        let rule = rule("account", name, "archive", &prospect);
        ada.ok("POST", RULES, rule).await;
    }
    let answer = turn(&ada, &old, "archive").await;
    assert_eq!(
        refused(&answer),
        ["Non : Encore ouvert.", "Non : Trop tôt."]
    );
    assert_eq!(turn(&ada, &durand, "archive").await.0, 200);
    let back = rule("account", "Pour de bon", "restore", &inactive);
    ada.ok("POST", RULES, back).await;
    assert_eq!(
        refused(&turn(&ada, &durand, "restore").await),
        ["Non : Pour de bon."]
    );
    // Already so: there is nothing to refuse.
    assert_eq!(turn(&ada, &durand, "archive").await.0, 200);

    // Without its rule, it goes through.
    delete(&ada, &format!("{RULES}/{}", id(&made))).await;
    ada.ok("POST", "/accounts", typed).await;
}

#[sqlx::test(migrations = false)]
async fn what_the_person_does_not_see_counts_and_is_not_told(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let inactive = json!({ "type": "related", "relation": "parent", "quantity": "some",
        "matching": "all", "conditions": [is("status", "inactive")] });
    let inactive = guard(&ada, "account", "Groupe inactif", inactive).await;
    let edit = rule("account", "Groupe bloqué", "edit", &inactive);
    ada.ok("POST", RULES, edit).await;
    let group = add(&ada, "Groupe Secret", "inactive", Value::Null).await;
    let role = json!({ "name": "Ventes", "permissions": ["accounts.write"],
                       "scopes": { "accounts.read": "own" } });
    let role = ada.ok("POST", "/roles", role).await;
    let hugo = join_as(&ada, "hugo", &role["id"]).await;
    let me = get(&hugo, "/auth/me").await["user"]["id"].clone();
    let more = json!({ "parent_id": group, "assigned_user_id": me });
    let agency = add(&ada, "Agence", "customer", more).await;

    assert_eq!(get(&hugo, "/accounts").await["total"], 1);
    let input = json!({ "assigned_user_id": me, "name": "Autre" });
    let answer = change(&hugo, &agency, input).await;
    assert_eq!(refused(&answer), ["Non : Groupe bloqué."]);
    assert!(!answer.1.to_string().contains("Secret"));
    assert!(!answer.1.to_string().contains(&group));
}

#[sqlx::test(migrations = false)]
async fn a_rule_is_checked_and_holds_what_it_uses(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let inactive = guard(&ada, "account", "Inactif", is("status", "inactive")).await;
    let named = guard(&ada, "contact", "Ada", is("last_name", "Ada")).await;
    let good = || rule("account", "Figé", "edit", &inactive);
    for (key, value, status, place, reason) in [
        ("object", json!("nothing"), 422, "object", "unknown_object"),
        ("labels", json!({ "fr": " " }), 422, "labels.fr", "required"),
        ("message", json!({}), 422, "message.fr", "required"),
        ("action", json!(""), 422, "action", "required"),
        (
            "action",
            json!("fly"),
            422,
            "action",
            "unknown_refused_action",
        ),
        ("guard", json!(""), 422, "guard", "required"),
        ("guard", json!("nothing"), 422, "guard", "unknown_guard"),
        ("guard", json!(named), 422, "guard", "unknown_guard"),
        (
            "fields",
            json!(["size"]),
            422,
            "fields",
            "unknown_refused_field",
        ),
    ] {
        let answer = ada.send("POST", RULES, with(good(), key, value)).await;
        assert_eq!(why(&answer), refusal(status, place, reason), "{key}");
    }
    let nobody = with(good(), "roles", json!([Uuid::now_v7()]));
    assert_eq!(ada.status("POST", RULES, nobody).await, 422);

    let fields = schema_of(&ada, "accounts").await;
    let size = ada
        .ok("POST", &fields, field("size", "Taille", "text"))
        .await;
    let role = json!({ "name": "Direction", "permissions": ["accounts.write"] });
    let role = ada.ok("POST", "/roles", role).await;
    let whole = with(good(), "fields", json!(["extended.size"]));
    let whole = with(whole, "roles", json!([role["id"]]));
    let made = ada.ok("POST", RULES, whole).await;
    let answer = ada.send("POST", RULES, good()).await;
    assert_eq!(
        why(&answer),
        refusal(409, "labels.fr", "refusal_rule_exists")
    );

    // Nothing that it uses goes away.
    let guards = get(&ada, "/guards").await;
    let guards = guards["guards"]
        .as_array()
        .or(guards.as_array())
        .unwrap()
        .clone();
    let used = guards.iter().find(|one| one["key"] == inactive.as_str());
    for path in [
        format!("/guards/{}", id(used.unwrap())),
        format!("{fields}/{}", id(&size)),
        format!("/roles/{}", id(&role)),
    ] {
        let (status, body) = ada.send("DELETE", &path, Value::Null).await;
        assert_eq!(status, 409, "{path} {body}");
        assert!(body.to_string().contains("Figé"), "{path} {body}");
    }

    // What it says of itself, and what could no longer be corrected.
    let all = get(&ada, RULES).await;
    let told = &all["rules"][0];
    assert_eq!(told["action_names"]["fr"], "Modifier");
    assert_eq!(told["guard_labels"]["fr"], "Inactif");
    assert_eq!(told["broken"], false);
    assert_eq!(all["add"]["key"], "add");
    let form = |fields: &str| {
        format!("{RULES}/form?object=account&action=edit&fields={fields}&guard={inactive}")
    };
    let stuck = get(&ada, &form("")).await["stuck"].clone();
    assert_eq!(stuck[0]["fr"], "Statut");
    assert_eq!(get(&ada, &form("extended.size")).await["stuck"], json!([]));
    let own = get(&ada, &format!("{RULES}/{}/form", id(&made))).await;
    assert_eq!(own["action"]["key"], "update");
    assert_eq!(own["delete"]["key"], "delete");

    // Whoever does not set the company up reads them, and changes nothing.
    let hugo = join_as(&ada, "hugo", &role["id"]).await;
    assert_eq!(
        get(&hugo, RULES).await["rules"].as_array().unwrap().len(),
        1
    );
    assert_eq!(hugo.status("POST", RULES, good()).await, 403);
    let path = format!("{RULES}/{}", id(&made));
    assert_eq!(hugo.status("DELETE", &path, Value::Null).await, 403);
}

#[sqlx::test(migrations = false)]
async fn some_roles_go_on_by_saying_why(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let inactive = guard(&ada, "account", "Inactif", is("status", "inactive")).await;
    let role =
        |name: &str| json!({ "name": name, "permissions": ["accounts.write", "accounts.archive"] });
    let direction = ada.ok("POST", "/roles", role("Direction")).await;
    let sales = ada.ok("POST", "/roles", role("Ventes")).await;
    let claire = join_as(&ada, "claire", &direction["id"]).await;
    let hugo = join_as(&ada, "hugo", &sales["id"]).await;
    let blocked = with(
        rule("account", "Client bloqué", "create", &inactive),
        "roles",
        json!([direction["id"]]),
    );
    ada.ok("POST", RULES, blocked).await;
    let edit = with(
        rule("account", "Figé", "edit", &inactive),
        "roles",
        json!([direction["id"]]),
    );
    ada.ok("POST", RULES, edit).await;

    let typed = json!({ "name": "Durand", "status": "inactive" });
    let may = |answer: &(StatusCode, Value)| answer.1["error"]["may_override"].clone();
    let answer = claire.send("POST", "/accounts", typed.clone()).await;
    assert_eq!((refused(&answer).len(), may(&answer)), (1, json!(true)));
    // Nobody else does, whatever they send: not even an administrator.
    for other in [&hugo, &ada] {
        let answer = other.send("POST", "/accounts", typed.clone()).await;
        assert_eq!(may(&answer), false);
        let (status, body) = other
            .insist("J'y tiens", "POST", "/accounts", typed.clone())
            .await;
        assert_eq!(
            (status, &body["error"]["reason"]),
            (409, &json!("refused_by_rules"))
        );
    }
    let (status, body) = claire
        .insist("  ", "POST", "/accounts", typed.clone())
        .await;
    assert_eq!(
        (status, &body["error"]["field"], &body["error"]["reason"]),
        (422, &json!("override_reason"), &json!("required"))
    );
    assert_eq!(get(&ada, "/accounts").await["total"], 0);

    let why = "Accord du siège, à l'été";
    let (status, durand) = claire.insist(why, "POST", "/accounts", typed.clone()).await;
    assert_eq!(status, 201, "{durand}");
    let durand = id(&durand).to_owned();
    let history = get(&ada, &format!("/accounts/{durand}/history")).await;
    let history = history.as_array().unwrap();
    let noted = history
        .iter()
        .find(|event| event["kind"] == "refusal_override.created");
    let noted = noted.unwrap_or_else(|| panic!("{history:?}"));
    assert_eq!(noted["actor_name"], "claire");
    let after = &noted["changes"][0]["after"];
    assert_eq!(after["reason"], why);
    assert_eq!(after["labels"]["fr"], "Client bloqué");

    // Once, and no more.
    assert_eq!(claire.status("POST", "/accounts", typed).await, 409);
    let (path, body) = changing(&claire, &durand, json!({ "name": "Durand & fils" })).await;
    assert_eq!(claire.status("PUT", &path, body.clone()).await, 409);
    assert_eq!(claire.insist(why, "PUT", &path, body).await.0, 200);
    let (path, body) = changing(&claire, &durand, json!({ "name": "Durand" })).await;
    assert_eq!(claire.status("PUT", &path, body).await, 409);

    // Every rule that refuses has to let them.
    let strict = rule("account", "Jamais", "edit", &inactive);
    ada.ok("POST", RULES, strict).await;
    let (path, body) = changing(&claire, &durand, json!({ "name": "Durand" })).await;
    let answer = claire.send("PUT", &path, body.clone()).await;
    assert_eq!((refused(&answer).len(), may(&answer)), (2, json!(false)));
    assert_eq!(claire.insist(why, "PUT", &path, body).await.0, 409);
}

#[sqlx::test(migrations = false)]
async fn a_program_is_refused_and_can_insist_like_its_person(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let inactive = guard(&ada, "account", "Inactif", is("status", "inactive")).await;
    let role = json!({ "name": "Direction", "permissions": ["accounts.write", "api.create_key"] });
    let role = ada.ok("POST", "/roles", role).await;
    let claire = join_as(&ada, "claire", &role["id"]).await;
    let blocked = with(
        rule("account", "Client bloqué", "create", &inactive),
        "roles",
        json!([role["id"]]),
    );
    let blocked = ada.ok("POST", RULES, blocked).await;
    let agent = program(&claire, &["accounts.write"]).await;

    let create = "/v1/views/accounts/actions/create";
    let request = get(&agent, create).await["request"].clone();
    let mut doing = json!({ "values": { "name": "Durand", "status": "inactive" },
                            "request": request });
    let (status, body) = agent.send("POST", create, doing.clone()).await;
    assert_eq!(status, 409, "{body}");
    assert_eq!(body["error"]["reason"], "refused_by_rules", "{body}");
    assert_eq!(body["error"]["rules"][0]["key"], blocked["key"]);
    assert_eq!(
        body["error"]["rules"][0]["message"]["fr"],
        "Non : Client bloqué."
    );
    assert_eq!(body["error"]["may_override"], true);
    doing["override_reason"] = json!("Accord du siège");
    let done = agent.ok("POST", create, doing).await;
    let history = format!("/accounts/{}/history", done["key"].as_str().unwrap());
    let history = get(&ada, &history).await;
    assert!(history.to_string().contains("Accord du siège"));

    let call = json!({ "view": "accounts", "action": "create" });
    let request = mcp::done(&agent, "call_action", call.clone()).await["request"].clone();
    let call = json!({ "view": "accounts", "action": "create", "request": request,
        "values": { "name": "Petit", "status": "inactive" },
        "override_reason": "Accord du siège" });
    mcp::done(&agent, "call_action", call).await;
}

/// An object of the company: its button too, and its rules follow its module.
#[sqlx::test(migrations = false)]
async fn a_rule_goes_to_the_production_with_its_module(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette) = ready(&db).await;
    let fields = schema_of(&recette, "m_sales.deal").await;
    recette
        .ok("POST", &fields, field("state", "État", "text"))
        .await;
    let lost = guard(&recette, DEAL, "Perdue", is("extended.state", "lost")).await;
    let adds = json!({ "key": "follow", "labels": { "fr": "Relancer" }, "component": "button",
        "object": DEAL, "definition": { "button": { "event": "m_sales.event:sales.asked", "values": {} } } });
    let event =
        json!({ "module": "sales", "key": "asked", "labels": { "fr": "Relance demandée" } });
    recette.ok("POST", "/schemas/events", event).await;
    let button = recette.ok("POST", "/widgets", adds).await;
    let key = format!("button_{}", button["key"].as_str().unwrap());
    for (name, action) in [("Close", "edit"), ("Sans suite", key.as_str())] {
        recette
            .ok("POST", RULES, rule(DEAL, name, action, &lost))
            .await;
    }
    let told = get(&recette, RULES).await;
    assert_eq!(
        told["rules"][1]["action_names"]["fr"],
        "Bouton « Relancer »"
    );
    let (status, body) = recette
        .send("DELETE", &format!("/widgets/{}", id(&button)), Value::Null)
        .await;
    assert_eq!(status, 409, "{body}");

    let layout = "/widgets/screens/m_sales:deal/layout";
    let version = get(&recette, layout).await["version"].clone();
    let sections = json!([{ "key": "top", "width": "full", "arrangement": "top", "content": [
        { "type": "widget", "key": "ask", "widget": button["key"], "path": [] }] }]);
    let placed = json!({ "version": version, "sections": sections });
    recette.ok("PUT", layout, placed).await;

    apply(&norelia, &copy, &recette, "erase").await;
    let claire = &norelia.client;
    let told = get(claire, RULES).await;
    assert_eq!(told["rules"].as_array().unwrap().len(), 2);
    assert!(told["add"]["off"].is_object());

    let deal = |state: &str| json!({ "name": "Toiture", "assigned_user_id": null, "extended": { "state": state } });
    let input = || json!({ "id": Uuid::now_v7(), "values": {} });
    for (state, expected) in [("lost", 409), ("open", 200)] {
        let made = claire.ok("POST", DEALS, deal(state)).await;
        let press = format!("/widgets/screens/{DEAL}/press/ask?record={}", id(&made));
        let answer = claire.send("POST", &press, input()).await;
        if expected == 409 {
            assert_eq!(refused(&answer), ["Non : Sans suite."]);
        } else {
            assert!(answer.0.is_success(), "{answer:?}");
        }
        let record = json!({ "version": 1, "record": with(deal(state), "name", json!("Autre")) });
        let path = format!("{DEALS}/{}", id(&made));
        assert_eq!(claire.status("PUT", &path, record).await, expected);
    }
}

#[sqlx::test(migrations = false)]
async fn a_workflow_stops_on_it_and_never_goes_on_anyway(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = support::ready(&db).await;
    let locked = is("extended.folder", "D-0");
    let locked = guard(&recette, support::TICKET, "Dossier clos", locked).await;
    let refusing = rule(support::TICKET, "Dossier clos", "create", &locked);
    recette.ok("POST", RULES, refusing).await;
    let mut done = support::step("done", "Fait", json!([]));
    done["actions"] = json!([support::create(
        "ticket",
        support::TICKET,
        "Ticket",
        json!({ "extended.folder": support::copy("record.extended.folder") })
    )]);
    let workflow = json!({ "key": "site", "labels": support::labels("Site"), "object": "account",
        "definition": { "starts": [{ "event": "account.created" }],
            "steps": [support::step("ready", "Prêt", json!([support::button("Lancer", "done")])),
                      done] } });
    recette.ok("POST", support::SUPPORT, workflow).await;
    close(&recette).await;
    let acme = support::account(&recette, "ACME", Some("D-0")).await;
    support::settle(&db).await;
    let answer = support::press(&recette, &acme, 0).await;
    assert_eq!(why(&answer), refusal(409, "-", "action_failed"));
    let cause = &answer.1["error"]["cause"];
    assert_eq!(cause["reason"], "refused_by_rules");
    assert_eq!(cause["rules"][0]["message"]["fr"], "Non : Dossier clos.");
    assert_eq!(support::at(&recette, &acme).await, "ready");
    assert!(support::made(&recette, support::TICKETS).await.is_empty());
    // What the rules are not about goes through.
    support::save(&recette, &acme, "prospect", Some("D-7")).await;
    support::settle(&db).await;
    assert_eq!(support::press(&recette, &acme, 0).await.0, 204);
    assert_eq!(support::made(&recette, support::TICKETS).await.len(), 1);
    open(&recette).await;
}
