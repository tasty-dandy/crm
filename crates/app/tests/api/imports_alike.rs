//! Rows that look like records: someone says what they are, and nothing is refused for that.

use std::time::Instant;

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::api_keys::{key, profile as access};
use crate::backups::join_as;
use crate::batches::open;
use crate::common::{Client, inside};
use crate::imports::{
    IMPORTS, PRODUCTS, Shop, address, catalogue, column, counts, csv, off, row, run_path, sent,
};
use crate::modules::{refusal, why};
use crate::objects::id;
use crate::removal::{ended_batch, get};

const ORME: &str = "Fauteuil Orme;FA-1;Mobilier;100,00;;";
/// It looks like the first one, and has another reference.
const ORMES: &str = "Fauteuil Ormes;FA-2;Mobilier;200,00;;";
const TABLE: &str = "Table basse;TA-1;Mobilier;50,00;;";

fn near(name: &str) -> Value {
    json!({ "key": "near", "labels": { "fr": "Noms proches" }, "fields": ["name"], "loose": true,
            "alike": { (name): { "level": "normal", "ignored": null } } })
}

async fn with_rule(shop: &Shop, table: &str, rule: Value) {
    open(&shop.claire).await;
    let path = format!("/schemas/tables/{table}/duplicate_rules");
    shop.claire.ok("POST", &path, rule).await;
    ended_batch(&shop.claire).await;
}

/// The products that look like each other are told, and the first one is there.
async fn shop(pool: &PgPool) -> (Shop, Value) {
    let (shop, import) = Shop::ready(pool).await;
    with_rule(&shop, "m_shop.product", near("name")).await;
    let run = shop.send(&import, false, csv(&[ORME])).await;
    assert_eq!(tally(&run), [1, 0, 0, 0, 0, 0], "{run}");
    (shop, import)
}

/// Made, changed, as they were, refused, set aside, left out.
fn tally(run: &Value) -> [i64; 6] {
    let [created, updated, unchanged, refused] = counts(run);
    let [alike, abandoned] = ["alike", "abandoned"].map(|key| run[key].as_i64().unwrap());
    [created, updated, unchanged, refused, alike, abandoned]
}

fn all(run: &Value) -> String {
    format!("{}/alike", run_path(run))
}

fn at(run: &Value, number: i64) -> String {
    format!("{}/alike/rows/{number}", run_path(run))
}

async fn now(client: &Client, run: &Value) -> Value {
    get(client, &run_path(run)).await
}

/// Their number, the records that they look like, and the row that they look like.
async fn told(client: &Client, run: &Value, asked: &str) -> Vec<(i64, Vec<String>, Value)> {
    let page = get(client, &format!("{}?{asked}", all(run))).await;
    let rows = page["rows"].as_array().unwrap();
    assert_eq!(page["total"], rows.len(), "{page}");
    let names = |row: &Value| {
        let records = row["records"].as_array().unwrap().iter();
        let names = records.map(|one| one["name"].as_str().unwrap().to_owned());
        names.collect()
    };
    rows.iter()
        .map(|row| {
            (
                row["number"].as_i64().unwrap(),
                names(row),
                row["row"].clone(),
            )
        })
        .collect()
}

fn like(number: i64, names: &[&str], row: Value) -> (i64, Vec<String>, Value) {
    let names = names.iter().map(|&name| name.to_owned()).collect();
    (number, names, row)
}

async fn choose(client: &Client, run: &Value, number: i64, choice: Value) -> (StatusCode, Value) {
    client.send("PUT", &at(run, number), choice).await
}

async fn chosen(client: &Client, run: &Value, number: i64, choice: Value) -> Value {
    let (status, settled) = choose(client, run, number, choice).await;
    assert_eq!(status, StatusCode::OK, "{settled}");
    settled
}

fn create() -> Value {
    json!({ "choice": "create" })
}

fn skip() -> Value {
    json!({ "choice": "skip" })
}

fn update(record: &Value) -> Value {
    json!({ "choice": "update", "record": record["id"] })
}

async fn imported(shop: &Shop, run: &Value) -> Value {
    let path = format!("{}/import", run_path(run));
    let started = shop.claire.ok("POST", &path, Value::Null).await;
    shop.followed(&started).await
}

#[sqlx::test(migrations = false)]
async fn someone_says_what_each_row_is_before_the_import(pool: PgPool) {
    let (shop, import) = shop(&pool).await;
    let claire = &shop.claire;
    let orme = shop.product("Fauteuil Orme").await;
    let rows = [
        ORMES,
        "Fauteuil Ormel;FA-3;Mobilier;300,00;;",
        "Fauteuil Ormed;FA-4;Mobilier;400,00;;",
        TABLE,
        // The reference says which one it is: nothing to ask.
        "Fauteuil Orme;FA-1;Mobilier;150,00;;",
    ];
    let trial = shop.send(&import, true, csv(&rows)).await;
    assert_eq!(tally(&trial), [1, 1, 0, 0, 3, 0], "{trial}");
    assert_eq!(shop.refused(&trial).await, []);
    assert_eq!(
        told(claire, &trial, "waiting=true").await,
        [
            like(2, &["Fauteuil Orme"], Value::Null),
            like(3, &["Fauteuil Orme"], json!(2)),
            like(4, &["Fauteuil Orme"], json!(2)),
        ]
    );
    let keys = |page: &Value| -> Vec<String> {
        let actions = page["actions"].as_array().unwrap().iter();
        let keys = actions.map(|one| one["key"].as_str().unwrap().to_owned());
        keys.collect()
    };
    assert_eq!(keys(&trial["alike_rows"]), ["create", "update", "skip"]);
    let opened = get(claire, &at(&trial, 2)).await;
    assert_eq!(keys(&opened), ["create", "update", "skip"]);
    assert_eq!(opened["similar"]["records"][0]["name"], "Fauteuil Orme");
    assert_eq!(opened["columns"][1]["text"], "FA-2");

    // Each choice says at once what it would do, and another one can be made.
    chosen(claire, &trial, 2, skip()).await;
    assert_eq!(
        tally(&now(claire, &trial).await),
        [1, 1, 0, 0, 2, 1],
        "left out"
    );
    chosen(claire, &trial, 2, create()).await;
    assert_eq!(tally(&now(claire, &trial).await), [2, 1, 0, 0, 2, 0]);
    // Another row of the file already updates this record.
    let twice = choose(claire, &trial, 3, update(&orme)).await;
    assert_eq!(why(&twice), refusal(409, "-", "choice_refused"));
    assert_eq!(tally(&now(claire, &trial).await), [2, 1, 0, 0, 2, 0]);
    chosen(claire, &trial, 3, skip()).await;

    // The one that is left is set aside, and can be settled afterwards.
    let run = imported(&shop, &trial).await;
    assert_eq!(tally(&run), [2, 1, 0, 0, 1, 1], "{run}");
    let names: Vec<_> = shop.products().await;
    let names: Vec<_> = names.iter().map(|one| one["name"].clone()).collect();
    assert_eq!(names, ["Fauteuil Orme", "Fauteuil Ormes", "Table basse"]);
    let (_, records, like) = told(claire, &run, "waiting=true").await.remove(0);
    assert_eq!((records.len(), like), (2, json!(2)));
    let ormes = shop.product("Fauteuil Ormes").await;
    let settled = chosen(claire, &run, 4, create()).await;
    assert_eq!(settled["entered"], true, "{settled}");
    let run = now(claire, &run).await;
    assert_eq!(tally(&run), [3, 1, 0, 0, 0, 1]);
    let again = choose(claire, &run, 4, update(&ormes)).await;
    assert_eq!(why(&again), refusal(409, "-", "row_settled"));
}

#[sqlx::test(migrations = false)]
async fn a_row_updates_the_record_that_someone_chose(pool: PgPool) {
    let (shop, mut import) = shop(&pool).await;
    let claire = &shop.claire;
    let orme = shop.product("Fauteuil Orme").await;
    // Even when the records that are there are kept: someone said so.
    let mut kept = catalogue();
    kept["on_existing"] = json!("keep");
    kept["version"] = import["version"].clone();
    let path = format!("{IMPORTS}/{}", id(&import));
    import = claire.ok("PUT", &path, kept).await;
    let trial = shop.send(&import, true, csv(&[ORMES, TABLE])).await;
    chosen(claire, &trial, 2, update(&orme)).await;
    assert_eq!(tally(&now(claire, &trial).await), [1, 1, 0, 0, 0, 0]);
    let path = format!("{}/preview/rows/2", run_path(&trial));
    let preview = get(claire, &path).await;
    assert_eq!(preview["record"], orme["id"], "{preview}");
    assert_eq!(shop.products().await.len(), 1, "only tried");

    let run = imported(&shop, &trial).await;
    assert_eq!(tally(&run), [1, 1, 0, 0, 0, 0]);
    let ormes = shop.product("Fauteuil Ormes").await;
    assert_eq!(ormes["id"], orme["id"]);
    assert_eq!(ormes["extended"]["reference"], "FA-2");

    let undone = shop.undo(&run).await;
    assert_eq!(undone["state"], "undone", "{undone}");
    let back = shop.product("Fauteuil Orme").await;
    assert_eq!(back["extended"]["reference"], "FA-1");
    assert_eq!(shop.products().await.len(), 1);
}

#[sqlx::test(migrations = false)]
async fn a_record_that_changed_since_it_was_chosen_is_not_written(pool: PgPool) {
    let (shop, import) = shop(&pool).await;
    let claire = &shop.claire;
    let orme = shop.product("Fauteuil Orme").await;
    let trial = shop.send(&import, true, csv(&[ORMES, TABLE])).await;
    chosen(claire, &trial, 2, update(&orme)).await;
    shop.change(&orme, "Fauteuil Orme", json!({ "color": "vert" }))
        .await;
    let page = get(claire, &all(&trial)).await;
    assert_eq!(page["rows"][0]["changed_since"], true, "{page}");
    let run = imported(&shop, &trial).await;
    assert_eq!(tally(&run), [1, 0, 0, 1, 0, 0]);
    let changed = "La fiche « Fauteuil Orme », que vous aviez choisie, a changé depuis";
    assert_eq!(shop.refused(&run).await, [row(2, &[changed])]);
    assert_eq!(shop.products().await.len(), 2);

    // Tried again, it is asked about once more: nobody wrote it twice.
    let retry = format!("{}/refusals/retry", run_path(&run));
    let started = claire.ok("POST", &retry, json!({})).await;
    let run = shop.followed(&started).await;
    assert_eq!(tally(&run), [1, 0, 0, 0, 1, 0]);
    assert_eq!(run["retried_alike"], 1);

    // Archived since: it is told, and cannot be chosen.
    let trial = shop
        .send(
            &import,
            true,
            csv(&[ORMES, "Étagère;ET-1;Mobilier;20,00;;"]),
        )
        .await;
    let orme = shop.product("Fauteuil Orme").await;
    chosen(claire, &trial, 2, update(&orme)).await;
    let path = format!("{PRODUCTS}/{}/archive", id(&orme));
    claire.ok("POST", &path, Value::Null).await;
    let run = imported(&shop, &trial).await;
    assert_eq!(tally(&run), [1, 0, 0, 1, 0, 0]);
    let refused = shop.refused(&run).await;
    assert!(refused[0].1[0].contains("archivée"), "{refused:?}");
    let trial = shop.send(&import, true, csv(&[ORMES])).await;
    let opened = get(claire, &at(&trial, 2)).await;
    assert_eq!(opened["records"][0]["archived"], true);
    assert_eq!(
        opened["actions"].as_array().unwrap().len(),
        2,
        "no update: {opened}"
    );
    let answer = choose(claire, &trial, 2, update(&orme)).await;
    assert_eq!(why(&answer), refusal(409, "-", "choice_refused"));
}

#[sqlx::test(migrations = false)]
async fn all_of_them_are_settled_at_once(pool: PgPool) {
    let (shop, import) = shop(&pool).await;
    let claire = &shop.claire;
    let rows = [
        ORMES,
        TABLE,
        "Tables basse;TA-2;Mobilier;60,00;;",
        "Chaise;CH-1;Mobilier;10,00;;",
    ];
    let trial = shop.send(&import, true, csv(&rows)).await;
    assert_eq!(tally(&trial), [2, 0, 0, 0, 2, 0], "{trial}");

    // The one that looks like another row is no record yet.
    let started = claire
        .ok("POST", &all(&trial), json!({ "choice": "update" }))
        .await;
    assert_eq!(started["state"], "running");
    let trial = shop.followed(&started).await;
    assert_eq!(tally(&trial), [2, 1, 0, 0, 1, 0]);
    let none = claire
        .send("POST", &all(&trial), json!({ "choice": "update" }))
        .await;
    assert_eq!(why(&none), refusal(409, "-", "none_looks_like_only_one"));
    let skipped = claire.ok("POST", &all(&trial), skip()).await;
    assert_eq!(tally(&skipped), [2, 1, 0, 0, 0, 1]);
    let none = claire.send("POST", &all(&trial), create()).await;
    assert_eq!(why(&none), refusal(409, "-", "nothing_to_choose"));

    // Nobody said anything: they wait after the import, and all enter together.
    let trial = shop.send(&import, true, csv(&rows)).await;
    let run = imported(&shop, &trial).await;
    assert_eq!(tally(&run), [2, 0, 0, 0, 2, 0]);
    assert_eq!(shop.products().await.len(), 3);
    let started = claire.ok("POST", &all(&run), create()).await;
    assert_eq!(started["retrying"], true);
    let run = shop.followed(&started).await;
    assert_eq!(tally(&run), [4, 0, 0, 0, 0, 0]);
    assert_eq!(shop.products().await.len(), 5);

    // The same file again: each one is known by its reference.
    let again = shop.send(&import, false, csv(&rows)).await;
    assert_eq!(tally(&again), [0, 0, 4, 0, 0, 0], "{again}");
}

#[sqlx::test(migrations = false)]
async fn nothing_is_imported_while_all_of_them_wait(pool: PgPool) {
    let (shop, import) = shop(&pool).await;
    let claire = &shop.claire;
    let trial = shop.send(&import, true, csv(&[ORMES])).await;
    assert_eq!(off(&trial, "import")["reason"], "choose_first", "{trial}");
    chosen(claire, &trial, 2, create()).await;
    let trial = now(claire, &trial).await;
    assert_eq!(off(&trial, "import"), &Value::Null);

    // A record that they did not know of came meanwhile: they are asked again.
    let other = json!({ "name": "Fauteuils Ormes", "extended": { "reference": "FA-9" } });
    claire
        .ok("POST", &format!("{PRODUCTS}?anyway=true"), other.clone())
        .await;
    let run = imported(&shop, &trial).await;
    assert_eq!(tally(&run), [0, 0, 0, 0, 1, 0], "{run}");

    // Undone, or stopped: what waited is given up with the rest.
    chosen(claire, &run, 2, create()).await;
    let run = shop.undo(&run).await;
    assert_eq!(
        (&run["state"], &run["alike"]),
        (&json!("undone"), &json!(0))
    );
}

#[sqlx::test(migrations = false)]
async fn what_waited_is_given_up_when_the_import_is_undone(pool: PgPool) {
    let (shop, import) = shop(&pool).await;
    let run = shop.send(&import, false, csv(&[ORMES, TABLE])).await;
    assert_eq!(tally(&run), [1, 0, 0, 0, 1, 0]);
    let run = shop.undo(&run).await;
    assert_eq!(
        (&run["alike"], &run["abandoned"]),
        (&json!(0), &json!(1)),
        "{run}"
    );
    let answer = choose(&shop.claire, &run, 2, create()).await;
    assert_eq!(answer.0, 409, "{answer:?}");
    assert_eq!(shop.products().await.len(), 1);
}

#[sqlx::test(migrations = false)]
async fn a_program_is_told_and_not_asked(pool: PgPool) {
    let (shop, import) = shop(&pool).await;
    let allowed = ["imports.run", "m_shop:product.read", "m_shop:product.write"];
    let mut import = import;
    let mut plain = catalogue();
    plain["version"] = import["version"].clone();
    plain["columns"].as_array_mut().unwrap().truncate(5);
    let path = format!("{IMPORTS}/{}", id(&import));
    import = shop.claire.ok("PUT", &path, plain).await;
    let given = access(&shop.claire, "ERP", &allowed).await;
    let (program, _) = key(&shop.claire, "ERP", &given).await;
    let run = sent(
        &program,
        &import,
        false,
        csv(&[ORMES, "Fauteuil Ormel;FA-3;;;;", TABLE]),
    )
    .await;
    shop.work.run_pending().await.unwrap();
    let path = format!("{}/runs/{}", address(&import), id(&run));
    let followed = get(&program, &path).await;
    assert_eq!(tally(&followed), [3, 0, 0, 0, 0, 0], "{followed}");
    assert_eq!(followed["similar"], 2);
    let similar = get(&program, &format!("{path}/similar")).await;
    assert_eq!(similar["total"], 2, "{similar}");
    let first = &similar["rows"][0];
    assert_eq!(
        (&first["number"], &first["set_aside"]),
        (&json!(2), &json!(false))
    );
    assert_eq!(first["record"]["name"], "Fauteuil Ormes");
    assert_eq!(first["similar"][0]["name"], "Fauteuil Orme");
    assert_eq!(first["similar"][0]["archived"], false);
    assert_eq!(similar["rows"][1]["similar_row"], 2);
}

#[sqlx::test(migrations = false)]
async fn nobody_is_told_of_records_that_they_do_not_see(pool: PgPool) {
    let (shop, _) = shop(&pool).await;
    let claire = &shop.claire;
    open(claire).await;
    let allowed = ["imports.run", "m_shop:product.read", "m_shop:product.write"];
    let own = json!({ "name": "Terrain", "permissions": allowed,
                      "scopes": { "m_shop:product.read": "own" } });
    let own = claire.ok("POST", "/roles", own).await["id"].clone();
    let ines = join_as(claire, "ines", &own).await;
    ended_batch(claire).await;
    let members = get(claire, "/users").await;
    let mut members = members.as_array().unwrap().iter();
    let me = members.find(|one| one["name"] == "ines");
    let me = me.expect("she is a member")["id"].clone();
    let plain = json!({
        "name": "Simple", "fixed": { "assigned_user_id": me }, "object": "m_shop:product", "sheet": null, "on_existing": "update",
        "version": null,
        "columns": [column("Désignation", "name", json!({})),
                    column("Référence", "extended.reference", json!({}))],
    });
    let plain = claire.ok("POST", IMPORTS, plain).await;
    let run = sent(&ines, &plain, true, csv(&[ORMES, TABLE])).await;
    shop.work.run_pending().await.unwrap();
    // The one that is there is not hers: nothing says that it exists.
    let hers = now(&ines, &run).await;
    let refusals = get(&ines, &format!("{}/refusals", run_path(&run))).await;
    assert_eq!(tally(&hers), [2, 0, 0, 0, 0, 0], "{refusals}");
    assert_eq!(hers["alike_rows"]["waiting"], 0);

    // What someone else's file looks like is not for her either.
    let run = shop.send(&plain, true, csv(&[ORMES, TABLE])).await;
    assert_eq!(run["alike_rows"]["waiting"], 1);
    let hers = now(&ines, &run).await;
    assert_eq!(hers["alike_rows"]["waiting"], 0);
    assert_eq!(told(&ines, &run, "").await, []);
    assert_eq!(ines.get(&at(&run, 2)).await.0, 404);
    let answer = choose(&ines, &run, 2, create()).await;
    assert_eq!(answer.0, 404, "{answer:?}");
}

#[sqlx::test(migrations = false)]
async fn what_they_had_goes_with_the_other_rows(pool: PgPool) {
    let (shop, import) = shop(&pool).await;
    let claire = &shop.claire;
    let run = shop.send(&import, false, csv(&[ORMES, TABLE])).await;
    let inside = inside(&pool, "Recette").await;
    sqlx::query("UPDATE imports.runs SET keep_until = now() - interval '1 minute'")
        .execute(&inside)
        .await
        .unwrap();
    shop.work.run_pending().await.unwrap();
    let opened = get(claire, &at(&run, 2)).await;
    assert_eq!(
        (&opened["emptied"], &opened["columns"]),
        (&json!(true), &json!([])),
        "{opened}"
    );
    let answer = choose(claire, &run, 2, create()).await;
    assert_eq!(why(&answer), refusal(409, "-", "row_emptied"));
    chosen(claire, &run, 2, skip()).await;
    assert_eq!(tally(&now(claire, &run).await), [1, 0, 0, 0, 0, 1]);
}

#[sqlx::test(migrations = false)]
async fn accounts_and_contacts_are_asked_about_too(pool: PgPool) {
    let (shop, _) = Shop::ready(&pool).await;
    let claire = &shop.claire;
    with_rule(&shop, "accounts", near("name")).await;
    with_rule(&shop, "contacts", {
        let mut rule = near("last_name");
        rule["fields"] = json!(["last_name", "first_name"]);
        rule
    })
    .await;
    let quai = claire
        .ok(
            "POST",
            "/accounts",
            json!({ "name": "Brasserie du Quai", "status": "customer" }),
        )
        .await;
    let accounts = json!({
        "name": "Comptes", "object": "account", "sheet": null, "on_existing": "update",
        "version": null, "fixed": { "status": "customer" },
        "columns": [column("Nom", "name", json!({})), column("Pays", "country", json!({}))],
    });
    let accounts = claire.ok("POST", IMPORTS, accounts).await;
    let file = |text: &str| text.as_bytes().to_vec();
    let trial = shop
        .send(
            &accounts,
            true,
            file("Nom;Pays\nBrasserie des Quais;FR\nGarage;FR\n"),
        )
        .await;
    assert_eq!(tally(&trial), [1, 0, 0, 0, 1, 0], "{trial}");
    chosen(claire, &trial, 2, update(&quai)).await;
    let run = imported(&shop, &trial).await;
    assert_eq!(tally(&run), [1, 1, 0, 0, 0, 0]);
    let now_named = get(claire, &format!("/accounts/{}", id(&quai))).await;
    assert_eq!(now_named["name"], "Brasserie des Quais");

    let contacts = json!({
        "name": "Contacts", "object": "contact", "sheet": null, "on_existing": "update",
        "version": null,
        "columns": [column("Prénom", "first_name", json!({})), column("Nom", "last_name", json!({}))],
    });
    let contacts = claire.ok("POST", IMPORTS, contacts).await;
    let trial = shop
        .send(
            &contacts,
            true,
            file("Prénom;Nom\nAda;Lemaire\nAda;Lemaires\n"),
        )
        .await;
    assert_eq!(tally(&trial), [1, 0, 0, 0, 1, 0], "{trial}");
    assert_eq!(
        told(claire, &trial, "waiting=true").await,
        [like(3, &[], json!(2))]
    );
    let run = imported(&shop, &trial).await;
    let (_, records, _) = told(claire, &run, "waiting=true").await.remove(0);
    assert_eq!(records.len(), 1, "the one that the row 2 made");

    // Once she is anonymised, nothing that she had is left in what waits.
    let page = get(claire, "/contacts?sort=name&limit=100").await;
    let ada = page["items"].as_array().unwrap()[0].clone();
    let path = format!("/contacts/{}/anonymise", id(&ada));
    claire.ok("POST", &path, json!({})).await;
    let inside = inside(&pool, "Recette").await;
    let looks: i64 = sqlx::query_scalar("SELECT count(*) FROM imports.looks")
        .fetch_one(&inside)
        .await
        .unwrap();
    assert_eq!(looks, 0);
}

/// With the rule and without it. 4,000 rows were measured: 60 seconds without, 82 with.
#[sqlx::test(migrations = false)]
async fn many_rows_are_compared_quickly(pool: PgPool) {
    const ROWS: usize = 1000;
    let words = [
        "Fauteuil", "Table", "Lampe", "Banc", "Chaise", "Bureau", "Armoire", "Coffre", "Miroir",
        "Tapis", "Vase", "Console",
    ];
    let places = [
        "Orme", "Nantes", "Lyon", "Cassis", "Brest", "Dinard", "Honfleur", "Vannes", "Quimper",
        "Annecy", "Colmar", "Menton", "Bayonne",
    ];
    let line = |n: usize| {
        // One of four is named like the one before it.
        let named = if n % 4 == 3 { n - 1 } else { n };
        let (word, place) = (words[named % words.len()], places[named / 7 % places.len()]);
        let other = places[named / 91 % places.len()];
        format!(
            "{word} {place} {other} {};R-{n};Mobilier;10,00;;",
            named * 7919
        )
    };
    let rows: Vec<String> = (0..ROWS).map(line).collect();
    let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
    let (shop, import) = Shop::ready(&pool).await;
    let start = Instant::now();
    let run = shop.send(&import, true, csv(&rows)).await;
    let without = start.elapsed();
    assert_eq!(run["refused"], 0, "{run}");
    with_rule(&shop, "m_shop.product", near("name")).await;
    let start = Instant::now();
    let trial = shop.send(&import, true, csv(&rows)).await;
    let with = start.elapsed();
    println!(
        "{ROWS} rows: {without:?} without, {with:?} with, {:?}",
        tally(&trial)
    );
    let start = Instant::now();
    get(&shop.claire, &run_path(&trial)).await;
    get(
        &shop.claire,
        &format!("{}?waiting=true&limit=50", all(&trial)),
    )
    .await;
    println!("{:?} to read them", start.elapsed());
    assert_eq!(trial["alike"], ROWS / 4, "{trial}");
    assert!(with < without * 4, "{without:?} {with:?}");
}
