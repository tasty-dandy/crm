//! The page of a contact, arranged as that of an account is.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::backups::{BACKUPS, go_back, join_as};
use crate::batches::open;
use crate::common::{Client, app, client, db};
use crate::copies::company;
use crate::modules::{change, refusal, why};
use crate::objects::{DEAL, DEALS, close, field, id, ready, schema_of};
use crate::removal::{SALES, apply, delete, get};

const LAYOUT: &str = "/widgets/screens/contact/layout";
const WIDGETS: &str = "/widgets";
/// The way from a contact to the opportunities that lead to it.
const ITS_DEALS: &str = "m_sales:deal.buyer";

/// What the program shows, in the order that the page had before it was arranged.
const WIDE: [&str; 6] = [
    "workflows.contact",
    "relations.contact",
    "contacts.reaches",
    "contacts.accounts",
    "contacts.properties",
    "contacts.owner",
];

fn supplied(key: &str) -> Value {
    json!({ "type": "supplied", "key": key })
}

fn number(key: &str, object: &str) -> Value {
    json!({ "key": key, "labels": { "fr": key }, "component": "number", "object": object,
            "definition": { "places": { "value": [
                { "type": "calculation", "calculation": "count" }] } } })
}

fn at(key: &str, path: &[&str]) -> Value {
    json!({ "type": "widget", "key": key, "widget": key, "path": path })
}

fn section(key: &str, content: &[Value]) -> Value {
    json!({ "key": key, "width": "full", "arrangement": "top", "content": content })
}

async fn louise(client: &Client, account: Option<&str>) -> String {
    let contact = json!({ "first_name": "Louise", "last_name": "Bertin" });
    let mut input = json!({ "contact": contact });
    if let Some(account) = account {
        input["account"] = json!({ "account_id": account });
    }
    let made = client.ok("POST", "/contacts", input).await;
    id(&made).to_owned()
}

/// Width and keys of each section, as people see them.
async fn shown(client: &Client, contact: &str, more: &str) -> Vec<(String, Vec<String>)> {
    let path = format!("/widgets/screens/contact/page?record={contact}{more}");
    let page = get(client, &path).await;
    let sections = page["sections"].as_array().unwrap().iter();
    let text = |value: &Value| value.as_str().unwrap().to_owned();
    let told = |section: &Value| {
        let content = section["content"].as_array().unwrap().iter();
        (
            text(&section["width"]),
            content.map(|one| text(&one["key"])).collect(),
        )
    };
    sections.map(told).collect()
}

/// What is in all the sections, in order.
async fn keys(client: &Client, contact: &str) -> Vec<String> {
    let sections = shown(client, contact, "").await.into_iter();
    sections.flat_map(|(_, content)| content).collect()
}

async fn put(client: &Client, version: &Value, sections: Value, removed: Value) -> Value {
    let input = json!({ "version": version, "sections": sections, "removed": removed });
    client.ok("PUT", LAYOUT, input).await
}

#[sqlx::test(migrations = false)]
async fn it_stays_as_it_was_until_someone_arranges_it(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    recette.ok("PUT", SALES, change("Ventes", &["base"])).await;
    let table = json!({ "object": "contacts", "key": "badges", "labels": { "fr": "Badges" } });
    recette
        .ok("POST", &format!("{SALES}/linked_tables"), table)
        .await;
    // A copy that is being changed takes no record.
    close(&recette).await;
    let quai = recette.create("Quai", None).await;
    let louise = louise(&recette, Some(&quai)).await;

    // The tables that the company linked come last, as before.
    let linked = "linked.m_sales.base__contacts__badges";
    let wide: Vec<_> = WIDE.into_iter().chain([linked]).map(String::from).collect();
    let expected = [
        ("two_thirds".to_owned(), wide),
        ("third".to_owned(), vec!["contacts.history".to_owned()]),
    ];
    assert_eq!(shown(&recette, &louise, "").await, expected);
    // As it was at some time: the same, without what is only about today.
    let [(two_thirds, mut wide), third] = expected;
    wide.remove(0);
    let past = shown(&recette, &louise, "&past=true").await;
    assert_eq!(past, [(two_thirds, wide), third]);
    let layout = get(&recette, LAYOUT).await;
    assert_eq!(
        (&layout["version"], &layout["changed"]),
        (&Value::Null, &Value::Null)
    );
}

#[sqlx::test(migrations = false)]
async fn everything_moves_goes_and_comes_back(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let quai = client.create("Quai", None).await;
    let first = louise(&client, Some(&quai)).await;
    let other = louise(&client, None).await;
    client
        .ok("POST", WIDGETS, number("colleagues", "contact"))
        .await;
    client
        .ok("POST", WIDGETS, number("companies", "account"))
        .await;

    // Each of them is somewhere else, and one widget starts from the contact.
    let mut moved = [
        "contacts.history",
        "contacts.owner",
        "contacts.properties",
        "contacts.accounts",
        "contacts.reaches",
    ]
    .map(supplied)
    .to_vec();
    moved.push(at("companies", &["accounts"]));
    let saved = put(
        &client,
        &Value::Null,
        json!([section("mine", &moved)]),
        json!([]),
    )
    .await;
    let expected = [
        "contacts.history",
        "contacts.owner",
        "contacts.properties",
        "contacts.accounts",
        "contacts.reaches",
        "companies",
        "workflows.contact",
        "relations.contact",
    ];
    // Every contact is shown that way.
    for contact in [&first, &other] {
        assert_eq!(keys(&client, contact).await, expected);
    }
    for (contact, accounts) in [(&first, 1), (&other, 0)] {
        let path = format!("/widgets/screens/contact/data/companies?record={contact}");
        let data = get(&client, &path).await;
        assert_eq!(data["rows"][0]["values"][0], accounts);
    }
    // When it was arranged, for those who read it.
    let read = get(&client, LAYOUT).await;
    assert_eq!(read["changed"], saved["changed"]);
    assert!(read["changed"]["at"].is_string());

    // Each of them can go, then come back.
    let all: Vec<_> = WIDE.into_iter().chain(["contacts.history"]).collect();
    let saved = put(&client, &saved["version"], json!([]), json!(all)).await;
    assert_eq!(keys(&client, &first).await, Vec::<String>::new());
    let back = json!([section("mine", &[supplied("contacts.reaches")])]);
    let others: Vec<_> = all
        .iter()
        .filter(|key| **key != "contacts.reaches")
        .collect();
    let saved = put(&client, &saved["version"], back, json!(others)).await;
    assert_eq!(keys(&client, &first).await, ["contacts.reaches"]);

    // Those of an account are not for it.
    let input = json!({ "version": saved["version"], "removed": [],
                        "sections": [section("mine", &[supplied("accounts.owner")])] });
    assert_eq!(client.status("PUT", LAYOUT, input).await, 422);

    // As it came.
    let version = saved["version"].as_str().unwrap();
    client
        .ok(
            "DELETE",
            &format!("{LAYOUT}?version={version}"),
            Value::Null,
        )
        .await;
    assert_eq!(keys(&client, &first).await, all);
}

#[sqlx::test(migrations = false)]
async fn each_sees_and_changes_what_they_may(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = company(&db).await;
    let claire = &norelia.client;
    let quai = claire.create("Quai", None).await;
    let contact = louise(claire, Some(&quai)).await;
    claire
        .ok("POST", WIDGETS, number("companies", "account"))
        .await;
    let joins = async |name: &str, rights: Value| {
        let role = json!({ "name": name, "permissions": rights });
        let role = claire.ok("POST", "/roles", role).await;
        join_as(claire, name, &role["id"]).await
    };
    let paul = joins("paul", json!(["contacts.read", "contacts.write"])).await;
    let hugo = joins("hugo", json!(["contacts.read", "schemas.write"])).await;

    let content = [supplied("contacts.reaches"), at("companies", &["accounts"])];
    let sections = json!([section("top", &content)]);
    let saved = put(claire, &Value::Null, sections.clone(), json!([])).await;
    let everything = keys(claire, &contact).await;
    assert!(everything.contains(&"companies".to_owned()));
    assert!(everything.contains(&"contacts.accounts".to_owned()));
    // Neither the accounts nor the widget about them, whoever arranges the page.
    for person in [&paul, &hugo] {
        assert_eq!(
            keys(person, &contact).await,
            [
                "contacts.reaches",
                "workflows.contact",
                "relations.contact",
                "contacts.properties",
                "contacts.owner",
                "contacts.history"
            ]
        );
        let path = format!("/widgets/screens/contact/data/companies?record={contact}");
        assert_eq!(why(&person.get(&path).await).0, 403);
    }

    // Nobody arranges it without the right to.
    let version = &saved["version"];
    let input = json!({ "version": version, "sections": [], "removed": [] });
    let missing = refusal(403, "-", "missing_permission");
    let answer = paul.send("PUT", LAYOUT, input.clone()).await;
    assert_eq!(why(&answer), missing);
    let reset = format!("{LAYOUT}?version={}", version.as_str().unwrap());
    let answer = paul.send("DELETE", &reset, Value::Null).await;
    assert_eq!(why(&answer), missing);

    // Hugo comes first: Claire replaces nothing without knowing.
    let his = hugo.ok("PUT", LAYOUT, input.clone()).await;
    let answer = claire.send("PUT", LAYOUT, input).await;
    assert_eq!(why(&answer), refusal(409, "-", "layout_changed"));
    let answer = claire.send("DELETE", &reset, Value::Null).await;
    assert_eq!(why(&answer), refusal(409, "-", "layout_changed"));
    let read = get(claire, LAYOUT).await;
    assert_eq!(read["version"], his["version"]);
    assert_eq!(read["changed"]["by"], "hugo");
}

/// « Acheteur » of an opportunity is a contact, and one widget counts them.
async fn dressed(recette: &Client) -> Value {
    recette.ok("PUT", SALES, change("Ventes", &["base"])).await;
    let fields = schema_of(recette, "m_sales.deal").await;
    let mut link = field("buyer", "Acheteur", "link");
    link["target"] = json!("contacts");
    recette.ok("POST", &fields, link).await;
    recette
        .ok("POST", WIDGETS, number("open_deals", DEAL))
        .await
}

async fn arranged(recette: &Client, sections: Value) {
    let version = get(recette, LAYOUT).await["version"].clone();
    put(recette, &version, sections, json!(["contacts.owner"])).await;
}

#[sqlx::test(migrations = false)]
async fn it_goes_wherever_the_settings_go(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette) = ready(&db).await;
    let claire = &norelia.client;
    let widget = dressed(&recette).await;
    let sections = json!([section(
        "top",
        &[supplied("contacts.history"), at("open_deals", &[ITS_DEALS])]
    )]);
    arranged(&recette, sections).await;

    // A widget of a module stays while the page has it, which is named.
    let answer = recette
        .send("DELETE", &format!("{WIDGETS}/{}", id(&widget)), Value::Null)
        .await;
    assert_eq!(why(&answer), refusal(409, "-", "setting_used"));
    let by = &answer.1["error"]["used_by"][0];
    assert_eq!(by["object"], "screen_layout");
    assert_eq!(by["labels"]["fr"], "Fiche d'un contact");

    // In production, with its module.
    apply(&norelia, &copy, &recette, "erase").await;
    let contact = louise(claire, None).await;
    let deal = json!({ "name": "Toiture", "assigned_user_id": null,
                       "extended": { "buyer": contact } });
    claire.ok("POST", DEALS, deal).await;
    let path = format!("/widgets/screens/contact/data/open_deals?record={contact}");
    assert_eq!(get(claire, &path).await["rows"][0]["values"][0], 1);
    let expected = [
        "contacts.history",
        "open_deals",
        "workflows.contact",
        "relations.contact",
        "contacts.reaches",
        "contacts.accounts",
        "contacts.properties",
    ];
    assert_eq!(keys(claire, &contact).await, expected);

    // In another copy.
    let second = norelia.copy(norelia.input("Essais")).await;
    let essais = norelia.within(&second);
    let there = get(&essais, LAYOUT).await;
    let here = get(claire, LAYOUT).await;
    assert_eq!(there["sections"], here["sections"]);
    assert_eq!(there["removed"], json!(["contacts.owner"]));

    // Its module archived, the widget leaves the page, and comes back to its place.
    let content = async |client: &Client| {
        let layout = get(client, LAYOUT).await;
        layout["sections"][0]["content"].as_array().unwrap().len()
    };
    open(&recette).await;
    delete(&recette, SALES).await;
    apply(&norelia, &copy, &recette, "keep").await;
    assert_eq!(content(claire).await, 1);
    open(&recette).await;
    recette
        .ok("POST", &format!("{SALES}/restore"), Value::Null)
        .await;
    apply(&norelia, &copy, &recette, "erase").await;
    assert_eq!(content(claire).await, 2);
    assert_eq!(keys(claire, &contact).await, expected);

    // Arranged again, then taken back from a backup.
    open(&recette).await;
    arranged(&recette, json!([])).await;
    apply(&norelia, &copy, &recette, "erase").await;
    assert_eq!(get(claire, LAYOUT).await["sections"], json!([]));
    let backups = get(claire, BACKUPS).await;
    go_back(claire, &backups[0]).await;
    assert_eq!(get(claire, LAYOUT).await["sections"], here["sections"]);
    assert_eq!(keys(claire, &contact).await, expected);
}

#[sqlx::test(migrations = false)]
async fn what_the_program_shows_has_settings_of_its_own(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let fields = schema_of(&client, "contacts").await;
    let mut ids = Vec::new();
    for (key, label) in [("taste", "Goût"), ("size", "Taille")] {
        let made = client.ok("POST", &fields, field(key, label, "text")).await;
        ids.push(id(&made).to_owned());
    }
    let quai = client.create("Quai", None).await;
    let with = louise(&client, Some(&quai)).await;
    let without = louise(&client, None).await;
    let has = json!({ "type": "related", "relation": "accounts", "quantity": "some",
                      "matching": "all", "conditions": [] });
    let guard = json!({ "labels": { "fr": "A un compte" }, "object": "contact",
                        "definition": { "matching": "all", "conditions": [has] } });
    let guard = client.ok("POST", "/guards", guard).await;

    let set = |key: &str, more: Value| {
        let mut block = supplied(key);
        block
            .as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        block
    };
    let refused = async |block: Value| {
        let input =
            json!({ "version": null, "removed": [], "sections": [section("top", &[block])] });
        why(&client.send("PUT", LAYOUT, input).await)
    };
    let at = |path: &str| format!("sections[0].content[0].{path}");
    let chosen = |list: Value| set("contacts.properties", json!({ "fields": list }));
    assert_eq!(
        refused(set("contacts.owner", json!({ "fields": ["taste"] }))).await,
        refusal(422, &at("fields"), "unsuited_setting")
    );
    assert_eq!(
        refused(chosen(json!(["taste", "color"]))).await,
        refusal(422, &at("fields[1]"), "unknown_information")
    );
    assert_eq!(
        refused(chosen(json!(["taste", "taste"]))).await,
        refusal(422, &at("fields[1]"), "element_twice")
    );
    assert_eq!(
        refused(set("contacts.owner", json!({ "guard": "none" })))
            .await
            .0,
        422
    );

    let properties = json!({ "labels": { "fr": "Préférences" }, "fields": ["size"] });
    let owner = json!({ "labels": { "fr": " " }, "guard": guard["key"] });
    let content = [
        set("contacts.properties", properties),
        set("contacts.owner", owner),
    ];
    let saved = put(
        &client,
        &Value::Null,
        json!([section("top", &content)]),
        json!([]),
    )
    .await;
    let kept = &saved["sections"][0]["content"];
    assert_eq!(kept[0]["labels"]["fr"], "Préférences");
    assert_eq!(kept[0]["fields"], json!(["size"]));
    // Nothing is no title.
    assert_eq!(kept[1].get("labels"), None, "{kept}");

    // Only for those who have an account.
    let owner = "contacts.owner".to_owned();
    assert!(keys(&client, &with).await.contains(&owner));
    assert!(!keys(&client, &without).await.contains(&owner));
    let page = format!("/widgets/screens/contact/page?record={with}");
    let page = get(&client, &page).await;
    assert_eq!(page["sections"][0]["content"][0]["fields"], json!(["size"]));

    // What a page relies on stays.
    let in_use = refusal(409, "-", "setting_used");
    let used = format!("{fields}/{}", ids[1]);
    let answer = client.send("DELETE", &used, Value::Null).await;
    assert_eq!(why(&answer), in_use);
    let answer = client
        .send("DELETE", &format!("/guards/{}", id(&guard)), Value::Null)
        .await;
    assert_eq!(why(&answer), in_use);
    delete(&client, &format!("{fields}/{}", ids[0])).await;
}

#[sqlx::test(migrations = false)]
async fn a_widget_is_changed_with_the_page_that_shows_it(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let made = client
        .ok("POST", WIDGETS, number("companies", "account"))
        .await;
    let sections = json!([section("top", &[at("companies", &["accounts"])])]);
    let input = |version: &Value, of: &Value, widget: Value| {
        json!({ "version": version, "removed": [], "sections": sections,
                "widgets": [{ "type": "changed", "id": made["id"], "version": of, "widget": widget }] })
    };
    let now = async || get(&client, WIDGETS).await[0].clone();

    // Neither of them is saved when one is refused.
    let mut wrong = number("companies", "account");
    wrong["definition"] = json!({ "places": {} });
    let answer = client
        .send("PUT", LAYOUT, input(&Value::Null, &made["version"], wrong))
        .await;
    let (status, field, _) = why(&answer);
    assert_eq!(status, 422);
    assert!(field.starts_with("widgets[0].widget.definition"), "{field}");
    assert_eq!(get(&client, LAYOUT).await["version"], Value::Null);

    let mut other = number("companies", "account");
    other["labels"] = json!({ "fr": "Sociétés" });
    let saved = client
        .ok(
            "PUT",
            LAYOUT,
            input(&Value::Null, &made["version"], other.clone()),
        )
        .await;
    assert_eq!(now().await["labels"]["fr"], "Sociétés");

    // Someone else changed it meanwhile.
    other["labels"] = json!({ "fr": "Firmes" });
    let answer = client
        .send(
            "PUT",
            LAYOUT,
            input(&saved["version"], &made["version"], other),
        )
        .await;
    assert_eq!(why(&answer), refusal(409, "-", "widget_changed"));
    assert_eq!(now().await["labels"]["fr"], "Sociétés");
}
