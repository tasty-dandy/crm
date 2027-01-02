//! What programs read: the lists of the menu and the pages of their records, as the
//! person who has the key sees them.

use axum::body::{Body, to_bytes};
use axum::http::Request;
use crm_kernel::views::Shows;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

use crate::access_profiles::bob;
use crate::api_keys::{key, profile};
use crate::batches::open;
use crate::common::{Client, app, db, inside};
use crate::linked_tables::both;
use crate::modules::{refusal, why};
use crate::objects::{DEAL, DEALS, close, field, id, ready, schema_of};
use crate::users::tenant;

const VIEWS: &str = "/v1/views";
pub const PAGES: &str = "/widgets/pages/sales";

/// A program that sees all that this person sees.
pub async fn program(client: &Client, permissions: &[&str]) -> Client {
    let all = profile(client, "All", permissions).await;
    key(client, "Site web", &all).await.0
}

pub async fn read(client: &Client, path: &str) -> Value {
    client
        .ok("GET", &format!("{VIEWS}{path}"), Value::Null)
        .await
}

fn texts<'a>(list: &'a Value, key: &str) -> Vec<&'a str> {
    let list = list.as_array().unwrap().iter();
    list.map(|one| one[key].as_str().unwrap()).collect()
}

/// The names of the records of a page of a view.
async fn names(client: &Client, path: &str) -> (Vec<String>, i64) {
    let page = read(client, path).await;
    let records = page["records"].as_array().unwrap().iter();
    let names = records.map(|one| one["values"]["name"].as_str().unwrap().to_owned());
    (names.collect(), page["total"].as_i64().unwrap())
}

fn section<'a>(record: &'a Value, name: &str) -> &'a Value {
    let sections = record["sections"].as_array().unwrap();
    let found = sections.iter().find(|one| one["name"] == name);
    found.unwrap_or_else(|| panic!("no {name}: {:?}", texts(&record["sections"], "name")))
}

fn value<'a>(fields: &'a Value, name: &str) -> &'a Value {
    let fields = fields.as_array().unwrap();
    let found = fields.iter().find(|one| one["name"] == name);
    &found.unwrap_or_else(|| panic!("no {name}"))["value"]
}

async fn account(client: &Client, name: &str, more: Value) -> String {
    let mut input = json!({ "name": name, "status": "prospect" });
    for (key, value) in more.as_object().unwrap() {
        input[key] = value.clone();
    }
    id(&client.ok("POST", "/accounts", input).await).to_owned()
}

async fn contact(client: &Client, last_name: &str, account: &str) -> String {
    let input = json!({ "contact": { "first_name": "Ann", "last_name": last_name },
        "emails": [{ "kind": "work", "value": format!("{last_name}@example.com") }],
        "account": { "account_id": account, "job_title": "CEO" } });
    id(&client.ok("POST", "/contacts", input).await).to_owned()
}

#[sqlx::test(migrations = false)]
async fn a_view_has_what_its_screen_shows(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let me = ada.ok("GET", "/auth/me", Value::Null).await["user"]["id"].clone();
    let program = program(&ada, &["accounts.read", "contacts.read"]).await;
    let all = read(&program, "").await;
    let views = &all["views"];
    assert_eq!(texts(views, "name"), ["accounts", "contacts"]);
    assert_eq!(texts(views, "label"), ["Comptes", "Contacts"]);

    let shown = read(&program, "/accounts").await;
    let columns = ["name", "status", "assigned_user_id", "updated_at"];
    assert_eq!(texts(&shown["columns"], "name"), columns);
    let kinds = ["text", "choice", "person", "date_time"];
    assert_eq!(texts(&shown["columns"], "type"), kinds);
    let filters = [
        "search",
        "status",
        "assigned_user_id",
        "industry",
        "archived",
    ];
    assert_eq!(texts(&shown["filters"], "name"), filters);
    assert_eq!(
        texts(&shown["filters"][1]["values"], "key"),
        ["prospect", "customer", "inactive"]
    );
    assert_eq!(shown["filters"][2]["values"][0]["key"], me);
    assert_eq!(shown["sorts"][0]["name"], "name");

    for (name, more) in [
        (
            "Durand",
            json!({ "status": "customer", "assigned_user_id": me }),
        ),
        ("Atelier", json!({ "status": "customer" })),
        ("Zinc", json!({})),
    ] {
        account(&ada, name, more).await;
    }
    let gone = account(&ada, "Gone", json!({})).await;
    ada.ok("POST", &format!("/accounts/{gone}/archive"), Value::Null)
        .await;
    for (query, expected) in [
        ("", vec!["Atelier", "Durand", "Zinc"]),
        ("?status=customer", vec!["Atelier", "Durand"]),
        ("?search=dur", vec!["Durand"]),
        ("?archived=true", vec!["Gone"]),
        ("?archived=false&status=prospect", vec!["Zinc"]),
        ("?search=nobody", vec![]),
    ] {
        let (found, total) = names(&program, &format!("/accounts/records{query}")).await;
        assert_eq!(found, expected, "{query}");
        assert_eq!(total, i64::try_from(expected.len()).unwrap(), "{query}");
    }
    let hers = format!(
        "/accounts/records?assigned_user_id={}",
        me.as_str().unwrap()
    );
    assert_eq!(names(&program, &hers).await.0, ["Durand"]);
    let page = read(&program, "/accounts/records?limit=2&offset=2").await;
    assert_eq!((&page["total"], &page["offset"]), (&json!(3), &json!(2)));
    assert_eq!(page["records"].as_array().unwrap().len(), 1);

    // Values have their text, in the language that is asked for.
    let line = &read(&program, "/accounts/records?search=durand").await["records"][0];
    let values = &line["values"];
    let customer = json!({ "key": "customer", "text": "Client" });
    assert_eq!(values["status"], customer);
    assert_eq!(
        values["assigned_user_id"],
        json!({ "key": me, "name": "Ada" })
    );
    assert!(values["updated_at"].as_str().unwrap().ends_with('Z'));
    let english = Request::get("/api/v1/views/accounts")
        .header("authorization", format!("Bearer {}", program.token))
        .header("accept-language", "en-GB, fr;q=0.5")
        .body(Body::empty());
    let english = app.clone().oneshot(english.unwrap()).await.unwrap();
    let english = to_bytes(english.into_body(), usize::MAX).await.unwrap();
    let english: Value = serde_json::from_slice(&english).unwrap();
    assert_eq!(
        (&english["name"], &english["label"]),
        (&json!("accounts"), &json!("Accounts"))
    );

    // Each refusal says what there is instead.
    for (path, expected, known) in [
        ("/modules", refusal(404, "view", "unknown_view"), ""),
        (
            "/accounts/records?sector=x",
            refusal(422, "sector", "unknown_filter"),
            "industry",
        ),
        (
            "/accounts/records?status=client",
            refusal(422, "status", "unknown_filter_value"),
            "customer",
        ),
        (
            "/accounts/records?assigned_user_id=x",
            refusal(422, "assigned_user_id", "unknown_filter_value"),
            me.as_str().unwrap(),
        ),
        (
            "/accounts/records?sort=status",
            refusal(422, "sort", "unknown_sort"),
            "name",
        ),
        (
            "/accounts/records?archived=yes",
            refusal(422, "archived", "unknown_filter_value"),
            "true",
        ),
        (
            "/accounts/records?status=customer&status=prospect",
            refusal(422, "status", "given_twice"),
            "",
        ),
        (
            "/accounts/records?limit=201",
            refusal(422, "limit", "out_of_range"),
            "",
        ),
        (
            "/accounts/records?search=%00",
            refusal(422, "search", "forbidden_character"),
            "",
        ),
    ] {
        let answer = program.get(&format!("{VIEWS}{path}")).await;
        assert_eq!(why(&answer), expected, "{path}");
        let told = answer.1["error"]["known"].to_string();
        assert!(told.contains(known), "{path}: {told}");
    }
}

#[sqlx::test(migrations = false)]
async fn a_record_opens_with_its_sections(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let fields = schema_of(&ada, "accounts").await;
    ada.ok("POST", &fields, field("size", "Taille", "number"))
        .await;
    let program = program(&ada, &["accounts.read", "contacts.read"]).await;
    let parent = account(&ada, "Groupe", json!({})).await;
    let durand = account(&ada, "Durand", json!({ "parent_id": parent })).await;
    let address = json!({ "kind": "billing", "line1": "1 rue A", "city": "Lyon", "country": "FR",
                          "is_primary": true });
    ada.ok("POST", &format!("/accounts/{durand}/addresses"), address)
        .await;
    let mut people = Vec::new();
    for name in ["Aa", "Bb", "Cc"] {
        people.push(contact(&ada, name, &durand).await);
    }

    let records = "/accounts/records";
    let opened = read(&program, &format!("{records}/{durand}")).await;
    assert_eq!(
        (&opened["name"], &opened["key"]),
        (&json!("Durand"), &json!(durand))
    );
    assert_eq!(opened["archived_at"], Value::Null);
    let screen = ada
        .ok("GET", &format!("/accounts/{durand}"), Value::Null)
        .await;
    assert_eq!(opened["version"], screen["version"]);
    assert_eq!(value(&opened["fields"], "city"), "Lyon");
    let linked = json!({ "key": parent, "name": "Groupe", "view": "accounts" });
    assert_eq!(value(&opened["fields"], "parent_id"), &linked);

    // The same sections as on the page, in the same order.
    let page = format!("/widgets/screens/account/page?record={durand}");
    let page = ada.ok("GET", &page, Value::Null).await.to_string();
    let places = texts(&opened["sections"], "name");
    let places: Vec<_> = places
        .iter()
        .map(|name| page.find(&format!("\"{name}\"")))
        .collect();
    assert!(
        places.iter().all(Option::is_some) && places.is_sorted(),
        "{places:?}"
    );
    let properties = opened["sections"].as_array().unwrap().iter();
    let properties = properties.filter(|one| one["type"] == "fields");
    let size = properties
        .flat_map(|one| one["fields"].as_array().unwrap())
        .find(|one| one["name"] == "size")
        .unwrap();
    assert_eq!(
        (&size["label"], &size["value"]),
        (&json!("Taille"), &Value::Null)
    );
    let addresses = section(&opened, "accounts.addresses");
    let city = &addresses["lines"][0]["values"]["city"];
    assert_eq!((&addresses["total"], city), (&json!(1), &json!("Lyon")));

    // Only the first lines, then the others.
    let contacts = section(&opened, "contacts.contacts");
    assert_eq!(
        (&contacts["total"], &contacts["view"]),
        (&json!(3), &json!("contacts"))
    );
    let first = format!("{records}/{durand}?section=contacts.contacts&limit=2");
    let first = read(&program, &first).await;
    let rest = format!("{records}/{durand}?section=contacts.contacts&limit=2&offset=2");
    let rest = read(&program, &rest).await;
    let mut found = Vec::new();
    for part in [&first, &rest] {
        assert_eq!(part["sections"].as_array().unwrap().len(), 1);
        let section = section(part, "contacts.contacts");
        assert_eq!(section["total"], 3);
        found.extend(
            texts(&section["lines"], "key")
                .into_iter()
                .map(str::to_owned),
        );
    }
    assert_eq!(found, people);

    // From there, each one opens with the view and the key that came with it.
    let of_contact = format!("/contacts/records/{}", people[0]);
    let person = read(&program, &of_contact).await;
    let accounts = section(&person, "contacts.accounts");
    assert_eq!(accounts["lines"][0]["key"], json!(durand));
    assert_eq!(accounts["view"], "accounts");
    let of = format!("/contacts/records?account_id={durand}");
    assert_eq!(read(&program, &of).await["total"], 3);

    // The history tells what changed.
    let account = json!({ "name": "Durand", "status": "customer", "parent_id": null,
                          "extended": { "size": 12 } });
    let changed = json!({ "version": opened["version"], "account": account });
    ada.ok("PUT", &format!("/accounts/{durand}"), changed).await;
    let opened = read(&program, &format!("{records}/{durand}")).await;
    let history = opened["sections"].as_array().unwrap().iter();
    let history = history
        .filter(|one| one["type"] == "lines")
        .find(|one| texts(&one["columns"], "name").contains(&"changes"))
        .unwrap();
    let last = &history["lines"][0]["values"];
    assert_eq!(last["event"]["key"], "account.updated");
    assert_eq!(last["person"], "Ada");
    let changes = last["changes"].as_array().unwrap();
    let change = |field: &str| {
        let found = changes.iter().find(|one| one["field"]["key"] == field);
        let found = found.unwrap_or_else(|| panic!("no {field}: {changes:?}"));
        (found["before"].clone(), found["after"].clone())
    };
    let status = |key: &str, text: &str| json!({ "key": key, "text": text });
    let customer = status("customer", "Client");
    assert_eq!(change("status"), (status("prospect", "Prospect"), customer));
    assert_eq!(change("parent_id"), (linked, Value::Null));
    assert_eq!(change("size"), (Value::Null, json!(12)));

    // An archived one opens too, and says so.
    ada.ok("POST", &format!("/accounts/{durand}/archive"), Value::Null)
        .await;
    let opened = read(&program, &format!("{records}/{durand}")).await;
    assert!(opened["archived_at"].is_string());

    for (path, field, reason) in [
        (format!("/accounts/records/{}", people[0]), "-", "-"),
        ("/accounts/records/x".to_owned(), "-", "-"),
        (
            format!("/accounts/records/{durand}?section=nothing"),
            "section",
            "unknown_section",
        ),
    ] {
        let answer = program.get(&format!("{VIEWS}{path}")).await;
        assert_eq!(why(&answer), refusal(404, field, reason), "{path}");
    }
}

/// What the modules show by themselves on a page, which only them can tell.
fn told_by_modules(screen: &str) -> Vec<&'static str> {
    let modules = crm_app::modules();
    let supplied = modules.iter().flat_map(|module| module.supplied());
    let told = supplied.filter(|one| one.screen == screen && one.shows == Shows::Part);
    told.map(|one| one.key).collect()
}

#[sqlx::test(migrations = false)]
async fn every_part_of_a_page_is_told(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    both(&recette).await;
    close(&recette).await;
    let usine = json!({ "name": "Usine", "assigned_user_id": null });
    let usine = recette.ok("POST", DEALS, usine).await;
    let durand = account(&recette, "Durand", json!({})).await;
    let ann = contact(&recette, "Aa", &durand).await;
    let number = json!({ "extended": { "number": "C-1" } });
    let contracts = "m_sales.base__accounts__contracts";
    let path = format!("/linked/{contracts}/{durand}");
    recette.ok("POST", &path, number).await;

    let given = ["accounts.read", "contacts.read", "m_sales:deal.read"];
    let program = program(&recette, &given).await;
    for (view, record, screen) in [
        ("accounts", &durand, "account"),
        ("contacts", &ann, "contact"),
    ] {
        for part in told_by_modules(screen) {
            let path = format!("/{view}/records/{record}?section={part}");
            let opened = read(&program, &path).await;
            assert_eq!(section(&opened, part)["broken"], false, "{part}");
        }
    }
    let opened = read(&program, &format!("/accounts/records/{durand}")).await;
    let linked = opened["sections"].as_array().unwrap().iter();
    let linked = linked
        .filter(|one| one["name"].as_str().unwrap().contains(contracts))
        .collect::<Vec<_>>();
    assert_eq!(linked[0]["lines"][0]["values"]["number"], "C-1");
    // Its page is not in the menu: nothing leads to it.
    let path = format!("{VIEWS}/accounts/records/{}", id(&usine));
    assert_eq!(program.status("GET", &path, Value::Null).await, 404);
}

#[sqlx::test(migrations = false)]
async fn what_the_person_does_not_see_does_not_exist(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let (bob, role) = bob(&ada, &["accounts.read", "api.create_key"]).await;
    let own = json!({ "name": "Bob", "permissions": ["accounts.read", "api.create_key"],
                      "scopes": { "accounts.read": "own" } });
    ada.ok("PUT", &role, own).await;
    let me = bob.ok("GET", "/auth/me", Value::Null).await["user"]["id"].clone();
    let hidden = account(&ada, "Hidden", json!({})).await;
    let more = json!({ "assigned_user_id": me, "parent_id": hidden });
    let mine = account(&ada, "Mine", more).await;
    contact(&ada, "Aa", &mine).await;
    let program = program(&bob, &["accounts.read"]).await;

    assert_eq!(
        texts(&read(&program, "").await["views"], "name"),
        ["accounts"]
    );
    let answer = program.get(&format!("{VIEWS}/contacts")).await;
    assert_eq!(why(&answer), refusal(404, "view", "unknown_view"));
    let (found, total) = names(&program, "/accounts/records").await;
    assert_eq!((found, total), (vec!["Mine".to_owned()], 1));
    let hidden_one = format!("{VIEWS}/accounts/records/{hidden}");
    assert_eq!(program.status("GET", &hidden_one, Value::Null).await, 404);
    let opened = read(&program, &format!("/accounts/records/{mine}")).await;
    assert!(!opened.to_string().contains("Hidden"));
    let parent = json!({ "key": hidden, "name": null, "view": "accounts" });
    assert_eq!(value(&opened["fields"], "parent_id"), &parent);
    let names = texts(&opened["sections"], "name");
    assert!(!names.contains(&"contacts.contacts"), "{names:?}");
    // Only those whose records are seen can be asked for.
    let filters = read(&program, "/accounts").await["filters"].clone();
    assert_eq!(texts(&filters[2]["values"], "key"), [me.as_str().unwrap()]);
}

pub fn list(key: &str, columns: Option<Value>) -> Value {
    let mut list = json!({ "type": "list", "key": key, "object": DEAL });
    if let Some(columns) = columns {
        list["columns"] = columns;
    }
    list
}

/// Changes a page: its settings, and what is on it. Whatever the programs read.
pub async fn arrange(client: &Client, key: &str, more: Value, content: Value) {
    let input = arranged(client, key, more, content).await;
    client.accept("PUT", &format!("{PAGES}/{key}"), input).await;
}

/// What to send for it.
pub async fn arranged(client: &Client, key: &str, more: Value, content: Value) -> Value {
    let all = client.ok("GET", "/widgets/pages", Value::Null).await;
    let mut pages = all.as_array().unwrap().iter();
    let page = pages.find(|one| one["key"] == key).unwrap();
    let layout = format!("/widgets/screens/m_sales:page:{key}/layout");
    let layout = client.ok("GET", &layout, Value::Null).await;
    let sections = json!([{ "key": "main", "width": "full", "arrangement": "top",
                            "content": content }]);
    let mut input = json!({
        "version": page["version"], "labels": page["labels"], "in_menu": page["in_menu"],
        "follows": page["follows"], "roles": page["roles"],
        "layout": { "version": layout["version"], "sections": sections },
    });
    for (key, value) in more.as_object().unwrap() {
        input[key] = value.clone();
    }
    input
}

#[sqlx::test(migrations = false)]
async fn a_list_put_in_the_menu_is_a_view(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let fields = schema_of(&recette, "m_sales.deal").await;
    let amount = field("amount", "Montant", "number");
    recette.ok("POST", &fields, amount).await;
    let page = json!({ "key": "follow_up", "labels": { "fr": "Suivi" } });
    recette.ok("POST", PAGES, page).await;
    let (deals, page) = ("m_sales:deal.read", "m_sales:page:follow_up.read");
    let program = program(&recette, &["accounts.read", deals, page]).await;
    let views = async || {
        let all = read(&program, "").await["views"].clone();
        let all = all.as_array().unwrap().iter();
        all.map(|one| {
            let text = |key: &str| one[key].as_str().unwrap().to_owned();
            (text("name"), text("label"))
        })
        .collect::<Vec<_>>()
    };
    let view = |name: &str, label: &str| (name.to_owned(), label.to_owned());
    let accounts = view("accounts", "Comptes");
    let (one, two) = ("sales.follow_up.list", "sales.follow_up.other");

    // Neither out of the menu, nor without a list.
    arrange(
        &recette,
        "follow_up",
        json!({}),
        json!([list("list", None)]),
    )
    .await;
    assert_eq!(views().await, std::slice::from_ref(&accounts));
    let in_menu = json!({ "in_menu": true });
    arrange(&recette, "follow_up", in_menu.clone(), json!([])).await;
    assert_eq!(views().await, std::slice::from_ref(&accounts));
    let only = json!([list("list", None)]);
    arrange(&recette, "follow_up", in_menu.clone(), only.clone()).await;
    assert_eq!(views().await, [accounts.clone(), view(one, "Suivi")]);
    close(&recette).await;
    let usine = json!({ "name": "Usine", "assigned_user_id": null, "extended": { "amount": 5 } });
    let usine = recette.ok("POST", DEALS, usine).await;
    let shown = read(&program, &format!("/{one}")).await;
    let columns = [
        "name",
        "amount",
        "assigned_user_id",
        "created_at",
        "updated_at",
    ];
    assert_eq!(texts(&shown["columns"], "name"), columns);
    let sorts = ["name", "-name", "-created_at", "created_at", "-updated_at"];
    assert_eq!(texts(&shown["sorts"], "name"), sorts);
    let lines = read(&program, &format!("/{one}/records?sort=-created_at")).await;
    assert_eq!(lines["records"][0]["key"], usine["id"]);
    assert_eq!(lines["records"][0]["values"]["amount"], 5);
    let opened = format!("/{one}/records/{}", id(&usine));
    let opened = read(&program, &opened).await;
    assert_eq!(
        (&opened["name"], &opened["view"]),
        (&json!("Usine"), &json!(one))
    );

    open(&recette).await;
    // What changes on the page does in the view, which keeps its name.
    let renamed = json!({ "labels": { "fr": "Affaires" }, "follows": "account" });
    let chosen = json!(["record.updated_at", "amount"]);
    let both = json!([list("list", Some(chosen)), list("other", None)]);
    arrange(&recette, "follow_up", renamed, both).await;
    let expected = [
        accounts,
        view(one, "Affaires – Opportunités"),
        view(two, "Affaires – Opportunités"),
    ];
    assert_eq!(views().await, expected);
    let shown = read(&program, &format!("/{one}")).await;
    let columns = ["name", "updated_at", "amount"];
    assert_eq!(texts(&shown["columns"], "name"), columns);
    let line = read(&program, &format!("/{one}/records")).await;
    let values = line["records"][0]["values"].as_object().unwrap();
    assert_eq!(values.len(), 3);

    // The screens read the same columns.
    let screen = "/views/m_sales:deal?columns=record.updated_at,amount";
    let screen = recette.ok("GET", screen, Value::Null).await;
    assert_eq!(texts(&screen["columns"], "key"), columns);

    // A page that the owner of the key cannot open gives nothing.
    let closed = recette
        .ok(
            "POST",
            "/roles",
            json!({ "name": "Closed", "permissions": [] }),
        )
        .await;
    let only_for = json!({ "roles": [closed["id"]] });
    arrange(&recette, "follow_up", only_for, only).await;
    let out = json!({ "in_menu": false });
    arrange(&recette, "follow_up", out, json!([list("list", None)])).await;
    let answer = program.get(&format!("{VIEWS}/{one}/records")).await;
    assert_eq!(why(&answer), refusal(404, "view", "unknown_view"));
}

#[sqlx::test(migrations = false)]
async fn a_widget_gives_its_data(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let durand = account(&ada, "Durand", json!({})).await;
    for name in ["Aa", "Bb", "Cc"] {
        contact(&ada, name, &durand).await;
    }
    let steps = json!({ "key": "steps", "labels": { "fr": "Étapes" }, "component": "rail",
        "object": "account", "definition": { "steps":
            { "type": "choice", "information": "status" } } });
    ada.ok("POST", "/widgets", steps).await;
    let layout = ada
        .ok("GET", "/widgets/screens/account/layout", Value::Null)
        .await;
    let sections = json!([{ "key": "top", "labels": { "fr": "En haut" }, "width": "full",
        "arrangement": "top", "content": [
            { "type": "widget", "key": "steps", "widget": "steps", "path": [],
              "from": "account" }] }]);
    let input = json!({ "version": layout["version"], "sections": sections });
    ada.ok("PUT", "/widgets/screens/account/layout", input)
        .await;
    let program = program(&ada, &["accounts.read"]).await;
    let opened = read(&program, &format!("/accounts/records/{durand}")).await;
    let steps = section(&opened, "steps");
    assert_eq!(
        (&steps["label"], &steps["within"]),
        (&json!("Étapes"), &json!(["En haut"]))
    );
    assert_eq!(steps["total"], 3);
    let first = &steps["lines"][0]["values"];
    assert_eq!(
        first["step"],
        json!({ "key": "prospect", "text": "Prospect" })
    );
    assert!(first["state"]["text"].is_string());
}

#[sqlx::test(migrations = false)]
async fn pages_of_a_big_list_miss_nothing(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    // Many have the same name.
    sqlx::raw_sql(
        "ALTER TABLE accounts.accounts DISABLE TRIGGER USER;
         INSERT INTO accounts.accounts (id, name, status)
         SELECT gen_random_uuid(), 'A' || n % 7, 'prospect' FROM generate_series(1, 450) n;
         ALTER TABLE accounts.accounts ENABLE TRIGGER USER",
    )
    .execute(&inside(&pool, "Tenant").await)
    .await
    .unwrap();
    let program = program(&ada, &["accounts.read"]).await;
    let mut keys = Vec::new();
    for offset in [0, 200, 400] {
        let page = format!("/accounts/records?limit=200&offset={offset}");
        let page = read(&program, &page).await;
        assert_eq!(page["total"], 450);
        keys.extend(
            texts(&page["records"], "key")
                .into_iter()
                .map(str::to_owned),
        );
    }
    assert_eq!(keys.len(), 450);
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), 450);
}

#[sqlx::test(migrations = false)]
async fn anyone_reads_the_contract(pool: PgPool) {
    let app = app(&db(&pool).await);
    let request = Request::get("/api/v1/openapi.json").body(Body::empty());
    let answer = app.oneshot(request.unwrap()).await.unwrap();
    assert_eq!(answer.status(), 200);
    let contract = to_bytes(answer.into_body(), usize::MAX).await.unwrap();
    let contract: Value = serde_json::from_slice(&contract).unwrap();
    assert_eq!(contract["openapi"], "3.1.0");
}
