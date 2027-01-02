//! Programs write a form with code: its places, its files, what it may do. A person still has
//! to accept its code.

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::batches::{CLOSE, open};
use crate::common::{Client, db};
use crate::forms::FUNNEL;
use crate::modules::{refusal, why};
use crate::modules_building::{asked, at, names, parameter};
use crate::modules_fields::given;
use crate::modules_lists::{act, wrongs};
use crate::modules_menus::menu;
use crate::modules_pages::{choice, confirmation};
use crate::modules_view::{column, found, opened, section};
use crate::updates::{ended, update_of};
use crate::views::program;
use crate::workflow_actions::{TICKET, ready};

const RIGHTS: [&str; 5] = [
    "schemas.write",
    "schemas.create_modules",
    "accounts.read",
    "accounts.write",
    "m_support:ticket.read",
];
const SCALE: &str = "export const tenth = (value: number) => value / 10;\n";

async fn done(client: &Client, on: &Value, action: &str, values: Value) -> Value {
    let (status, made) = act(client, on, action, values).await;
    assert_eq!(status, StatusCode::OK, "{action}: {made}");
    made
}

/// The places that the example draws, and its code.
fn funnel() -> Value {
    json!({
        "labels.fr": "Entonnoir", "labels.en": "Funnel",
        "places": [
            { "labels.fr": "Étiquette", "labels.en": "Label", "type": "text", "required": true },
            { "labels.fr": "Valeur", "labels.en": "Value", "type": "number", "required": false },
        ],
        "files": [{ "content": FUNNEL }, { "key": "scale.ts", "content": SCALE }],
        "rights.open": true,
    })
}

fn file(key: &str, content: &str) -> Value {
    json!({ "files": [{ "key": key, "content": content }] })
}

/// Names and contents of the files of a form, as it is when it is opened.
async fn files(claude: &Client, form: &Value) -> Vec<(String, String)> {
    let form = opened(claude, form).await;
    let lines = section(&form, "files")["lines"].as_array().unwrap().iter();
    let text = |line: &Value, key: &str| line["values"][key].as_str().unwrap().to_owned();
    lines
        .map(|line| (text(line, "key"), text(line, "content")))
        .collect()
}

#[sqlx::test(migrations = false)]
async fn a_program_writes_a_form(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let claude = program(&recette, &RIGHTS).await;
    let support = found(&claude, "", "Support").await["key"].clone();

    // What the code can use is told, with an example that works as it is.
    let form = asked(&claude, Some(&support), "add_form").await;
    let help = parameter(&form, "files")["help"].as_str().unwrap();
    for told in ["bar(row.label, row.value)", "Toujours interdit", "call("] {
        assert!(help.contains(told), "{told}: {help}");
    }
    assert_eq!(
        parameter(&form, "places")["value"][0]["labels.fr"],
        "Étiquette"
    );
    let named = json!({ "labels.fr": "Jauge", "labels.en": "Gauge" });
    let told = given(&claude, &support, "add_form", named.clone()).await;
    assert_eq!(parameter(&told, "key")["value"], "gauge");
    let gauge = done(&claude, &support, "add_form", named).await;
    assert_eq!(files(&claude, &gauge).await[0].0, "gauge.ts");

    let made = done(&claude, &support, "add_form", funnel()).await;
    let note = made["note"].as_str().unwrap();
    assert!(
        note.contains("La forme demande un droit de plus : "),
        "{note}"
    );
    assert!(note.contains("relu, pas exécuté"), "{note}");
    assert_eq!(
        made["parts"]["added"],
        json!(["label", "value", "funnel.ts", "scale.ts"])
    );

    // The same as one of a person: on the screen, and among the forms of a widget.
    let all = recette.ok("GET", "/widgets/forms", Value::Null).await;
    let all = all.as_array().unwrap();
    let kept = all.iter().find(|one| one["id"] == made["key"]).unwrap();
    assert_eq!(kept["key"], "funnel");
    assert_eq!(kept["rights"], json!(["open"]));
    assert_eq!(kept["places"][1]["type"], "number");
    let widget = json!({ "object": TICKET });
    let widget = given(&claude, &support, "add_widget", widget).await;
    choice(&widget, "component", "Entonnoir");

    // Opened, it gives all of it.
    let told = opened(&claude, &made).await;
    assert_eq!(
        menu(&told),
        ["update", "remove_place", "remove_file", "delete"]
    );
    assert_eq!(column(section(&told, "places"), "key"), "label value");
    let now = files(&claude, &made).await;
    let both = [
        ("funnel.ts".to_owned(), FUNNEL.to_owned()),
        ("scale.ts".to_owned(), SCALE.to_owned()),
    ];
    assert_eq!(now, both);

    // One file is sent: the others do not move, and nothing else does.
    let changed = SCALE.replace("10", "100");
    let after = done(&claude, &made["key"], "update", file("scale.ts", &changed)).await;
    assert_eq!(after["parts"]["changed"], json!(["scale.ts"]));
    assert_eq!(
        after["parts"]["kept"],
        json!(["label", "value", "funnel.ts"])
    );
    let now = files(&claude, &made).await;
    assert_eq!(now[0].1, FUNNEL);
    assert_eq!(now[1].1, changed);
    let more = json!({ "rights.create": true });
    let after = done(&claude, &made["key"], "update", more).await;
    let note = after["note"].as_str().unwrap();
    assert!(note.contains("un droit de plus : "), "{note}");
    assert!(note.contains("Un administrateur devra"), "{note}");
    // Nothing new is asked for with a name.
    let after = done(
        &claude,
        &made["key"],
        "update",
        json!({ "labels.fr": "Étapes" }),
    )
    .await;
    assert_eq!(after["note"], Value::Null);

    done(
        &claude,
        &made["key"],
        "remove_file",
        json!({ "file": "scale.ts" }),
    )
    .await;
    assert_eq!(files(&claude, &made).await.len(), 1);
    assert!(!menu(&opened(&claude, &made).await).contains(&"remove_file".to_owned()));
}

#[sqlx::test(migrations = false)]
async fn what_is_wrong_in_the_code_is_told(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let claude = program(&recette, &RIGHTS).await;
    let support = found(&claude, "", "Support").await["key"].clone();
    let with = |content: &str| {
        let mut all = funnel();
        all["files"][0]["content"] = json!(content);
        all
    };

    // The file, the line and the reason.
    let twelfth = format!("{FUNNEL}{}const = ;\n", "\n".repeat(4));
    let refused = act(&claude, &support, "add_form", with(&twelfth)).await;
    let wrong = [("files[0].content".into(), "code_syntax".into())];
    assert_eq!(wrongs(&refused), wrong);
    assert_eq!(refused.1["error"]["errors"][0]["line"], 12);
    let other = FUNNEL.replace("row.value", "row.amount");
    let refused = act(&claude, &support, "add_form", with(&other)).await;
    let wrong = [("files[0].content".into(), "code_unknown_place".into())];
    assert_eq!(wrongs(&refused), wrong);
    let error = &refused.1["error"]["errors"][0];
    assert_eq!(error["line"], 5);
    assert_eq!(error["places"], json!(["label", "value"]));
    let all = recette.ok("GET", "/widgets/forms", Value::Null).await;
    assert_eq!(all, json!([]));

    // Checked without saving: the data that it would receive.
    let account = json!({ "name": "Garage Dupont", "status": "prospect", "country": "FR" });
    let ended = json!({ "name": "Support" });
    recette.ok("POST", CLOSE, ended).await;
    recette.ok("POST", "/accounts", account).await;
    open(&recette).await;
    let mut trial = funnel();
    trial["try"] = json!(true);
    trial["try_object"] = json!("account");
    let tried = done(&claude, &support, "add_form", trial.clone()).await;
    assert_eq!(tried["tried"]["columns"][0]["name"], "label");
    assert_eq!(tried["tried"]["lines"][0]["key"], Value::Null);
    assert!(
        tried["tried"]["lines"][0].to_string().contains("Garage"),
        "{tried}"
    );
    let note = tried["note"].as_str().unwrap();
    assert!(note.contains("relu, pas exécuté"), "{note}");
    let all = recette.ok("GET", "/widgets/forms", Value::Null).await;
    assert_eq!(all, json!([]));
    trial["files"][0]["content"] = json!(twelfth);
    let refused = act(&claude, &support, "add_form", trial).await;
    assert_eq!(wrongs(&refused)[0].1, "code_syntax");

    // Its place goes, its code still reads it: no line was given, so the file is named.
    let made = done(&claude, &support, "add_form", funnel()).await;
    let gone = json!({ "place": "value" });
    let refused = act(&claude, &made["key"], "remove_place", gone).await;
    assert_eq!(
        wrongs(&refused),
        [(
            "files.funnel.ts.content".into(),
            "code_unknown_place".into()
        )]
    );

    // Someone changed it since it was read.
    let before = asked(&claude, Some(&made["key"]), "update").await;
    done(
        &claude,
        &made["key"],
        "update",
        json!({ "labels.fr": "Étapes" }),
    )
    .await;
    let late = json!({ "values": file("scale.ts", "1"), "request": before["request"] });
    let path = at(Some(&made["key"]), "update");
    let answer = claude.send("POST", &path, late).await;
    assert_eq!(why(&answer), refusal(409, "-", "changed_since"));
    assert!(answer.1.to_string().contains("Étapes"), "{}", answer.1);
}

#[sqlx::test(migrations = false)]
async fn what_widgets_use_is_not_lost_unseen(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let claude = program(&recette, &RIGHTS).await;
    let support = found(&claude, "", "Support").await["key"].clone();
    let code = FUNNEL.replace(", row.value as number", ", 1");
    let mut values = funnel();
    values["files"] = json!([{ "content": code }]);
    let made = done(&claude, &support, "add_form", values).await;
    for name in ["Un", "Deux"] {
        let widget = json!({
            "labels": { "fr": name }, "component": "m_support:funnel", "object": TICKET,
            "definition": { "places": {
                "label": [{ "type": "information", "key": "name" }],
                "value": [{ "type": "information", "key": "extended.gravity" }],
            } } });
        recette.ok("POST", "/widgets", widget).await;
    }
    let told = opened(&claude, &made).await;
    assert_eq!(
        section(&told, "widgets")["lines"].as_array().unwrap().len(),
        2
    );

    let gone = json!({ "place": "value" });
    let refused = act(&claude, &made["key"], "remove_place", gone.clone()).await;
    assert_eq!(wrongs(&refused), [("confirmed".into(), "required".into())]);
    let form = given(&claude, &made["key"], "remove_place", gone.clone()).await;
    let help = parameter(&form, "confirmed")["help"].as_str().unwrap();
    assert!(help.contains("Un") && help.contains("Deux"), "{help}");
    let told = opened(&claude, &made).await;
    assert_eq!(column(section(&told, "places"), "key"), "label value");
    let agreed = json!({ "place": "value", "confirmed": true });
    let after = done(&claude, &made["key"], "remove_place", agreed).await;
    assert_eq!(after["parts"]["removed"], json!(["value"]));
    // Only one is left: it cannot go.
    let told = opened(&claude, &made).await;
    assert!(!menu(&told).contains(&"remove_place".to_owned()));

    // Used, it stays, as on the screen.
    let path = format!("/widgets/forms/{}", made["key"].as_str().unwrap());
    let screen = recette.send("DELETE", &path, Value::Null).await;
    let refused = act(
        &claude,
        &made["key"],
        "delete",
        json!({ "confirmed": true }),
    )
    .await;
    assert_eq!(why(&refused).2, why(&screen).2);
    let all = recette.ok("GET", "/widgets", Value::Null).await;
    for one in all.as_array().unwrap() {
        let path = format!("/widgets/{}", one["id"].as_str().unwrap());
        recette.ok("DELETE", &path, Value::Null).await;
    }
    assert!(
        confirmation(&claude, &made["key"], "delete")
            .await
            .contains("supprimés")
    );
    done(
        &claude,
        &made["key"],
        "delete",
        json!({ "confirmed": true }),
    )
    .await;
    let all = recette.ok("GET", "/widgets/forms", Value::Null).await;
    assert_eq!(all, json!([]));
}

#[sqlx::test(migrations = false)]
async fn a_person_accepts_the_code_of_a_program(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, recette) = ready(&db).await;
    let claire = &norelia.client;
    let copies = claire.ok("GET", "/environments", Value::Null).await;
    let copies = copies["environments"].as_array().unwrap().iter();
    let copy = copies.clone().find(|one| one["name"] == "Recette").unwrap();
    let update = update_of(copy);
    let claude = program(&recette, &RIGHTS).await;
    let support = found(&claude, "", "Support").await["key"].clone();
    let made = done(&claude, &support, "add_form", funnel()).await;
    let id = made["key"].as_str().unwrap().to_owned();
    // No action of it accepts anything.
    let told = opened(&claude, &made).await;
    let keys = names(&told["actions"], "name").join(" ");
    assert!(!keys.contains("accept"), "{keys}");

    let close = async |name: &str| {
        let made = recette.ok("POST", CLOSE, json!({ "name": name })).await;
        made["number"].clone()
    };
    let number = close("Entonnoir").await;
    let shown = claire.ok("GET", &update, Value::Null).await;
    let code = &shown["code"][0];
    assert_eq!(code["files"]["funnel.ts"], FUNNEL);
    let asked = |version: &Value, accepted: Value| json!({ "version": version, "choices": {}, "accepted": accepted });
    let answer = claire
        .send("POST", &update, asked(&number, json!({})))
        .await;
    assert_eq!(why(&answer), refusal(409, "-", "code_not_accepted"));
    let print = code["fingerprint"].clone();
    claire
        .ok(
            "POST",
            &update,
            asked(&number, json!({ id.clone(): print })),
        )
        .await;
    assert_eq!(ended(claire).await["update"]["failure"], Value::Null);

    // Changed by the program, it has to be accepted again.
    open(&recette).await;
    let changed = SCALE.replace("10", "100");
    done(&claude, &made["key"], "update", file("scale.ts", &changed)).await;
    let number = close("Échelle").await;
    let shown = claire.ok("GET", &update, Value::Null).await;
    assert_eq!(shown["code"][0]["before"]["scale.ts"], SCALE);
    assert_eq!(shown["code"][0]["files"]["scale.ts"], changed);
    let answer = claire
        .send("POST", &update, asked(&number, json!({ id: print })))
        .await;
    assert_eq!(why(&answer).2, "code_not_accepted");
}
