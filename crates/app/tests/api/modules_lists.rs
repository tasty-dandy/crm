//! Programs make lists of values with their values at once, and change them by giving back
//! what is different.

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::common::{Client, db, inside};
use crate::copies::count;
use crate::modules::{refusal, why};
use crate::modules_building::{asked, at, names, parameter, start};
use crate::modules_menus::{element, menu};
use crate::modules_view::{found, line, opened, section};
use crate::objects::{DEALS, close, field, ready, schema_of};
use crate::views::program;

const RIGHTS: [&str; 2] = ["schemas.write", "schemas.create_modules"];

/// Does an action as it is described now.
pub async fn act(client: &Client, on: &Value, action: &str, values: Value) -> (StatusCode, Value) {
    let described = asked(client, Some(on), action).await;
    let body = json!({ "values": values, "request": described["request"] });
    client.send("POST", &at(Some(on), action), body).await
}

/// Each of the refusals, with its field.
pub fn wrongs(answer: &(StatusCode, Value)) -> Vec<(String, String)> {
    assert_eq!(why(answer).2, "wrong_values", "{answer:?}");
    let errors = answer.1["error"]["errors"].as_array().unwrap().iter();
    let text = |one: &Value| one.as_str().unwrap().to_owned();
    errors
        .map(|one| (text(&one["field"]), text(&one["reason"])))
        .collect()
}

/// The keys of the values that a list offers, in order.
async fn offered(client: &Client, list: &Value) -> Vec<String> {
    let list = opened(client, list).await;
    let lines = section(&list, "values")["lines"].as_array().unwrap().iter();
    lines
        .map(|one| one["values"]["key"].as_str().unwrap().to_owned())
        .collect()
}

#[sqlx::test(migrations = false)]
async fn a_list_is_made_with_its_values(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let claude = program(&recette, &RIGHTS).await;
    let sales = found(&claude, "", "Ventes").await;
    let form = asked(&claude, Some(&sales["key"]), "add_list").await;
    let all = names(&form["parameters"], "name");
    assert_eq!(all, ["labels.fr", "labels.en", "key", "tree", "values"]);
    let values = parameter(&form, "values");
    assert_eq!(
        (&values["type"], &values["multiple"]),
        (&json!("group"), &json!(true))
    );
    assert_eq!(
        names(&values["fields"], "name"),
        ["key", "labels.fr", "labels.en", "parent"]
    );

    // All that is wrong is told at once, and nothing is made.
    let path = at(Some(&sales["key"]), "add_list");
    let given = json!({ "values": {
        "labels.fr": "Priorités", "labels.en": "Priorities",
        "values": [
            { "labels.fr": "Haute", "labels.en": "High" },
            { "labels.fr": "Haute", "labels.en": "Top" },
            { "labels.fr": "Basse" },
            { "labels.en": "Normal" },
        ],
    }});
    let answer = claude.send("POST", &path, given).await;
    let expected = [
        ("values[1].labels.fr", "value_exists"),
        ("values[2].labels.en", "required"),
        ("values[3].labels.fr", "required"),
    ];
    assert_eq!(
        wrongs(&answer),
        expected.map(|(a, b)| (a.to_owned(), b.to_owned()))
    );
    let given = json!({ "values": {
        "labels.fr": "Priorités", "labels.en": "Priorities",
        "values": [{ "labels.fr": "Haute", "size": 3 }, { "labels.fr": 4 }],
    }});
    let answer = claude.send("POST", &path, given).await;
    let told: Vec<_> = wrongs(&answer)
        .into_iter()
        .map(|(field, _)| field)
        .collect();
    assert_eq!(told, ["values[0].size", "values[1].labels.fr"]);

    let given = json!({ "values": {
        "labels.fr": "Priorités", "labels.en": "Priorities",
        "values": [
            { "labels.fr": "Haute", "labels.en": "High" },
            { "labels.fr": "Normale", "labels.en": "Normal" },
            { "labels.fr": "Basse", "labels.en": "Low" },
        ],
    }});
    let made = claude.ok("POST", &path, given).await;
    assert_eq!(made["name"], "priorities");
    assert_eq!(made["parts"]["added"], json!(["high", "normal", "low"]));
    let key = made["key"].clone();
    assert_eq!(offered(&claude, &made).await, ["high", "normal", "low"]);
    let list = element(&claude, "Ventes", "list", "Priorités").await;
    assert_eq!(
        (&list["key"], menu(&list)),
        (
            &key,
            vec!["update".into(), "add_values".into(), "delete".into()]
        )
    );

    // Given back as it is: nothing is written.
    let form = asked(&claude, Some(&key), "update").await;
    assert_eq!(
        names(&parameter(&form, "values")["fields"], "name"),
        ["key", "labels.fr", "labels.en"]
    );
    let mut lines = parameter(&form, "values")["value"].clone();
    let copy = inside(&pool, "Recette").await;
    let before = count(&copy, "kernel.tracking").await;
    let done = act(
        &claude,
        &key,
        "update",
        json!({ "labels.fr": "Priorités", "values": lines }),
    )
    .await
    .1;
    assert_eq!(
        done["parts"]["kept"],
        json!(["high", "normal", "low"]),
        "{done}"
    );
    assert_eq!(done["parts"]["changed"], json!([]));
    assert_eq!(count(&copy, "kernel.tracking").await, before);

    // One more, first. One with another name. One that is left out.
    let all = lines.as_array_mut().unwrap();
    all.remove(2);
    all[1]["labels.fr"] = json!("Courante");
    all.insert(0, json!({ "labels.fr": "Urgente", "labels.en": "Urgent" }));
    let done = act(
        &claude,
        &key,
        "update",
        json!({ "labels.fr": "Urgences", "values": lines }),
    )
    .await
    .1;
    assert_eq!(
        done["parts"],
        json!({
            "added": ["urgent"], "changed": ["normal"], "kept": ["high", "low"],
        })
    );
    assert_eq!(
        offered(&claude, &key_of(&key)).await,
        ["urgent", "high", "normal", "low"]
    );
    let list = element(&claude, "Ventes", "list", "Urgences").await;
    let normal = line(section(&list, "values"), "Courante");
    assert_eq!(normal["values"]["key"], "normal");

    // Someone else changed a value meanwhile.
    let form = asked(&claude, Some(&key), "update").await;
    let other = opened(&claude, normal).await;
    let done = act(
        &claude,
        &other["key"],
        "update",
        json!({ "before": "urgent" }),
    )
    .await;
    assert_eq!(done.0, 200, "{done:?}");
    assert_eq!(
        offered(&claude, &key_of(&key)).await,
        ["normal", "urgent", "high", "low"]
    );
    let body = json!({ "values": { "labels.fr": "Mes priorités" }, "request": form["request"] });
    let answer = claude.send("POST", &at(Some(&key), "update"), body).await;
    assert_eq!(why(&answer), refusal(409, "-", "changed_since"));
}

/// What [`opened`] takes.
fn key_of(key: &Value) -> Value {
    json!({ "key": key })
}

#[sqlx::test(migrations = false)]
async fn a_value_that_is_withdrawn_stays_on_the_records(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let claude = program(&recette, &RIGHTS).await;
    let fields = schema_of(&recette, "m_sales.deal").await;
    let mut stage = field("stage", "Étape", "list");
    stage["new_list"] = json!({ "labels": { "fr": "Étapes" }, "tree": false });
    recette.ok("POST", &fields, stage).await;
    let list = element(&claude, "Ventes", "list", "Étapes").await;
    let given = json!({ "values": { "values": [
        { "labels.fr": "Gagnée", "labels.en": "Won" },
        { "labels.fr": "Perdue", "labels.en": "Lost" },
        { "labels.fr": "Ouverte", "labels.en": "Open", "before": "won" },
    ]}});
    let path = at(Some(&list["key"]), "add_values");
    let done = claude.ok("POST", &path, given).await;
    assert_eq!(done["parts"]["added"], json!(["open", "won", "lost"]));
    close(&recette).await;
    let record = json!({ "name": "Toiture", "extended": { "stage": "lost" } });
    let record = recette.ok("POST", DEALS, record).await;
    start(&claude).await;

    let list = opened(&claude, &list).await;
    let lost = opened(&claude, line(section(&list, "values"), "Perdue")).await;
    assert_eq!(menu(&lost), ["update", "withdraw"]);
    let action = asked(&claude, Some(&lost["key"]), "withdraw").await;
    let text = action["confirmation"].as_str().unwrap();
    assert!(text.ends_with("gardent : 1."), "{text}");
    assert_eq!(
        act(&claude, &lost["key"], "withdraw", json!({})).await.0,
        200
    );
    assert_eq!(offered(&claude, &list).await, ["open", "won"]);
    let id = record["id"].as_str().unwrap();
    let record = recette
        .ok("GET", &format!("{DEALS}/{id}"), Value::Null)
        .await;
    assert_eq!(record["extended"]["stage"], "lost");

    // The same name again: the one that was withdrawn is to put back.
    let again = json!({ "values": { "values": [{ "labels.fr": "Perdue", "labels.en": "Gone" }] } });
    let answer = claude.send("POST", &path, again).await;
    let refused = ("values[0].labels.fr".to_owned(), "value_exists".to_owned());
    assert_eq!(wrongs(&answer), [refused]);
    assert_eq!(answer.1["error"]["errors"][0]["withdrawn"], lost["key"]);
    let lost = opened(&claude, &lost).await;
    assert_eq!(menu(&lost), ["put_back"]);
    assert_eq!(
        act(&claude, &lost["key"], "put_back", json!({})).await.0,
        200
    );
    assert_eq!(offered(&claude, &list).await, ["open", "won", "lost"]);

    // Those of the program are only seen: no program is an administrator.
    let sectors = element(&claude, "Module de base", "list", "Secteurs d'activité").await;
    assert_eq!(menu(&sectors), ["delete: supplied_by_crm"]);
    let value = opened(&claude, line(section(&sectors, "values"), "Bâtiment")).await;
    assert_eq!(menu(&value), Vec::<String>::new());
}

#[sqlx::test(migrations = false)]
async fn a_tree_keeps_its_levels(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let claude = program(&recette, &RIGHTS).await;
    let sales = found(&claude, "", "Ventes").await;
    // What contains another can come after it.
    let given = json!({ "values": {
        "labels.fr": "Zones", "labels.en": "Areas", "tree": true,
        "values": [
            { "key": "paris", "labels.fr": "Paris", "parent": "france" },
            { "key": "france", "labels.fr": "France" },
            { "key": "lyon", "labels.fr": "Lyon", "parent": "france" },
            { "key": "italy", "labels.fr": "Italie" },
        ],
    }});
    let path = at(Some(&sales["key"]), "add_list");
    let made = claude.ok("POST", &path, given).await;
    let list = opened(&claude, &made).await;
    let values = section(&list, "values");
    assert_eq!(line(values, "Lyon")["values"]["parent"], "france");

    let form = asked(&claude, Some(&made["key"]), "update").await;
    let lines = parameter(&form, "values")["value"].clone();
    let keys = names(&lines, "key");
    assert_eq!(keys, ["france", "paris", "lyon", "italy"]);
    // Moved with what it has, and one that would contain itself is refused.
    let given = json!({ "values": [{ "key": "france", "parent": "paris" }, { "key": "rome", "labels.fr": "Rome", "parent": "nowhere" }] });
    let answer = act(&claude, &made["key"], "update", given).await;
    let expected = [
        ("values[0].parent", "value_in_itself"),
        ("values[1].parent", "unknown_value"),
    ];
    assert_eq!(
        wrongs(&answer),
        expected.map(|(a, b)| (a.to_owned(), b.to_owned()))
    );
    let given = json!({ "values": [{ "key": "france", "parent": "europe" }, { "key": "europe", "labels.fr": "Europe" }] });
    let done = act(&claude, &made["key"], "update", given).await.1;
    assert_eq!(done["parts"]["added"], json!(["europe"]), "{done}");
    assert_eq!(done["parts"]["changed"], json!(["france"]));
    let form = asked(&claude, Some(&made["key"]), "update").await;
    let lines = &parameter(&form, "values")["value"];
    assert_eq!(lines[2]["key"], "france", "{lines}");
    assert_eq!(lines[2]["parent"], "europe");
}
