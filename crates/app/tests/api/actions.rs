//! What programs and agents do: the buttons of the lists and of the records, as the person
//! who gave them their key.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::access_profiles::bob;
use crate::api_keys::{key, profile};
use crate::batches::open;
use crate::common::{Client, app, db};
use crate::mcp;
use crate::objects::{close, field, id, ready, schema_of};
use crate::presets::{give, make, preset};
use crate::users::tenant;
use crate::views::{PAGES, arrange, list, program, read};

const ACCOUNTS: &[&str] = &["accounts.write", "accounts.archive", "contacts.write"];

/// The names of the actions, `!` before those that cannot be done for now.
pub fn actions(told: &Value) -> Vec<String> {
    let all = told["actions"].as_array().unwrap().iter();
    let name = |one: &Value| {
        let off = if one["unavailable"].is_null() {
            ""
        } else {
            "!"
        };
        format!("{off}{}", one["name"].as_str().unwrap())
    };
    all.map(name).collect()
}

fn path(key: Option<&str>, action: &str) -> String {
    match key {
        Some(key) => format!("/v1/views/accounts/records/{key}/actions/{action}"),
        None => format!("/v1/views/accounts/actions/{action}"),
    }
}

async fn describe(client: &Client, key: Option<&str>, action: &str) -> Value {
    client.ok("GET", &path(key, action), Value::Null).await
}

/// Does it with the request of its description.
async fn act(client: &Client, key: Option<&str>, action: &str, values: Value) -> Value {
    let request = describe(client, key, action).await["request"].clone();
    let doing = json!({ "values": values, "request": request });
    client.ok("POST", &path(key, action), doing).await
}

async fn refused(client: &Client, key: Option<&str>, action: &str, doing: Value) -> (u16, Value) {
    let (status, answer) = client.send("POST", &path(key, action), doing).await;
    (status.as_u16(), answer["error"].clone())
}

/// Each parameter with its value, `*` after those that are required.
pub fn parameters(action: &Value) -> Value {
    let all = action["parameters"].as_array().unwrap().iter();
    all.map(|one| {
        let star = if one["required"] == true { "*" } else { "" };
        let name = format!("{}{star}", one["name"].as_str().unwrap());
        (name, one["value"].clone())
    })
    .collect::<serde_json::Map<_, _>>()
    .into()
}

/// `name: required, size: number_expected`
pub fn errors(error: &Value) -> Vec<String> {
    let all = error["errors"].as_array();
    let all = all.unwrap_or_else(|| panic!("{error}")).iter();
    let text = |one: &Value, key: &str| one[key].as_str().unwrap().to_owned();
    all.map(|one| format!("{}: {}", text(one, "field"), text(one, "reason")))
        .collect()
}

#[sqlx::test(migrations = false)]
async fn an_agent_adds_an_account_as_on_the_screen(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let me = ada.ok("GET", "/auth/me", Value::Null).await["user"]["id"].clone();
    let agent = program(&ada, ACCOUNTS).await;

    let view = mcp::done(&agent, "describe_view", json!({ "view": "accounts" })).await;
    assert_eq!(actions(&view), ["create"]);
    assert_eq!(view["actions"][0]["label"], "Nouveau compte");
    let mut call = json!({ "view": "accounts", "action": "create" });
    let create = mcp::done(&agent, "call_action", call.clone()).await;
    let expected = json!({ "name*": null, "status*": "prospect", "assigned_user_id*": me,
        "country": "FR" });
    assert_eq!(parameters(&create), expected);
    assert_eq!(create["parameters"][1]["values"][0]["text"], "Prospect");
    assert_eq!(create["parameters"][2]["values"][0]["key"], me);
    assert_eq!(read(&agent, "/accounts/records").await["total"], 0);

    call["values"] = json!({ "name": "Durand" });
    call["request"] = create["request"].clone();
    let done = mcp::done(&agent, "call_action", call.clone()).await;
    assert_eq!(done["view"], "accounts");
    let asked = json!({ "view": done["view"], "key": done["key"] });
    let opened = mcp::done(&agent, "open_record", asked).await;
    assert_eq!(opened["name"], "Durand");
    assert!(opened.to_string().contains(me.as_str().unwrap()));
    let expected = [
        "edit",
        "archive",
        "make_customer",
        "add_address",
        "add_contact",
    ];
    assert_eq!(actions(&opened), expected);
    let history = format!("/accounts/{}/history", done["key"].as_str().unwrap());
    let history = ada.ok("GET", &history, Value::Null).await;
    assert_eq!(history[0]["connection"], "Site web");
    assert!(history[0]["actor_name"].is_string());

    // Sent again after a cut: nothing more is done, by the other way either.
    assert_eq!(mcp::done(&agent, "call_action", call.clone()).await, done);
    let again = json!({ "values": call["values"], "request": call["request"] });
    let again = agent.ok("POST", &path(None, "create"), again).await;
    assert_eq!(again, done);
    assert_eq!(read(&agent, "/accounts/records").await["total"], 1);
    call["values"] = json!({ "name": "Dupont" });
    let error = mcp::refused(&agent, "call_action", call).await;
    assert_eq!(error["reason"], "request_used");
}

#[sqlx::test(migrations = false)]
async fn everything_wrong_is_told_at_once_and_nothing_is_saved(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let agent = program(&ada, ACCOUNTS).await;
    let values = json!({ "status": "client", "country": "ZZ", "colour": "red",
        "assigned_user_id": "00000000-0000-0000-0000-000000000000" });
    let request = describe(&agent, None, "create").await["request"].clone();
    let doing = json!({ "values": values, "request": request });
    let (status, error) = refused(&agent, None, "create", doing).await;
    assert_eq!((status, &error["reason"]), (422, &json!("wrong_values")));
    let mut wrong = errors(&error);
    wrong.sort();
    let expected = [
        "assigned_user_id: unknown_member",
        "colour: unknown_parameter",
        "country: unknown_country",
        "name: required",
        "status: unknown_value",
    ];
    assert_eq!(wrong, expected);
    // To correct them without asking again.
    assert_eq!(error["action"]["name"], "create");
    assert_eq!(error["action"]["parameters"].as_array().unwrap().len(), 4);
    assert_eq!(read(&agent, "/accounts/records").await["total"], 0);
    // What was refused did not use the request.
    let doing = json!({ "values": { "name": "Durand" }, "request": request });
    agent.ok("POST", &path(None, "create"), doing).await;
}

#[sqlx::test(migrations = false)]
async fn a_record_is_changed_archived_and_restored(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let agent = program(&ada, ACCOUNTS).await;
    let input = json!({ "name": "Durand", "status": "prospect", "website": "https://durand.fr" });
    let account = ada.ok("POST", "/accounts", input).await;
    let key = id(&account).to_owned();
    let key = Some(key.as_str());

    let edit = describe(&agent, key, "edit").await;
    let told = parameters(&edit);
    assert_eq!(told["name*"], "Durand");
    assert_eq!(told["website"], "https://durand.fr");
    // Without the description, nobody knows what was there.
    let doing = json!({ "values": { "name": "X" } });
    let (_, error) = refused(&agent, key, "edit", doing).await;
    assert_eq!(error["reason"], "describe_first");
    act(&agent, key, "edit", json!({ "name": "Durand SA" })).await;
    let doing = json!({ "values": { "name": "Lost" }, "request": edit["request"] });
    let (status, error) = refused(&agent, key, "edit", doing).await;
    assert_eq!((status, &error["reason"]), (409, &json!("changed_since")));
    assert_eq!(parameters(&error["action"])["name*"], "Durand SA");
    let now = format!("/accounts/{}", id(&account));
    let now = ada.ok("GET", &now, Value::Null).await;
    assert_eq!(now["name"], "Durand SA");
    assert_eq!(now["website"], "https://durand.fr");

    let page = format!("/accounts/records/{}", id(&account));
    let state = async || actions(&read(&agent, &page).await);
    act(&agent, key, "make_customer", json!({})).await;
    assert!(!state().await.contains(&"make_customer".to_owned()));
    act(&agent, key, "archive", json!({})).await;
    assert_eq!(state().await, ["restore"]);
    let doing = json!({ "values": {} });
    let (status, error) = refused(&agent, key, "edit", doing).await;
    assert_eq!((status, &error["known"]), (404, &json!(["restore"])));
    act(&agent, key, "restore", json!({})).await;
    let open = ["edit", "archive", "add_address", "add_contact"];
    assert_eq!(state().await, open);
}

#[sqlx::test(migrations = false)]
async fn an_agent_has_no_more_than_its_owner(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let me = ada.ok("GET", "/auth/me", Value::Null).await["user"]["id"].clone();
    let (bob, role) = bob(&ada, &["accounts.write", "api.create_key"]).await;
    let writing = profile(&bob, "Writing", &["accounts.write"]).await;
    let (writer, _) = key(&bob, "Claude", &writing).await;
    let reading = profile(&bob, "Reading", &["accounts.read"]).await;
    let (reader, _) = key(&bob, "Site", &reading).await;

    let doing = json!({ "values": { "name": "X" } });
    assert_eq!(actions(&read(&reader, "/accounts").await), [""; 0]);
    let (status, error) = refused(&reader, None, "create", doing).await;
    assert_eq!((status, &error["reason"]), (404, &json!("unknown_action")));
    // Archiving takes another right.
    let done = act(&writer, None, "create", json!({ "name": "Durand" })).await;
    let opened = format!("/accounts/records/{}", done["key"].as_str().unwrap());
    let told = actions(&read(&writer, &opened).await);
    assert_eq!(told, ["edit", "make_customer", "add_address"]);

    // Nobody gives a record to someone whose records they do not see.
    let own = json!({ "name": "Bob", "permissions": ["accounts.write", "api.create_key"],
        "scopes": { "accounts.read": "own" } });
    ada.ok("PUT", &role, own).await;
    let create = describe(&writer, None, "create").await;
    assert_eq!(
        create["parameters"][2]["values"].as_array().unwrap().len(),
        1
    );
    let doing = json!({ "values": { "name": "X", "assigned_user_id": me } });
    let (_, error) = refused(&writer, None, "create", doing).await;
    assert_eq!(errors(&error), ["assigned_user_id: owner_out_of_sight"]);
}

#[sqlx::test(migrations = false)]
async fn an_object_of_the_company_has_the_same_actions(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let fields = schema_of(&recette, "m_sales.deal").await;
    let mut amount = field("amount", "Montant", "number");
    amount["required"] = json!(true);
    recette.ok("POST", &fields, amount).await;
    recette
        .ok("POST", &fields, field("size", "Taille", "text"))
        .await;
    // Its list is in the menu.
    let page = json!({ "key": "follow_up", "labels": { "fr": "Suivi" } });
    recette.ok("POST", PAGES, page).await;
    let shown = json!([list("list", None)]);
    arrange(&recette, "follow_up", json!({ "in_menu": true }), shown).await;
    let page = "m_sales:page:follow_up.read";
    let all = ["m_sales:deal.write", "m_sales:deal.archive", page];
    let agent = program(&recette, &all).await;
    let views = read(&agent, "").await;
    let view = views["views"][0]["name"]
        .as_str()
        .unwrap_or_else(|| panic!("{views}"))
        .to_owned();
    let create = format!("/v1/views/{view}/actions/create");

    // Nobody types while the settings change.
    assert_eq!(
        actions(&read(&agent, &format!("/{view}")).await),
        ["!create"]
    );
    let told = agent.ok("GET", &create, Value::Null).await;
    assert_eq!(told["unavailable"]["reason"], "records_locked");
    assert_eq!(told["unavailable"]["text"], "Saisie en pause");
    let doing = json!({ "values": { "name": "Usine", "extended.amount": 3 } });
    let (status, answer) = agent.send("POST", &create, doing.clone()).await;
    assert_eq!(status, 409);
    assert_eq!(answer["error"]["reason"], "records_locked");

    close(&recette).await;
    let told = agent.ok("GET", &create, Value::Null).await;
    assert_eq!(told["label"], "Nouvelle fiche");
    let told = parameters(&told);
    let names: Vec<_> = told.as_object().unwrap().keys().cloned().collect();
    assert!(names.contains(&"extended.amount*".to_owned()), "{names:?}");
    // The rest is filled in later, on its page.
    assert!(!names.contains(&"extended.size".to_owned()), "{names:?}");
    let (_, answer) = agent.send("POST", &create, json!({ "values": {} })).await;
    let mut wrong = errors(&answer["error"]);
    wrong.sort();
    assert_eq!(wrong, ["extended.amount: required", "name: required"]);
    let done = agent.ok("POST", &create, doing).await;
    let record = format!("/v1/views/{view}/records/{}", done["key"].as_str().unwrap());
    let edit = format!("{record}/actions/edit");
    let request = agent.ok("GET", &edit, Value::Null).await["request"].clone();
    let doing = json!({ "values": { "extended.size": "XL" }, "request": request });
    agent.ok("POST", &edit, doing).await;
    let told = parameters(&agent.ok("GET", &edit, Value::Null).await);
    assert_eq!(told["name*"], "Usine");
    assert_eq!(told["extended.amount*"], 3);
    assert_eq!(told["extended.size"], "XL");
    open(&recette).await;
    let opened = agent.ok("GET", &record, Value::Null).await;
    assert_eq!(actions(&opened), ["!edit", "!archive"]);
}

#[sqlx::test(migrations = false)]
async fn a_record_is_again_what_its_module_says(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let fields = schema_of(&recette, "m_sales.deal").await;
    let price = field("price", "Prix", "number");
    recette.ok("POST", &fields, price).await;
    let given = json!({ "name": "Essentiel", "extended": { "price": 29 } });
    let reference = "/schemas/modules/sales/objects/deal/reference";
    let made = recette.ok("POST", reference, given).await;
    let page = json!({ "key": "follow_up", "labels": { "fr": "Suivi" } });
    recette.ok("POST", PAGES, page).await;
    let shown = json!([list("list", None)]);
    arrange(&recette, "follow_up", json!({ "in_menu": true }), shown).await;
    close(&recette).await;
    let all = ["m_sales:deal.write", "m_sales:page:follow_up.read"];
    let agent = program(&recette, &all).await;
    let views = read(&agent, "").await;
    let view = views["views"][0]["name"].as_str().unwrap().to_owned();
    let record = format!(
        "/v1/views/{view}/records/{}",
        made["record_id"].as_str().unwrap()
    );
    let now = async || agent.ok("GET", &record, Value::Null).await;
    assert_eq!(actions(&now().await), ["edit"]);

    let edit = format!("{record}/actions/edit");
    let request = agent.ok("GET", &edit, Value::Null).await["request"].clone();
    let doing = json!({ "values": { "extended.price": 35 }, "request": request });
    agent.ok("POST", &edit, doing).await;
    assert_eq!(actions(&now().await), ["edit", "take_back"]);
    let back = format!("{record}/actions/take_back");
    let (status, answer) = agent.send("POST", &back, json!({ "values": {} })).await;
    assert_eq!(status, 422);
    assert_eq!(answer["error"]["reason"], "describe_first");
    let told = agent.ok("GET", &back, Value::Null).await;
    assert_eq!(told["label"], "Reprendre la version du module");
    let doing = json!({ "values": {}, "request": told["request"] });
    agent.ok("POST", &back, doing).await;
    assert_eq!(actions(&now().await), ["edit"]);
    let told = parameters(&agent.ok("GET", &edit, Value::Null).await);
    assert_eq!(told["extended.price"], 29);
}

#[sqlx::test(migrations = false)]
async fn a_preset_fills_the_parameters(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let agent = program(&ada, ACCOUNTS).await;
    let profiles = ada.ok("GET", "/profiles", Value::Null).await;
    let mut profiles = profiles.as_array().unwrap().iter();
    let admin = profiles.find(|one| one["builtin"] == "admin").unwrap();
    let german = preset("accounts", "Allemagne", json!({ "country": "DE" }));
    let german = make(&ada, german).await;
    give(&ada, admin, &[(&german, true)]).await;
    let create = describe(&agent, None, "create").await;
    assert_eq!(parameters(&create)["country"], "DE");
    assert_eq!(create["parameters"].as_array().unwrap().len(), 4);

    // With a choice, it is one of the parameters.
    let fields = json!({ "country": "ES", "website": "https://es.example" });
    let spanish = make(&ada, preset("accounts", "Espagne", fields)).await;
    give(&ada, admin, &[(&german, true), (&spanish, false)]).await;
    let create = describe(&agent, None, "create").await;
    assert_eq!(create["parameters"][0]["name"], "preset");
    assert_eq!(create["parameters"][0]["value"], german["id"]);
    let values = json!({ "preset": spanish["id"], "name": "Garcia" });
    let done = act(&agent, None, "create", values).await;
    let account = format!("/accounts/{}", done["key"].as_str().unwrap());
    let account = ada.ok("GET", &account, Value::Null).await;
    assert_eq!(account["country"], "ES");
    assert_eq!(account["website"], "https://es.example");
    let values = json!({ "values": { "preset": null, "name": "Martin" } });
    let done = agent.ok("POST", &path(None, "create"), values).await;
    let account = format!("/accounts/{}", done["key"].as_str().unwrap());
    let account = ada.ok("GET", &account, Value::Null).await;
    assert_eq!(account["country"], "FR");
}

/// The screens draw the same buttons, with the same reasons.
#[sqlx::test(migrations = false)]
async fn the_screens_have_the_same_buttons(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let (bob, _) = bob(&ada, &["accounts.read"]).await;
    let list = "/views/account/actions";
    let told = ada.ok("GET", list, Value::Null).await;
    assert_eq!(told[0]["key"], "create");
    assert_eq!(told[0]["names"]["fr"], "Nouveau compte");
    assert_eq!(told[0]["off"], Value::Null);
    // Whoever has no right to it sees that it exists, and why it is not for them.
    let told = bob.ok("GET", list, Value::Null).await;
    assert_eq!(told[0]["off"]["reason"], "missing_permission");
    let account = ada.create("Durand", None).await;
    let told = format!("/views/account/records/{account}/actions");
    let told = ada.ok("GET", &told, Value::Null).await;
    let told = told.as_array().unwrap().iter();
    let keys: Vec<_> = told.map(|one| one["key"].as_str().unwrap()).collect();
    let expected = [
        "edit",
        "merge",
        "archive",
        "customize",
        "make_customer",
        "add_address",
        "add_contact",
    ];
    assert_eq!(keys, expected);
    let usual = ada.ok("GET", "/views/account/actions/create", Value::Null);
    let usual = usual.await;
    assert_eq!(usual["usual"]["status"], "prospect");
    assert_eq!(usual["usual"]["country"], "FR");
}
