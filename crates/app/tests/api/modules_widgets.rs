//! Programs make the widgets of a module, open them, set them and delete them, with the same
//! settings as on the screen.

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::api_keys::{key as api_key, profile};
use crate::common::{Client, db};
use crate::forms::FUNNEL;
use crate::guards::percent;
use crate::modules::{refusal, why};
use crate::modules_building::{asked, at, names, parameter};
use crate::modules_fields::given;
use crate::modules_lists::{act, wrongs};
use crate::modules_menus::{element, menu};
use crate::modules_pages::confirmation;
use crate::modules_view::{column, found, opened, section, value};
use crate::objects::{field, schema_of};
use crate::views::program;
use crate::widgets::{guard, save, section as placed_in};
use crate::workflow_actions::{DELIVERY, TICKET, labels, ready};

const RIGHTS: [&str; 5] = [
    "schemas.write",
    "schemas.create_modules",
    "accounts.read",
    "m_support:ticket.read",
    "m_support:delivery.read",
];
const WIDGETS: &str = "/widgets";
const COLUMNS: &str = "definition.places.columns";
const STEPS: &str = "definition.steps.steps";

/// What someone says in the settings of a place.
fn info(keys: &[&str]) -> Value {
    keys.iter()
        .map(|key| format!("information {key}"))
        .collect()
}

async fn kept(client: &Client, key: &Value) -> Value {
    let path = format!("{WIDGETS}/{}", key.as_str().unwrap());
    client.ok("GET", &path, Value::Null).await
}

async fn add(claude: &Client, values: Value) -> (StatusCode, Value) {
    let support = found(claude, "", "Support").await;
    act(claude, &support["key"], "add_widget", values).await
}

/// A table of the tickets, with these columns.
async fn table(claude: &Client, columns: &[&str]) -> Value {
    let values = json!({ "labels.fr": "Tickets", "labels.en": "Tickets", "component": "table",
                         "object": TICKET, COLUMNS: info(columns) });
    let (status, made) = add(claude, values).await;
    assert_eq!(status, 200, "{made}");
    made["key"].clone()
}

/// On the screen of an account, through the field of the tickets that leads there.
async fn on_account(client: &Client, widgets: &[&str]) {
    let placed = widgets.iter().map(|key| {
        json!({ "type": "widget", "key": key, "widget": key, "path": ["m_support:ticket.account"] })
    });
    save(
        client,
        "account",
        json!([placed_in("top", placed.collect())]),
    )
    .await;
}

fn reasons(answer: &(StatusCode, Value)) -> Vec<(String, String)> {
    wrongs(answer)
}

fn told(field: &str, reason: &str) -> (String, String) {
    (field.to_owned(), reason.to_owned())
}

#[sqlx::test(migrations = false)]
async fn a_program_makes_a_table_and_sets_its_columns(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let claude = program(&recette, &RIGHTS).await;
    let support = found(&claude, "", "Support").await["key"].clone();

    // The form, the object, then what it shows.
    let form = asked(&claude, Some(&support), "add_widget").await;
    assert_eq!(
        names(&form["parameters"], "name"),
        ["labels.fr", "labels.en", "key", "component", "object"]
    );
    let forms = names(&parameter(&form, "component")["values"], "key");
    assert_eq!(
        forms,
        [
            "number",
            "details",
            "list",
            "table",
            "bars",
            "timeline",
            "rail",
            "step_times",
            "button"
        ]
    );
    let objects = names(&parameter(&form, "object")["values"], "key");
    assert_eq!(objects, [DELIVERY, TICKET]);
    let chosen = json!({ "component": "table", "object": TICKET });
    let form = given(&claude, &support, "add_widget", chosen).await;
    assert_eq!(parameter(&form, "labels.fr")["value"], "Tickets");
    assert_eq!(parameter(&form, "definition.opens")["value"], "opens");
    assert_eq!(parameter(&form, "definition.adds")["value"], false);
    let columns = parameter(&form, COLUMNS);
    assert_eq!(
        (&columns["type"], &columns["multiple"], &columns["required"]),
        (&json!("choice"), &json!(true), &json!(true))
    );
    assert!(columns["help"].as_str().unwrap().contains("8 au plus"));

    let key = table(&claude, &["name", "assigned_user_id"]).await;
    let widget = kept(&recette, &key).await;
    assert_eq!(widget["key"], "tickets");
    let plugs = widget["definition"]["places"]["columns"].clone();
    assert_eq!(column_keys(&plugs), ["name", "assigned_user_id"]);
    let here = element(&claude, "Support", "widget", "Tickets").await;
    assert_eq!(here["key"], key);
    assert_eq!(menu(&here), ["update", "delete"]);
    assert_eq!(here["actions"][1]["label"], "Supprimer le widget");

    // Given whole, in order: what is not there is removed, and told.
    let set = json!({ COLUMNS: info(&["name", "extended.folder", "record.created_at"]) });
    let done = act(&claude, &key, "update", set).await.1;
    assert_eq!(
        done["parts"]["added"],
        info(&["extended.folder", "record.created_at"]),
        "{done}"
    );
    assert_eq!(done["parts"]["removed"], info(&["assigned_user_id"]));
    assert_eq!(done["parts"]["kept"], info(&["name"]));
    on_account(&recette, &["tickets"]).await;
    let here = element(&claude, "Support", "widget", "Tickets").await;
    let content = section(&here, "content");
    assert_eq!(
        column(content, "key").replace("information ", ""),
        "name extended.folder record.created_at"
    );
    assert_eq!(content["lines"][1]["values"]["name"], "Dossier");
    assert_eq!(section(&here, "placed")["total"], 1);
    assert_eq!(value(&here, "component")["text"], "Tableau");

    // Only the order of the records: the columns do not move.
    let set = json!({ "definition.sort": "extended.due", "definition.sort.descending": "descending",
                      "definition.limit": 20 });
    let done = act(&claude, &key, "update", set).await;
    assert_eq!(done.0, 200, "{done:?}");
    let widget = kept(&recette, &key).await;
    let plugs = &widget["definition"]["places"]["columns"];
    assert_eq!(
        column_keys(plugs),
        ["name", "extended.folder", "record.created_at"]
    );
    assert_eq!(
        widget["definition"]["sort"],
        json!({ "information": "extended.due", "descending": true })
    );
    assert_eq!(widget["definition"]["limit"], 20);

    // None, and more than there is room for.
    let fields = schema_of(&recette, "m_support.ticket").await;
    for n in 1..=3 {
        let input = field(&format!("note_{n}"), &format!("Note {n}"), "text");
        recette.ok("POST", &fields, input).await;
    }
    let answer = act(&claude, &key, "update", json!({ COLUMNS: [] })).await;
    assert_eq!(reasons(&answer), [told(COLUMNS, "required")]);
    let form = asked(&claude, Some(&key), "update").await;
    let all = names(&parameter(&form, COLUMNS)["values"], "key");
    let nine = json!({ COLUMNS: all[..9] });
    let answer = act(&claude, &key, "update", nine).await;
    assert_eq!(reasons(&answer), [told(COLUMNS, "too_many_in_place")]);
    assert_eq!(answer.1["error"]["errors"][0]["max"], 8, "{answer:?}");

    // Someone changed it since.
    let seen = asked(&claude, Some(&key), "update").await["request"].clone();
    let set = json!({ "labels.fr": "Demandes" });
    assert_eq!(act(&claude, &key, "update", set).await.0, 200);
    let body = json!({ "values": { "labels.fr": "Dossiers" }, "request": seen });
    let answer = claude.send("POST", &at(Some(&key), "update"), body).await;
    assert_eq!(why(&answer).2, "changed_since", "{answer:?}");
    assert!(answer.1.to_string().contains("Demandes"));
}

fn column_keys(plugs: &Value) -> Vec<String> {
    names(plugs, "key")
}

/// An event of the module, whose title is required.
async fn event(client: &Client) -> String {
    let event = json!({ "module": "support", "key": "visit_requested",
                        "labels": labels("Visite demandée") });
    let event = client.ok("POST", "/schemas/events", event).await;
    let fields = format!("/schemas/{}/fields", event["schema_id"].as_str().unwrap());
    let mut title = field("title", "Titre", "text");
    title["required"] = json!(true);
    for input in [
        title,
        field("origin", "Origine", "text"),
        field("level", "Niveau", "number"),
    ] {
        client.ok("POST", &fields, input).await;
    }
    "m_support.event:support.visit_requested".to_owned()
}

/// Makes one of each form, opens it, changes it, and deletes it.
#[sqlx::test(migrations = false)]
async fn each_form_is_made_opened_set_and_deleted(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let claude = program(&recette, &RIGHTS).await;
    let event = event(&recette).await;
    let guards = [("Ouvert", "is_empty"), ("Daté", "is_filled")];
    for (name, is) in guards {
        let is = is.trim_start_matches("is_");
        guard(&recette, name, TICKET, "extended.due", is).await;
    }
    let all = recette.ok("GET", "/guards", Value::Null).await;
    let keys: Vec<Value> = ["Ouvert", "Daté"]
        .map(|name| {
            let mut all = all.as_array().unwrap().iter();
            all.find(|one| one["labels"]["fr"] == name).unwrap()["key"].clone()
        })
        .into();
    let place = |name: &str| format!("definition.places.{name}");
    let name = json!("information name");
    let forms = [
        (
            "number",
            json!({ place("value"): "average extended.gravity" }),
            (place("detail"), json!("text")),
        ),
        (
            "details",
            json!({ place("information"): info(&["name", "extended.due"]) }),
            ("definition.guard".to_owned(), keys[0].clone()),
        ),
        (
            "list",
            json!({ place("title"): name }),
            (place("right"), json!("information extended.due")),
        ),
        (
            "table",
            json!({ place("columns"): info(&["name"]) }),
            ("definition.opens".to_owned(), json!("nothing")),
        ),
        (
            "bars",
            json!({ place("group"): "information extended.folder", place("value"): "count" }),
            (place("value"), json!("sum extended.gravity")),
        ),
        (
            "timeline",
            json!({ place("date"): "information extended.due", place("title"): name }),
            ("definition.limit".to_owned(), json!(5)),
        ),
        (
            "rail",
            json!({ STEPS: [
                { "labels.fr": "Reçu", "guard": keys[0] },
                { "labels.fr": "Daté", "guard": keys[1] },
            ]}),
            ("definition.steps.in_order".to_owned(), json!(false)),
        ),
        (
            "button",
            json!({ "definition.button.event": event }),
            ("definition.button.confirm".to_owned(), json!(true)),
        ),
    ];
    for (component, more, (setting, to)) in forms {
        let mut values = json!({ "labels.fr": "Essai", "labels.en": "Test",
                                 "component": component, "object": TICKET });
        let more = more.as_object().unwrap().clone();
        values.as_object_mut().unwrap().extend(more);
        let (status, made) = add(&claude, values).await;
        assert_eq!(status, 200, "{component}: {made}");
        let key = made["key"].clone();
        assert_eq!(made["note"], "Il n'est sur aucune fiche.");

        let record = opened(&claude, &made).await;
        assert_eq!(record["name"], "Essai", "{component}");
        assert_eq!(value(&record, "component")["key"], component);

        let mut set = json!({ &setting: to });
        if component == "number" {
            set["definition.places.detail.labels.fr"] = json!("en moyenne");
        }
        let done = act(&claude, &key, "update", set).await;
        assert_eq!(done.0, 200, "{component}: {done:?}");
        let form = asked(&claude, Some(&key), "update").await;
        assert_eq!(parameter(&form, &setting)["value"], to, "{component}");

        // The screen asks for the same.
        let widget = kept(&recette, &key).await;
        let mut draft = json!({ "labels": {} });
        for key in ["component", "object", "definition"] {
            draft[key] = widget[key].clone();
        }
        let (id, draft) = (widget["id"].as_str().unwrap(), percent(&draft.to_string()));
        let path = format!("{WIDGETS}/form?id={id}&draft={draft}");
        let grid = recette.ok("GET", &path, Value::Null).await;
        let mut asks = names(&form["parameters"], "name");
        asks.retain(|name| name != STEPS);
        assert_eq!(names(&grid["parameters"], "key"), asks, "{component}");

        // The same as on the screen is told before.
        let gone = "On ne pourra pas revenir en arrière. Il n'est sur aucune fiche.";
        assert_eq!(confirmation(&claude, &key, "delete").await, gone);
        let answer = act(&claude, &key, "delete", json!({})).await;
        assert_eq!(reasons(&answer), [told("confirmed", "required")]);
        let action = &answer.1["error"]["action"];
        assert_eq!(parameter(action, "confirmed")["help"], gone, "{answer:?}");
        let answer = act(&claude, &key, "delete", json!({ "confirmed": false })).await;
        assert_eq!(reasons(&answer), [told("confirmed", "confirmation_needed")]);
        kept(&recette, &key).await;
        let done = act(&claude, &key, "delete", json!({ "confirmed": true })).await;
        assert_eq!(done.0, 200, "{component}: {done:?}");
    }
    let left = recette.ok("GET", WIDGETS, Value::Null).await;
    assert_eq!(left, json!([]));

    // What a form does not have is refused, and named.
    let values = json!({ "labels.fr": "Barres", "labels.en": "Bars", "component": "bars",
        "object": TICKET, place("group"): "information extended.folder", place("value"): "count",
        "definition.sort": "name" });
    let answer = add(&claude, values).await;
    assert_eq!(
        reasons(&answer),
        [told("definition.sort", "unknown_parameter")]
    );

    // A button without an event: those that it can send are told.
    let values = json!({ "labels.fr": "Visite", "labels.en": "Visit", "component": "button",
                         "object": TICKET });
    let answer = add(&claude, values).await;
    let asks = "definition.button.event";
    assert_eq!(reasons(&answer), [told(asks, "required")]);
    let action = &answer.1["error"]["action"];
    assert_eq!(names(&parameter(action, asks)["values"], "key"), [event]);
}

#[sqlx::test(migrations = false)]
async fn a_program_fills_what_a_button_sends(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let claude = program(&recette, &RIGHTS).await;
    let event = event(&recette).await;
    let sent = |name: &str| format!("definition.button.values.{name}");
    let values = json!({ "labels.fr": "Visite", "labels.en": "Visit", "component": "button",
        "object": TICKET, "definition.button.event": event,
        sent("title"): "text", sent("title.text"): "Visite de {record.fields.name}",
        sent("origin"): "copy", sent("origin.source"): "record.extended.folder",
        sent("level"): "constant", sent("level.value"): 3 });
    let (status, made) = add(&claude, values).await;
    assert_eq!(status, 200, "{made}");
    let widget = kept(&recette, &made["key"]).await;
    let hole = json!({ "hole": { "source": "record.fields.name", "look": "as_is",
                                 "otherwise": null } });
    assert_eq!(
        widget["definition"]["button"]["values"],
        json!({
            "title": { "mode": "text", "text": [{ "text": "Visite de " }, hole] },
            "origin": { "mode": "copy", "source": "record.extended.folder" },
            "level": { "mode": "constant", "value": 3 },
        })
    );

    // It is given back as it was written, and the rest stays.
    let form = asked(&claude, Some(&made["key"]), "update").await;
    let text = parameter(&form, &sent("title.text"));
    assert_eq!(text["value"], "Visite de {record.fields.name}");
    assert!(text["help"].as_str().unwrap().contains("{record."));
    let set = json!({ sent("title"): "ask" });
    let done = act(&claude, &made["key"], "update", set).await;
    assert_eq!(done.0, 200, "{done:?}");
    let widget = kept(&recette, &made["key"]).await;
    let values = &widget["definition"]["button"]["values"];
    assert_eq!(values["title"], json!({ "mode": "ask" }));
    assert_eq!(values["level"]["value"], 3);

    // A hole that reads nothing is refused where it was written.
    let set = json!({ sent("title"): "text", sent("title.text"): "De {record.fields.nothing}" });
    let answer = act(&claude, &made["key"], "update", set).await;
    assert_eq!(
        reasons(&answer),
        [told(&sent("title.text"), "unknown_source")]
    );
}

#[sqlx::test(migrations = false)]
async fn a_step_that_is_left_out_stays(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let claude = program(&recette, &RIGHTS).await;
    guard(&recette, "Daté", TICKET, "extended.due", "filled").await;
    let form = json!({ "component": "rail", "object": TICKET });
    let support = found(&claude, "", "Support").await["key"].clone();
    let form = given(&claude, &support, "add_widget", form).await;
    let columns = &parameter(&form, STEPS)["fields"].as_array().unwrap()[..];
    let guard = columns.iter().find(|one| one["name"] == "guard").unwrap();
    let guard = guard["values"][0]["key"].clone();
    let step = |name: &str| json!({ "labels.fr": name, "guard": guard });
    let values = json!({ "labels.fr": "Suivi", "labels.en": "Follow-up", "component": "rail",
        "object": TICKET, STEPS: [step("Reçu"), step("Traité"), step("Fermé")] });
    let (_, made) = add(&claude, values).await;
    assert_eq!(
        made["parts"]["added"],
        json!(["step_1", "step_2", "step_3"]),
        "{made}"
    );
    let key = made["key"].clone();

    let set = json!({ STEPS: [{ "key": "step_3", "labels.fr": "Clos" }, { "key": "step_1" }] });
    let done = act(&claude, &key, "update", set).await.1;
    assert_eq!(done["parts"]["changed"], json!(["step_3"]), "{done}");
    assert!(
        done["parts"]["kept"]
            .as_array()
            .unwrap()
            .contains(&json!("step_2"))
    );
    let widget = kept(&recette, &key).await;
    assert_eq!(
        column_keys(&widget["definition"]["steps"]["steps"]),
        ["step_3", "step_1", "step_2"]
    );
    let answer = act(
        &claude,
        &key,
        "update",
        json!({ STEPS: [{ "key": "step_9" }, { "labels.fr": "Seule" }] }),
    )
    .await;
    assert_eq!(
        reasons(&answer),
        [told(&format!("{STEPS}[0].key"), "unknown_step")]
    );

    // Taking one away is said out loud. Two at least have to stay.
    let here = element(&claude, "Support", "widget", "Suivi").await;
    assert_eq!(menu(&here), ["update", "remove_step", "delete"]);
    let done = act(&claude, &key, "remove_step", json!({ "step": "step_2" })).await;
    assert_eq!(done.0, 200, "{done:?}");
    let answer = act(&claude, &key, "remove_step", json!({ "step": "step_1" })).await;
    assert_eq!(reasons(&answer), [told("step", "step_count")]);
}

#[sqlx::test(migrations = false)]
async fn what_a_change_does_besides_is_agreed_with_first(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let claude = program(&recette, &RIGHTS).await;
    let key = table(&claude, &["name", "extended.folder"]).await;

    // Another form: what it does not have is told.
    let list = json!({ "component": "list", "definition.places.title": "information name" });
    let answer = act(&claude, &key, "update", list.clone()).await;
    assert_eq!(reasons(&answer), [told("confirmed", "required")]);
    let action = &answer.1["error"]["action"];
    let help = parameter(action, "confirmed")["help"].as_str().unwrap();
    assert!(
        help.contains("Sera perdu") && help.contains("Dossier"),
        "{help}"
    );
    assert_eq!(kept(&recette, &key).await["component"], "table");
    let mut agreed = list;
    agreed["confirmed"] = json!(true);
    let done = act(&claude, &key, "update", agreed).await;
    assert_eq!(done.0, 200, "{done:?}");
    assert_eq!(kept(&recette, &key).await["component"], "list");

    // On a page: it keeps its object, it stays, and a form that means nothing there is refused.
    on_account(&recette, &["tickets"]).await;
    let form = asked(&claude, Some(&key), "update").await;
    let reason = &parameter(&form, "object")["unavailable"];
    assert_eq!(reason["reason"], "object_kept");
    assert_eq!(
        reason["text"],
        "Il est placé sur une fiche : il garde son objet."
    );
    let answer = act(&claude, &key, "update", json!({ "object": DELIVERY })).await;
    assert_eq!(reasons(&answer), [told("object", "object_kept")]);
    let here = element(&claude, "Support", "widget", "Tickets").await;
    let gone = &here["actions"][1];
    assert_eq!(gone["unavailable"]["reason"], "widget_placed", "{gone}");
    let answer = act(&claude, &key, "delete", json!({ "confirmed": true })).await;
    assert_eq!(why(&answer), refusal(409, "-", "widget_placed"));
    guard(&recette, "Daté", TICKET, "extended.due", "filled").await;
    let form = given(&claude, &key, "update", json!({ "component": "rail" })).await;
    let columns = parameter(&form, STEPS)["fields"].as_array().unwrap();
    let guard = columns.iter().find(|one| one["name"] == "guard").unwrap();
    let guard = guard["values"][0]["key"].clone();
    let step = |name: &str| json!({ "labels.fr": name, "guard": guard });
    let steps = json!({ "component": "rail", "confirmed": true,
                        STEPS: [step("Reçu"), step("Traité")] });
    let answer = act(&claude, &key, "update", steps).await;
    assert_eq!(
        reasons(&answer),
        [told("component", "single_record_needed")]
    );
}

#[sqlx::test(migrations = false)]
async fn a_widget_on_several_pages_is_agreed_with_first(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let claude = program(&recette, &RIGHTS).await;
    let key = table(&claude, &["name"]).await;
    on_account(&recette, &["tickets"]).await;
    // Only the administrator sees this page.
    let made = json!({ "key": "follow_up", "labels": labels("Suivi") });
    let page = recette.ok("POST", "/widgets/pages/support", made).await;
    let screen = page["screen"].as_str().unwrap();
    let layout = format!("/widgets/screens/{screen}/layout");
    let now = recette.ok("GET", &layout, Value::Null).await;
    let content = json!([{ "type": "widget", "key": "tickets", "widget": "tickets",
                           "path": [], "from": TICKET }]);
    let update = json!({ "labels": page["labels"], "in_menu": false, "roles": [],
        "version": page["version"],
        "layout": { "version": now["version"], "sections": [placed_in("top", content)] } });
    let path = "/widgets/pages/support/follow_up";
    recette.ok("PUT", path, update).await;
    let claude_agrees = async |values: Value| act(&claude, &key, "update", values).await;

    // The page that its owner does not see is counted, not named.
    let all = "Il est sur 2 fiches. Toutes changeront : ";
    let asks = confirmation(&claude, &key, "update").await;
    assert!(asks.starts_with(all), "{asks}");
    assert!(
        asks.contains("1 page que vous ne pouvez pas voir"),
        "{asks}"
    );
    assert!(!asks.contains("Suivi"), "{asks}");
    let here = element(&claude, "Support", "widget", "Tickets").await;
    let placed = section(&here, "placed");
    assert_eq!(placed["total"], 2);
    assert!(!column(placed, "name").contains("Suivi"), "{placed}");

    let named = json!({ "labels.fr": "Demandes" });
    let answer = claude_agrees(named.clone()).await;
    assert_eq!(reasons(&answer), [told("confirmed", "required")]);
    let help = &parameter(&answer.1["error"]["action"], "confirmed")["help"];
    assert!(help.as_str().unwrap().starts_with(all), "{help}");
    assert_eq!(kept(&recette, &key).await["labels"]["fr"], "Tickets");

    // For one that sees them, both are named.
    let sees = [&RIGHTS[..], &["m_support:page:follow_up.read"]].concat();
    let sees = profile(&recette, "Everything", &sees).await;
    let other = api_key(&recette, "Atelier", &sees).await.0;
    let asks = confirmation(&other, &key, "update").await;
    assert!(asks.contains("Suivi") && !asks.contains("1 page"), "{asks}");

    let mut agreed = named;
    agreed["confirmed"] = json!(true);
    let done = claude_agrees(agreed).await;
    assert_eq!(done.0, 200, "{done:?}");
    assert_eq!(kept(&recette, &key).await["labels"]["fr"], "Demandes");
}

/// Nothing in the API knows the forms: this one comes with its module.
#[sqlx::test(migrations = false)]
async fn a_new_form_is_asked_for_with_its_settings(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let claude = program(&recette, &RIGHTS).await;
    let code = FUNNEL;
    let form = json!({
        "module": "support", "key": "funnel", "labels": labels("Entonnoir"),
        "places": [
            { "key": "label", "labels": labels("Étiquette"), "type": "text", "required": true },
            { "key": "value", "labels": labels("Valeur"), "type": "number", "required": false },
        ],
        "rights": ["open"], "files": { "funnel.ts": code },
    });
    recette.ok("POST", "/widgets/forms", form).await;
    let support = found(&claude, "", "Support").await["key"].clone();
    let chosen = json!({ "component": "m_support:funnel", "object": TICKET });
    let form = given(&claude, &support, "add_widget", chosen).await;
    let forms = parameter(&form, "component")["values"].as_array().unwrap();
    assert_eq!(forms.last().unwrap()["text"], "Entonnoir");
    let (label, value) = ("definition.places.label", "definition.places.value");
    assert_eq!(parameter(&form, label)["label"], "Étiquette");
    assert_eq!(parameter(&form, label)["required"], true);
    assert_eq!(parameter(&form, value)["required"], false);
    let values = json!({ "labels.fr": "Entonnoir", "labels.en": "Funnel", "object": TICKET,
        "component": "m_support:funnel", label: "information name",
        value: "information extended.gravity" });
    let (status, made) = add(&claude, values).await;
    assert_eq!(status, 200, "{made}");

    // The grid of the screen has the same ones.
    let widget = kept(&recette, &made["key"]).await;
    let draft = json!({ "labels": widget["labels"], "component": widget["component"],
                        "object": widget["object"], "definition": widget["definition"] });
    let draft = percent(&draft.to_string());
    let id = widget["id"].as_str().unwrap();
    let path = format!("{WIDGETS}/form?id={id}&draft={draft}");
    let grid = recette.ok("GET", &path, Value::Null).await;
    let asks = asked(&claude, Some(&made["key"]), "update").await;
    assert_eq!(
        names(&grid["parameters"], "key"),
        names(&asks["parameters"], "name")
    );
    assert_eq!(grid["action"], widget["actions"][0]);

    // Only what shows several records of the modules of the company has a button to add one.
    for (component, object, has) in [
        ("list", TICKET, true),
        ("list", "contact", false),
        ("number", TICKET, false),
    ] {
        let draft = json!({ "labels": {}, "component": component, "object": object,
                            "definition": {} });
        let path = format!("{WIDGETS}/form?draft={}", percent(&draft.to_string()));
        let grid = recette.ok("GET", &path, Value::Null).await;
        let asked = names(&grid["parameters"], "key");
        let found = asked.contains(&"definition.adds".to_owned());
        assert_eq!(found, has, "{component} {object}");
    }
}
