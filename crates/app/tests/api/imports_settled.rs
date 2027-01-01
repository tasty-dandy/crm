//! The rows that an import refused: someone looks at them, corrects them, tries them again or
//! gives them up.

use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::api_keys::{key, profile as access};
use crate::backups::join_as;
use crate::batches::open;
use crate::common::{Client, inside};
use crate::imports::{
    IMPORTS, PRODUCTS, SUPPLIERS, Shop, address, counts, csv, download, off, row, run_path, sent,
};
use crate::modules::{refusal, why};
use crate::objects::id;
use crate::removal::{ended_batch, get};

fn refusals(run: &Value) -> String {
    format!("{}/refusals", run_path(run))
}

fn row_path(run: &Value, number: i32) -> String {
    format!("{}/rows/{number}", refusals(run))
}

fn correction(cells: Value) -> Value {
    json!({ "cells": cells })
}

fn lesson(value: &str) -> Value {
    json!({ "column": "Famille", "word": "Jardin", "value": value })
}

/// Its text, and how many rows.
async fn groups(client: &Client, run: &Value) -> Vec<(String, i64)> {
    let groups = get(client, &format!("{}/groups", refusals(run))).await;
    let groups = groups.as_array().unwrap().iter();
    groups
        .map(|one| {
            let text = one["text"].as_str().unwrap().to_owned();
            (text, one["rows"].as_i64().unwrap())
        })
        .collect()
}

/// Numbers of the rows that are shown.
async fn numbers(client: &Client, run: &Value, query: &str) -> Vec<i64> {
    let page = get(client, &format!("{}?{query}", refusals(run))).await;
    let rows = page["rows"].as_array().unwrap();
    assert_eq!(page["total"], rows.len(), "{page}");
    rows.iter()
        .map(|row| row["number"].as_i64().unwrap())
        .collect()
}

fn of<'a>(opened: &'a Value, column: &str) -> &'a Value {
    let mut columns = opened["columns"].as_array().unwrap().iter();
    columns.find(|one| one["name"] == column).unwrap()
}

fn texts(problems: &Value) -> Vec<&str> {
    let problems = problems.as_array().unwrap().iter();
    problems.map(|one| one["text"].as_str().unwrap()).collect()
}

/// Three rows of « Jardin », one without a name, and one with two problems.
const ROWS: [&str; 6] = [
    "Banc;BA-1;Jardin;10;;",
    "Serre;SE-1;JARDIN;20;;",
    ";XX-1;;;;",
    "Pot;PO-1;Jardin;abc;;",
    "Chaise;CH-1;Meubles;30;;",
    "Pelle;PE-1;;;31/02/2026;",
];

impl Shop {
    async fn category(&self, name: &str) -> Value {
        self.product(name).await["extended"]["category"].clone()
    }

    /// Adds « Jardin » to the list, as an administrator does in a copy.
    async fn garden(&self) {
        open(&self.claire).await;
        let lists = get(&self.claire, "/schemas/lists").await;
        let mut lists = lists.as_array().unwrap().iter();
        let list = lists.find(|list| list["labels"]["fr"] == "Catégories");
        let list = list.unwrap()["key"].as_str().unwrap();
        let value = json!({ "key": "garden", "labels": { "fr": "Jardin" }, "parent_id": null });
        let values = format!("/schemas/lists/{list}/values");
        self.claire.ok("POST", &values, value).await;
        ended_batch(&self.claire).await;
    }

    async fn retry(&self, run: &Value, confirmed: bool) -> Value {
        let path = format!("{}/retry", refusals(run));
        let body = json!({ "confirmed": confirmed });
        let run = self.claire.ok("POST", &path, body).await;
        assert_eq!(run["retrying"], true);
        self.followed(&run).await
    }
}

#[sqlx::test(migrations = false)]
async fn the_refused_rows_are_grouped_searched_and_opened(pool: PgPool) {
    let (shop, import) = Shop::ready(&pool).await;
    let claire = &shop.claire;
    let run = shop.send(&import, false, csv(&ROWS)).await;
    assert_eq!(counts(&run), [1, 0, 0, 5]);
    let said = [
        ("Famille : valeur inconnue", 3),
        ("Désignation : à remplir", 1),
        ("Prix HT : nombre faux", 1),
        ("En vente depuis : date fausse", 1),
    ];
    let said = said.map(|(text, rows)| (text.to_owned(), rows));
    assert_eq!(groups(claire, &run).await, said);
    let found = get(claire, &format!("{}/groups", refusals(&run))).await;
    let group = format!("group={}", found[0]["key"].as_str().unwrap());
    assert_eq!(numbers(claire, &run, "").await, [2, 3, 4, 5, 7]);
    assert_eq!(numbers(claire, &run, &group).await, [2, 3, 5]);
    // Whatever the case and the accents, in any cell, or by its number.
    assert_eq!(numbers(claire, &run, "search=jàrdin").await, [2, 3, 5]);
    assert_eq!(numbers(claire, &run, "search=pelle").await, [7]);
    assert_eq!(numbers(claire, &run, "search=4").await, [4]);
    let both = format!("{group}&search=pot");
    assert_eq!(numbers(claire, &run, &both).await, [5]);

    // All that it has, with all that is wrong.
    let opened = get(claire, &row_path(&run, 5)).await;
    assert_eq!(opened["state"], "refused");
    let columns = opened["columns"].as_array().unwrap();
    let cells: Vec<_> = columns.iter().map(|one| &one["text"]).collect();
    assert_eq!(cells, ["Pot", "PO-1", "Jardin", "abc", "", ""]);
    let wrong = of(&opened, "Famille");
    let why = ["« Jardin » n'est pas dans la liste"];
    assert_eq!(texts(&wrong["problems"]), why);
    let word = &wrong["input"]["word"];
    assert_eq!(
        (&word["word"], &word["rows"]),
        (&json!("Jardin"), &json!(3))
    );
    assert_eq!(word["others"], json!([2, 3]));
    assert!(word["list"].is_string());
    let why = ["« abc » n'est pas un nombre"];
    assert_eq!(texts(&of(&opened, "Prix HT")["problems"]), why);
    assert_eq!(off(&opened, "correct"), &Value::Null);
    assert_eq!(claire.get(&row_path(&run, 6)).await.0, 404);

    // Before anything is imported, they are only looked at.
    let trial = shop.send(&import, true, csv(&ROWS[..1])).await;
    assert_eq!(groups(claire, &trial).await.len(), 1);
    let opened = get(claire, &row_path(&trial, 2)).await;
    assert_eq!(opened["actions"], json!([]));
    let answer = claire
        .send("PUT", &row_path(&trial, 2), correction(json!({})))
        .await;
    assert_eq!(why_of(&answer), "not_imported_yet");
}

fn why_of(answer: &(axum::http::StatusCode, Value)) -> &str {
    answer.1["error"]["reason"].as_str().unwrap_or_default()
}

#[sqlx::test(migrations = false)]
async fn a_row_is_corrected_alone(pool: PgPool) {
    let (shop, import) = Shop::ready(&pool).await;
    let claire = &shop.claire;
    let run = shop.send(&import, false, csv(&ROWS)).await;
    // Each one with its own value.
    for (number, value, name) in [(2, "lighting", "Banc"), (3, "furniture", "Serre")] {
        let body = correction(json!({ "Famille": value }));
        let settled = claire.ok("PUT", &row_path(&run, number), body).await;
        assert_eq!(
            (&settled["entered"], &settled["record"]["name"]),
            (&json!(true), &json!(name))
        );
        assert_eq!(shop.category(name).await, value);
    }
    let now = get(claire, &run_path(&run)).await;
    assert_eq!(counts(&now), [3, 0, 0, 3]);
    assert_eq!(numbers(claire, &run, "search=jardin").await, [5]);
    // The import learnt nothing.
    let kept = get(claire, &format!("{IMPORTS}/{}", id(&import))).await;
    assert_eq!(kept["version"], import["version"]);
    assert_eq!(
        kept["settings"]["columns"][2]["words"],
        json!({ "Mobilier": "furniture" })
    );

    // Another reason: it stays, with this one and with what was typed.
    let body = correction(json!({ "Famille": "furniture", "Prix HT": "-3" }));
    let settled = claire.ok("PUT", &row_path(&run, 5), body).await;
    assert_eq!(settled["entered"], false);
    let opened = get(claire, &row_path(&run, 5)).await;
    assert_eq!(of(&opened, "Famille")["text"], "Meubles");
    assert_eq!(of(&opened, "Famille")["input"]["chosen"], "furniture");
    assert_eq!(texts(&of(&opened, "Prix HT")["problems"]), ["Au moins 0"]);
    let body = correction(json!({ "Prix HT": "12,50" }));
    claire.ok("PUT", &row_path(&run, 5), body).await;
    assert_eq!(shop.product("Pot").await["extended"]["price"], 12.5);

    // Nobody settles the same row twice, nor a column that the import does not read.
    let again = claire
        .send("PUT", &row_path(&run, 5), correction(json!({})))
        .await;
    assert_eq!(why(&again), refusal(409, "-", "row_settled"));
    let body = correction(json!({ "Couleur": "bleu" }));
    let answer = claire.send("PUT", &row_path(&run, 7), body).await;
    assert_eq!(
        why(&answer),
        refusal(422, "cells.Couleur", "column_not_used")
    );

    // Nor is a record written twice by the same file.
    let body = correction(json!({ "Désignation": "Autre", "Référence": "CH-1" }));
    claire.ok("PUT", &row_path(&run, 4), body).await;
    let opened = get(claire, &row_path(&run, 4)).await;
    let same = ["Même fiche que la ligne 6 du fichier"];
    assert_eq!(texts(&opened["problems"]), same);
    assert_eq!(shop.product("Chaise").await["extended"]["price"], 30);
}

#[sqlx::test(migrations = false)]
async fn a_word_is_explained_once_for_all_its_rows(pool: PgPool) {
    let (shop, import) = Shop::ready(&pool).await;
    let claire = &shop.claire;
    let run = shop.send(&import, false, csv(&ROWS)).await;
    let path = format!("{}/words", refusals(&run));
    let wrong = claire.send("POST", &path, lesson("nowhere")).await;
    assert_eq!(why_of(&wrong), "word_without_value");
    let started = claire.ok("POST", &path, lesson("lighting")).await;
    assert_eq!(
        (&started["retrying"], &started["retried"]),
        (&json!(true), &json!(3))
    );
    let now = shop.followed(&started).await;
    let told = ["retried", "retried_entered", "retried_refused"].map(|key| &now[key]);
    assert_eq!(told, [3, 2, 1]);
    assert_eq!(now["retried_by"], "Claire");
    assert_eq!(counts(&now), [3, 0, 0, 3]);
    for name in ["Banc", "Serre"] {
        assert_eq!(shop.category(name).await, "lighting");
    }
    // One of them had something else.
    let left = shop.refused(&run).await;
    let number = ["Prix HT : « abc » n'est pas un nombre"];
    assert!(left.contains(&row(5, &number)), "{left:?}");

    // The next files know the word, and the history of the import says it.
    let next = csv(&["Arrosoir;AR-1;jardin;;;"]);
    assert_eq!(counts(&shop.send(&import, false, next).await), [1, 0, 0, 0]);
    let kept = get(claire, &format!("{IMPORTS}/{}", id(&import))).await;
    assert_eq!(kept["version"], 2);
    let words = &kept["settings"]["columns"][2]["words"];
    assert_eq!(
        words,
        &json!({ "Jardin": "lighting", "Mobilier": "furniture" })
    );
}

#[sqlx::test(migrations = false)]
async fn a_value_added_to_the_list_lets_them_in(pool: PgPool) {
    let (shop, import) = Shop::ready(&pool).await;
    let claire = &shop.claire;
    let run = shop.send(&import, false, csv(&ROWS)).await;
    // Nothing changed: nothing enters, and nothing is lost.
    let same = shop.retry(&run, false).await;
    assert_eq!(counts(&same), counts(&run));
    assert_eq!(same["retried_refused"], 5);

    shop.garden().await;
    let now = shop.retry(&run, false).await;
    let told = ["retried", "retried_entered", "retried_refused"].map(|key| &now[key]);
    assert_eq!(told, [5, 2, 3], "{now}");
    assert_eq!(counts(&now), [3, 0, 0, 3]);
    assert_eq!(shop.category("Banc").await, "garden");

    // They were written by the same import: they go away with it, and so do the refusals.
    let told = get(claire, &format!("{}/undo", run_path(&run))).await;
    assert_eq!(told["archived"], 3);
    let undone = shop.undo(&run).await;
    assert_eq!(undone["state"], "undone");
    assert_eq!(
        (&undone["archived"], &undone["kept"]),
        (&json!(3), &json!(0))
    );
    assert_eq!(
        (&undone["refused"], &undone["abandoned"]),
        (&json!(0), &json!(3))
    );
    assert_eq!(shop.products().await.len(), 0);
    assert_eq!(numbers(claire, &run, "abandoned=true").await, [4, 5, 7]);
    let answer = claire
        .send("PUT", &row_path(&run, 4), correction(json!({})))
        .await;
    assert_eq!(why_of(&answer), "already_undone");
}

#[sqlx::test(migrations = false)]
async fn a_row_that_is_given_up_stays_visible(pool: PgPool) {
    let (shop, import) = Shop::ready(&pool).await;
    let claire = &shop.claire;
    let run = shop.send(&import, false, csv(&ROWS)).await;
    let path = format!("{}/abandon", row_path(&run, 4));
    assert_eq!(claire.status("POST", &path, Value::Null).await, 204);
    let now = get(claire, &run_path(&run)).await;
    assert_eq!((&now["refused"], &now["abandoned"]), (&json!(4), &json!(1)));
    assert_eq!(numbers(claire, &run, "").await, [2, 3, 5, 7]);
    assert_eq!(numbers(claire, &run, "abandoned=true").await, [4]);
    let opened = get(claire, &row_path(&run, 4)).await;
    assert_eq!(
        (&opened["state"], &opened["abandoned_by"]),
        (&json!("abandoned"), &json!("Claire"))
    );
    assert_eq!(opened["actions"], json!([]));
    assert_eq!(of(&opened, "Référence")["text"], "XX-1");
    let again = claire.send("POST", &path, Value::Null).await;
    assert_eq!(why(&again), refusal(409, "-", "row_settled"));
    // Nobody tries it again, and it is not in the file either.
    assert_eq!(shop.retry(&run, false).await["retried"], 4);
    let file = download(claire, &format!("/api{}/file", refusals(&run))).await;
    let again = shop.send(&import, true, file).await;
    assert_eq!(again["total"], 4);
}

#[sqlx::test(migrations = false)]
async fn an_old_refusal_never_wins_over_what_changed_since(pool: PgPool) {
    let (shop, import) = Shop::ready(&pool).await;
    let claire = &shop.claire;
    let old = csv(&["Banc;BA-1;Jardin;10;;", "Pot;PO-1;Jardin;5;;"]);
    let first = shop.send(&import, false, old).await;
    assert_eq!(get(claire, &run_path(&first)).await["newer"], Value::Null);
    let newer = csv(&["Banc neuf;BA-1;Meubles;12;;"]);
    let last = shop.send(&import, false, newer).await;
    let now = get(claire, &run_path(&first)).await;
    assert_eq!(now["newer"], last["at"]);
    assert_eq!(now["refused"], 2);

    shop.garden().await;
    let answer = claire
        .send("PUT", &row_path(&first, 2), correction(json!({})))
        .await;
    assert_eq!(why(&answer), refusal(409, "-", "confirm_changed"));
    assert_eq!(answer.1["error"]["record"], "Banc neuf");
    // All together, those that did not change enter, and the others say why they do not.
    let now = shop.retry(&first, false).await;
    assert_eq!(counts(&now), [1, 0, 0, 1]);
    let changed = ["La fiche « Banc neuf » a changé depuis ce fichier"];
    assert_eq!(shop.refused(&first).await, [row(2, &changed)]);
    let opened = get(claire, &row_path(&first, 2)).await;
    let record = &opened["problems"][0]["records"][0];
    assert_eq!(record["id"], shop.product("Banc neuf").await["id"]);
    assert_eq!(record["target"], "m_shop.product");

    let body = json!({ "cells": {}, "confirmed": true });
    let settled = claire.ok("PUT", &row_path(&first, 2), body).await;
    assert_eq!(settled["record"]["name"], "Banc");
    assert_eq!(shop.category("Banc").await, "garden");
    // The last file leaves it alone when it is undone.
    let undone = shop.undo(&last).await;
    assert_eq!(
        (&undone["archived"], &undone["kept"]),
        (&json!(0), &json!(1))
    );
}

#[sqlx::test(migrations = false)]
async fn nobody_reads_there_what_they_do_not_see_elsewhere(pool: PgPool) {
    let (shop, import) = Shop::ready(&pool).await;
    let claire = &shop.claire;
    let file = csv(&["Banc;BA-1;;;;Secret", "Pot;PO-1;Jardin;;;Lumen"]);
    let run = shop.send(&import, false, file).await;
    open(claire).await;
    let role = async |name: &str, permissions: &[&str]| {
        let role = json!({ "name": name, "permissions": permissions });
        let role = claire.ok("POST", "/roles", role).await;
        join_as(claire, name, &role["id"]).await
    };
    let writes = ["m_shop:product.read", "m_shop:product.write"];
    let hugo = role("hugo", &["imports.run", writes[0], writes[1]]).await;
    let emma = role("emma", &["m_shop:product.read"]).await;
    let marc = role("marc", &["imports.run", writes[0]]).await;
    ended_batch(claire).await;

    // The suppliers are not for Hugo: neither their names, nor by searching for them.
    let page = hugo.get(&refusals(&run)).await.1;
    assert!(!page.to_string().contains("Secret"), "{page}");
    assert!(!page.to_string().contains("Lumen"), "{page}");
    let text = &page["rows"][0]["problems"][0]["text"];
    assert_eq!(text, "Fournisseur : aucune fiche trouvée");
    assert_eq!(numbers(&hugo, &run, "search=secret").await, [0; 0]);
    assert_eq!(numbers(claire, &run, "search=secret").await, [2]);
    let opened = get(&hugo, &row_path(&run, 2)).await;
    let supplier = of(&opened, "Fournisseur");
    assert_eq!(
        (&supplier["hidden"], &supplier["text"], &supplier["input"]),
        (&json!(true), &json!(""), &Value::Null)
    );
    assert_eq!(off(&opened, "correct")["reason"], "no_access");
    let file = download(&hugo, &format!("/api{}/file", refusals(&run))).await;
    let checked = shop.send(&import, true, file).await;
    // Without their suppliers, one of them has nothing wrong any more.
    assert_eq!(counts(&checked), [1, 0, 0, 1]);
    let answer = hugo
        .send("PUT", &row_path(&run, 2), correction(json!({})))
        .await;
    assert_eq!(answer.0, 403);

    // Neither without the right to import, nor without the one to write.
    for (client, status) in [(&emma, 403), (&marc, 404)] {
        for path in [
            refusals(&run),
            row_path(&run, 2),
            format!("{}/groups", refusals(&run)),
        ] {
            assert_eq!(client.get(&path).await.0, status, "{path}");
        }
        let path = format!("{}/abandon", row_path(&run, 2));
        assert_eq!(client.status("POST", &path, Value::Null).await, status);
    }
}

#[sqlx::test(migrations = false)]
async fn another_record_is_named_to_whoever_sees_it(pool: PgPool) {
    let (shop, import) = Shop::ready(&pool).await;
    let claire = &shop.claire;
    let product = json!({ "name": "Chaise", "extended": { "reference": "CH-1" } });
    let chair = claire.ok("POST", PRODUCTS, product).await;
    let path = format!("{PRODUCTS}/{}/archive", id(&chair));
    claire.accept("POST", &path, Value::Null).await;
    let run = shop.send(&import, false, csv(&["Chaise;CH-1;;;;"])).await;
    let opened = get(claire, &row_path(&run, 2)).await;
    let problem = &opened["problems"][0];
    assert_eq!(problem["text"], "La fiche « Chaise » est archivée");
    assert_eq!(problem["records"][0]["id"], chair["id"]);

    // A program reads the same, by pages.
    let all = ["imports.run", "m_shop:product.read", "m_shop:product.write"];
    let (program, _) = key(claire, "ERP", &access(claire, "ERP", &all).await).await;
    let path = format!("{}/runs/{}/refusals?limit=1", address(&import), id(&run));
    let page = get(&program, &path).await;
    let problem = &page["rows"][0]["problems"][0];
    assert_eq!(
        (&problem["reason"], &problem["records"][0]["name"]),
        (&json!("archived_record"), &json!("Chaise"))
    );
    let path = format!("{}/runs/{}", address(&import), id(&run));
    assert_eq!(get(&program, &path).await["abandoned"], 0);
    // It settles nothing: that is for people.
    let path = row_path(&run, 2);
    let answer = program.send("PUT", &path, correction(json!({}))).await;
    assert_eq!(answer.0, 403);
}

#[sqlx::test(migrations = false)]
async fn what_they_had_is_kept_no_longer_than_the_messages(pool: PgPool) {
    let (shop, import) = Shop::ready(&pool).await;
    let claire = &shop.claire;
    let run = shop.send(&import, false, csv(&ROWS)).await;
    let inside = inside(&pool, "Recette").await;
    sqlx::query("UPDATE imports.runs SET at = at - interval '31 days'")
        .execute(&inside)
        .await
        .unwrap();
    shop.work.run_pending().await.unwrap();
    assert_eq!(
        off(&get(claire, &run_path(&run)).await, "retry"),
        &Value::Null
    );
    open(claire).await;
    let limit = json!({ "max_days": 30, "confirmed": true });
    claire.ok("PUT", "/webhooks/retention", limit).await;
    ended_batch(claire).await;
    shop.work.run_pending().await.unwrap();
    let now = get(claire, &run_path(&run)).await;
    assert_eq!(off(&now, "retry")["reason"], "rows_gone");
    assert_eq!(now["kept_until"], Value::Null);
    let opened = get(claire, &row_path(&run, 2)).await;
    assert_eq!(
        (&opened["number"], &opened["emptied"]),
        (&json!(2), &json!(true))
    );
    let wrong = of(&opened, "Famille");
    assert_eq!(wrong["text"], "");
    assert_eq!(texts(&wrong["problems"]), ["Valeur inconnue"]);
    assert_eq!(off(&opened, "correct")["reason"], "row_emptied");
    assert_eq!(groups(claire, &run).await[0].1, 3);
    let path = format!("{}/abandon", row_path(&run, 2));
    assert_eq!(claire.status("POST", &path, Value::Null).await, 204);
}

#[sqlx::test(migrations = false)]
async fn two_things_at_once_never_touch_the_same_rows(pool: PgPool) {
    let (shop, import) = Shop::ready(&pool).await;
    let claire = &shop.claire;
    let run = shop.send(&import, false, csv(&ROWS)).await;
    let retry = format!("{}/retry", refusals(&run));
    claire.ok("POST", &retry, json!({})).await;
    for (method, path, body) in [
        ("POST", retry.clone(), json!({})),
        ("PUT", row_path(&run, 2), correction(json!({}))),
        (
            "POST",
            format!("{}/abandon", row_path(&run, 2)),
            Value::Null,
        ),
        ("POST", format!("{}/undo", run_path(&run)), Value::Null),
        (
            "POST",
            format!("{}/words", refusals(&run)),
            lesson("lighting"),
        ),
    ] {
        let answer = claire.send(method, &path, body).await;
        assert_eq!(why(&answer), refusal(409, "-", "import_running"), "{path}");
    }
    let file = claire.upload(&address(&import), csv(&ROWS[..1])).await;
    assert_eq!(why(&file), refusal(409, "-", "import_running"));
    // They are still told meanwhile.
    assert_eq!(numbers(claire, &run, "").await.len(), 5);
    let now = shop.followed(&run).await;
    assert_eq!(counts(&now), counts(&run));

    // Whoever tries again needs the rights then, and a stop loses nothing.
    claire.ok("POST", &retry, json!({})).await;
    let inside = inside(&pool, "Recette").await;
    sqlx::query("UPDATE imports.runs SET retried_by = 'user:nobody'")
        .execute(&inside)
        .await
        .unwrap();
    let now = shop.followed(&run).await;
    assert_eq!(now["retry_stopped"]["reason"], "sender_gone", "{now}");
    assert_eq!(
        (&now["state"], &now["stopped"]),
        (&json!("done"), &Value::Null)
    );
    assert_eq!(numbers(claire, &run, "").await.len(), 5);
}

#[sqlx::test(migrations = false)]
async fn twenty_thousand_refusals_for_one_reason_stay_quick(pool: PgPool) {
    let (shop, import) = Shop::ready(&pool).await;
    let claire = &shop.claire;
    claire
        .ok("POST", SUPPLIERS, json!({ "name": "Orme" }))
        .await;
    let run = shop.send(&import, false, csv(&ROWS[..1])).await;
    let inside = inside(&pool, "Recette").await;
    sqlx::query(
        "INSERT INTO imports.rows (run_id, number, cells, state, problems)
         SELECT run_id, n, jsonb_set(cells, '{1}', to_jsonb('R-' || n)), state, problems
         FROM imports.rows, generate_series(3, 20001) n",
    )
    .execute(&inside)
    .await
    .unwrap();
    sqlx::query("UPDATE imports.runs SET total = 20000, refused = 20000")
        .execute(&inside)
        .await
        .unwrap();
    let said = [("Famille : valeur inconnue".to_owned(), 20_000)];
    let mut slowest = Duration::ZERO;
    for path in [
        run_path(&run),
        format!("{}/groups", refusals(&run)),
        format!("{}?limit=50&offset=19950", refusals(&run)),
        format!("{}?search=R-19999", refusals(&run)),
        row_path(&run, 20_001),
    ] {
        let start = Instant::now();
        let answer = get(claire, &path).await;
        let took = start.elapsed();
        println!("{took:?} {path}");
        slowest = slowest.max(took);
        if path.contains("search") {
            assert_eq!(answer["total"], 1);
        }
    }
    assert_eq!(groups(claire, &run).await, said);
    let start = Instant::now();
    let path = format!("{}/words", refusals(&run));
    let started = claire.ok("POST", &path, lesson("lighting")).await;
    println!("{:?} to start", start.elapsed());
    assert_eq!(started["retried"], 20_000);
    assert!(slowest < Duration::from_secs(3), "{slowest:?}");
}

#[sqlx::test(migrations = false)]
async fn who_followed_a_file_to_its_end_is_not_told_that_it_goes_on(pool: PgPool) {
    let (shop, import) = Shop::ready(&pool).await;
    let claire = &shop.claire;
    let run = sent(claire, &import, false, csv(&ROWS)).await;
    shop.work.run_pending().await.unwrap();
    let retry = format!("{}/retry", refusals(&run));
    claire.ok("POST", &retry, json!({})).await;
    let path = format!("{}/runs/{}", address(&import), id(&run));
    let told = get(claire, &path).await;
    assert_eq!(
        (&told["state"], &told["refused"]),
        (&json!("done"), &json!(5))
    );
}
