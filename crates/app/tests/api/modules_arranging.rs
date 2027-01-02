//! Programs arrange a page: its sections, its tabs, and what is in them, one by one or all at
//! once.

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::batches::hold;
use crate::common::{Client, db};
use crate::modules::{refusal, why};
use crate::modules_building::{asked, at, names, parameter};
use crate::modules_fields::given;
use crate::modules_lists::{act, wrongs};
use crate::modules_menus::{element, menu};
use crate::modules_pages::{choice, confirmation};
use crate::modules_view::{found, line, opened, section};
use crate::objects::close;
use crate::views::program;
use crate::workflow_actions::{TICKET, ready};

const RIGHTS: [&str; 5] = [
    "schemas.write",
    "schemas.create_modules",
    "accounts.read",
    "m_support:ticket.read",
    "m_support:delivery.read",
];
const SCREEN: &str = "m_support:page:test";
const TICKETS: &str = "widget:tickets";

async fn done(client: &Client, on: &Value, action: &str, values: Value) -> Value {
    let (status, made) = act(client, on, action, values).await;
    assert_eq!(status, StatusCode::OK, "{action}: {made}");
    made
}

/// What is saved for a screen.
async fn kept(client: &Client, screen: &str) -> Value {
    let path = format!("/widgets/screens/{screen}/layout");
    client.ok("GET", &path, Value::Null).await["sections"].clone()
}

/// The page « Test », where nothing is, and a widget « Tickets » and a number of them.
async fn page(claude: &Client) -> Value {
    let support = found(claude, "", "Support").await["key"].clone();
    let add = |values: Value| {
        let support = support.clone();
        async move { done(claude, &support, "add_widget", values).await }
    };
    add(
        json!({ "labels.fr": "Tickets", "labels.en": "Tickets", "component": "table",
                "object": TICKET, "definition.places.columns": ["information name"] }),
    )
    .await;
    let new = json!({ "labels.fr": "Test", "labels.en": "Test" });
    done(claude, &support, "add_page", new).await["key"].clone()
}

/// Key of what has this key on a page.
async fn part(claude: &Client, page: &Value, key: &str) -> Value {
    let page = opened(claude, &json!({ "key": page })).await;
    let lines = section(&page, "content")["lines"].as_array().unwrap();
    let found = lines.iter().find(|one| one["values"]["key"] == key);
    found.unwrap_or_else(|| panic!("no {key} in {page}"))["key"].clone()
}

/// What can be added there, with the reason of what cannot.
fn offered(form: &Value) -> Vec<String> {
    let all = parameter(form, "what")["values"].as_array().unwrap().iter();
    all.map(|one| match one["unavailable"]["text"].as_str() {
        None => one["text"].as_str().unwrap().to_owned(),
        Some(why) => format!("{}: {why}", one["text"].as_str().unwrap()),
    })
    .collect()
}

#[sqlx::test(migrations = false)]
async fn a_program_fills_a_page(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let claude = program(&recette, &RIGHTS).await;
    let test = page(&claude).await;

    // A section, which nobody sees yet.
    let form = asked(&claude, Some(&test), "add_section").await;
    let all = names(&form["parameters"], "name");
    assert_eq!(all, ["labels.fr", "arrangement", "width"]);
    let made = done(
        &claude,
        &test,
        "add_section",
        json!({ "width": "two_thirds" }),
    )
    .await;
    let note = "Section vide : elle ne se voit pas sur la page.";
    assert_eq!(made["note"], note);
    let top = made["key"].clone();
    let told = opened(&claude, &made).await;
    assert_eq!(menu(&told), ["add", "update", "move", "delete"]);

    // What the « + » of the screen has, and what cannot go there.
    let steps = json!({ "labels.fr": "Fiche", "labels.en": "Record", "component": "details",
                        "object": TICKET, "definition.places.information": ["information name"] });
    let support = found(&claude, "", "Support").await["key"].clone();
    let (status, one) = act(&claude, &support, "add_widget", steps).await;
    assert_eq!(status, StatusCode::OK, "{one}");
    let form = asked(&claude, Some(&top), "add").await;
    let all = offered(&form);
    assert_eq!(all[0], "Section");
    for name in ["La liste « Tickets »", "Tickets", "Nouveau widget"] {
        assert!(all.contains(&name.to_owned()), "{name}: {all:?}");
    }
    let last = all.last().unwrap();
    assert!(
        last.starts_with("Fiche: Il montre une seule fiche, et cette page"),
        "{all:?}"
    );
    let refused = act(&claude, &top, "add", json!({ "what": "widget:record" })).await;
    assert_eq!(
        wrongs(&refused),
        [("what".into(), "widget_kept_away".into())]
    );

    // The widget is placed as the screen does.
    let form = given(&claude, &top, "add", json!({ "what": TICKETS })).await;
    assert_eq!(parameter(&form, "path")["value"], TICKET);
    let widget = done(&claude, &top, "add", json!({ "what": TICKETS })).await;
    let sections = json!([{ "key": "section", "width": "two_thirds", "arrangement": "top",
        "content": [{ "type": "widget", "key": "widget", "widget": "tickets", "from": TICKET,
                      "path": [], "size": "medium" }] }]);
    assert_eq!(kept(&recette, SCREEN).await, sections);
    let told = opened(&claude, &widget).await;
    assert_eq!(menu(&told), ["update", "move", "remove"]);
    let shown = opened(&claude, line(section(&told, "widget"), "Tickets")).await;
    assert!(menu(&shown).contains(&"update".to_owned()), "{shown}");
    let form = asked(&claude, Some(&widget["key"]), "update").await;
    let help = parameter(&form, "widget")["help"].as_str().unwrap();
    assert!(help.contains("sur toutes les pages"), "{form}");

    // A section in a section: both are there, each with its actions.
    let inner = json!({ "what": "section", "labels.fr": "Dedans" });
    let inner = done(&claude, &top, "add", inner).await;
    let told = opened(&claude, &json!({ "key": test })).await;
    let content = section(&told, "content");
    let dedans = line(content, "Dedans");
    assert_eq!(
        (&dedans["values"]["within"], &dedans["values"]["level"]),
        (&json!("section"), &json!(2))
    );
    assert_eq!(dedans["key"], inner["key"]);
    assert_eq!(menu(&opened(&claude, dedans).await).len(), 4);

    // Only the width changes.
    done(&claude, &top, "update", json!({ "width": "half" })).await;
    let now = kept(&recette, SCREEN).await;
    assert_eq!(now[0]["width"], "half");
    assert_eq!(now[0]["content"][0], sections[0]["content"][0]);
    assert_eq!(now[0]["content"][1]["labels"]["fr"], "Dedans");

    // A widget that is made on the way, and a list.
    let new = json!({ "what": "new_widget", "labels.fr": "Combien", "labels.en": "How many",
                      "component": "number", "object": TICKET,
                      "definition.places.value": "count" });
    let form = given(&claude, &inner["key"], "add", new.clone()).await;
    assert!(names(&form["parameters"], "name").contains(&"component".to_owned()));
    done(&claude, &inner["key"], "add", new).await;
    let list = json!({ "what": format!("list:{TICKET}"), "shown": "chosen",
                       "columns": ["record.created_at"] });
    done(&claude, &inner["key"], "add", list).await;
    let now = kept(&recette, SCREEN).await;
    let inside = &now[0]["content"][1]["content"];
    assert_eq!(inside[0]["widget"], "how_many", "{inside}");
    assert_eq!(inside[0]["size"], "small");
    assert_eq!(inside[1]["columns"], json!(["record.created_at"]));

    // Nothing is changed once the settings are locked.
    close(&recette).await;
    hold(&pool, "Recette").await;
    let told = opened(&claude, &made).await;
    assert_eq!(
        menu(&told),
        ["add", "update", "move", "delete"].map(|one| format!("{one}: settings_locked"))
    );
}

#[sqlx::test(migrations = false)]
async fn a_program_moves_and_removes_what_is_on_a_page(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let claude = program(&recette, &RIGHTS).await;
    let test = page(&claude).await;
    let content = json!([
        { "key": "one", "what": "section", "labels.fr": "Un", "arrangement": "left" },
        { "key": "two", "what": "section", "labels.fr": "Deux" },
        { "key": "first", "what": TICKETS, "within": "one", "size": "large", "hide_when_empty": true },
        { "key": "second", "what": TICKETS, "within": "one" },
    ]);
    done(&claude, &test, "arrange", json!({ "content": content })).await;

    // Twice the same widget: each is known by its key on the page.
    let second = part(&claude, &test, "second").await;
    done(&claude, &second, "update", json!({ "size": "small" })).await;
    let first = part(&claude, &test, "first").await;
    let form = asked(&claude, Some(&first), "move").await;
    assert_eq!(parameter(&form, "position")["value"], 1);
    let places = names(&parameter(&form, "within")["values"], "text");
    assert_eq!(places, ["Un", "Deux"]);
    let two = choice(&form, "within", "Deux");
    let form = given(&claude, &first, "move", json!({ "within": two })).await;
    assert_eq!(parameter(&form, "position")["value"], Value::Null);
    let moved = done(&claude, &first, "move", json!({ "within": two })).await;
    assert_eq!(moved["key"], first);
    let now = kept(&recette, SCREEN).await;
    assert_eq!(now[0]["content"][0]["key"], "second");
    assert_eq!(now[0]["content"][0]["size"], "small");
    let there = &now[1]["content"][0];
    assert_eq!(
        (&there["key"], &there["size"], &there["hide_when_empty"]),
        (&json!("first"), &json!("large"), &json!(true))
    );
    let answer = act(&claude, &second, "move", json!({ "position": 0 })).await;
    assert_eq!(
        wrongs(&answer),
        [("position".into(), "out_of_range".into())]
    );

    // What goes with a section is told first.
    let two = part(&claude, &test, "two").await;
    let told = confirmation(&claude, &two, "delete").await;
    assert_eq!(
        told,
        "Tickets quitte cette page. Il reste dans le menu « + »."
    );
    let answer = act(&claude, &two, "delete", json!({})).await;
    assert_eq!(wrongs(&answer), [("confirmed".into(), "required".into())]);
    assert_eq!(kept(&recette, SCREEN).await, now);
    done(&claude, &two, "delete", json!({ "confirmed": true })).await;
    let now = kept(&recette, SCREEN).await;
    assert_eq!(now.as_array().unwrap().len(), 1);
    let one = part(&claude, &test, "one").await;
    let form = asked(&claude, Some(&one), "add").await;
    assert!(offered(&form).contains(&"Tickets".to_owned()), "{form}");
    done(&claude, &second, "remove", json!({})).await;
    assert_eq!(kept(&recette, SCREEN).await[0]["content"], Value::Null);
    let path = at(Some(&second), "remove");
    let gone = claude.send("POST", &path, json!({ "values": {} })).await;
    assert_eq!(gone.0, 404, "{gone:?}");

    // As deep as on the screen, and no more.
    let mut around = one;
    loop {
        let form = asked(&claude, Some(&around), "add").await;
        let section = &parameter(&form, "what")["values"][0];
        let made = act(&claude, &around, "add", json!({ "what": "section" })).await;
        if section["unavailable"].is_null() {
            assert_eq!(made.0, 200, "{made:?}");
            around = made.1["key"].clone();
            continue;
        }
        assert_eq!(section["unavailable"]["reason"], "too_many_section_levels");
        let refused = ("what".to_owned(), "too_many_section_levels".to_owned());
        assert_eq!(wrongs(&made), [refused]);
        break;
    }
}

#[sqlx::test(migrations = false)]
async fn a_program_arranges_a_whole_page(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let claude = program(&recette, &RIGHTS).await;
    let test = page(&claude).await;

    // Two sections, one of them in tabs. What is in them is placed by key.
    let content = json!([
        { "key": "top", "what": "section", "labels.fr": "Haut" },
        { "key": "numbers", "what": TICKETS, "within": "top" },
        { "key": "tabs", "what": "section", "arrangement": "tabs", "width": "half" },
        { "key": "open", "what": "tab", "within": "tabs", "labels.fr": "Ouverts" },
        { "key": "done", "what": "tab", "within": "tabs", "labels.fr": "Faits" },
        { "key": "inside", "what": "section", "within": "open" },
        { "what": format!("list:{TICKET}"), "within": "inside" },
    ]);
    let made = done(&claude, &test, "arrange", json!({ "content": content })).await;
    assert_eq!(made["key"], test);
    assert_eq!(
        made["parts"]["added"].as_array().unwrap().len(),
        7,
        "{made}"
    );
    assert_eq!(
        made["note"],
        "Vides, donc pas visibles sur la page : Faits."
    );
    let now = kept(&recette, SCREEN).await;
    assert_eq!(now[0]["content"][0]["widget"], "tickets");
    assert_eq!(now[1]["tabs"][0]["labels"]["fr"], "Ouverts");
    let inside = &now[1]["tabs"][0]["sections"][0];
    assert_eq!(inside["content"][0]["type"], "list");

    // All that is refused, each with its line. Nothing is saved.
    let wrong = json!({ "content": [
        { "key": "top", "width": "third" },
        { "what": "widget:nobody", "within": "top" },
        { "key": "numbers", "within": "nowhere" },
        { "what": "section", "within": "tabs" },
        { "key": "open", "labels.fr": null },
    ] });
    let answer = act(&claude, &test, "arrange", wrong).await;
    assert_eq!(wrongs(&answer)[0].0, "content[1].what", "{answer:?}");
    let wrong = json!({ "content": [
        { "key": "top", "width": "third" },
        { "key": "numbers", "within": "nowhere" },
        { "what": "section", "within": "tabs" },
    ] });
    let answer = act(&claude, &test, "arrange", wrong).await;
    assert_eq!(
        wrongs(&answer),
        [
            ("content[1].within".into(), "unknown_container".into()),
            ("content[2].within".into(), "unsuited_container".into()),
        ]
    );
    let wrong = json!({ "content": [
        { "key": "numbers", "path": "m_support:ticket/nowhere" },
        { "key": "open", "labels.fr": null },
    ] });
    let answer = act(&claude, &test, "arrange", wrong).await;
    let fields: Vec<_> = wrongs(&answer).into_iter().map(|one| one.0).collect();
    assert_eq!(fields, ["content[0].path", "content[1].labels.fr"]);
    let wrong = json!({ "content": [{ "key": "Not A Key", "what": "section" }] });
    let answer = act(&claude, &test, "arrange", wrong).await;
    assert_eq!(wrongs(&answer)[0].0, "content[0].key");
    assert_eq!(kept(&recette, SCREEN).await, now);

    // What is there is sent back, in another order.
    let form = asked(&claude, Some(&test), "arrange").await;
    let same = parameter(&form, "content")["value"].clone();
    let again = done(&claude, &test, "arrange", json!({ "content": same })).await;
    assert_eq!(
        again["parts"]["kept"].as_array().unwrap().len(),
        7,
        "{again}"
    );
    assert_eq!(kept(&recette, SCREEN).await, now);
    let order = json!({ "content": [{ "key": "tabs" }, { "key": "top" }] });
    let again = done(&claude, &test, "arrange", order).await;
    assert_eq!(again["parts"]["changed"], json!(["tabs", "top"]));
    assert_eq!(kept(&recette, SCREEN).await[0], now[1]);

    // Without its tabs: their names go away, and the person has to agree.
    let flat = json!({ "content": [{ "key": "tabs", "arrangement": "top" }] });
    let answer = act(&claude, &test, "arrange", flat.clone()).await;
    assert_eq!(wrongs(&answer), [("confirmed".into(), "required".into())]);
    let mut flat = flat;
    flat["confirmed"] = json!(true);
    let again = done(&claude, &test, "arrange", flat).await;
    assert_eq!(again["parts"]["removed"], json!(["open", "done"]));
    let now = kept(&recette, SCREEN).await;
    assert_eq!(now[0]["content"][0]["key"], "inside", "{now}");

    // Someone changed it since it was described.
    let before = asked(&claude, Some(&test), "arrange").await;
    done(&claude, &test, "add_section", json!({})).await;
    let late = json!({ "values": {}, "request": before["request"] });
    let answer = claude.send("POST", &at(Some(&test), "arrange"), late).await;
    assert_eq!(why(&answer), refusal(409, "-", "changed_since"));
}

#[sqlx::test(migrations = false)]
async fn what_is_left_out_of_a_page_stays(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let claude = program(&recette, &RIGHTS).await;
    let ticket = element(&claude, "Support", "page", "Fiche « Ticket »").await["key"].clone();
    let form = asked(&claude, Some(&ticket), "arrange").await;
    let lines = parameter(&form, "content")["value"].clone();
    let lines = lines.as_array().unwrap().iter();
    let history = |one: &&Value| one["what"].as_str().unwrap().contains("history");
    let history_key = lines.clone().find(history).expect("the history")["key"].clone();
    let others: Vec<_> = lines.filter(|one| !history(one)).cloned().collect();
    let sent = json!({ "content": others });
    let made = done(&claude, &ticket, "arrange", sent).await;
    let note = made["note"].as_str().unwrap();
    assert!(note.contains("gardés à leur place : Historique."), "{made}");
    let kept_ones = made["parts"]["kept"].as_array().unwrap();
    assert!(kept_ones.contains(&history_key), "{made}");

    // It only leaves when someone says so, and can be put back.
    let history = part(&claude, &ticket, history_key.as_str().unwrap()).await;
    done(&claude, &history, "remove", json!({})).await;
    let main = part(&claude, &ticket, "main").await;
    let form = asked(&claude, Some(&main), "add").await;
    let back = choice(&form, "what", "Historique");
    done(&claude, &main, "add", json!({ "what": back })).await;
    part(&claude, &ticket, history_key.as_str().unwrap()).await;
}
