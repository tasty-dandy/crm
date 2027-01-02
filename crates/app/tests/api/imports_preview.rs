//! The records as a trial would make them: someone looks at them before importing anything.

use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::api_keys::{key, profile as access};
use crate::backups::join_as;
use crate::batches::open;
use crate::common::{Client, inside};
use crate::imports::{
    IMPORTS, PRODUCT, PRODUCTS, SUPPLIERS, Shop, address, catalogue, column, counts, csv, run_path,
    sent,
};
use crate::modules::{refusal, why};
use crate::objects::{field, id, schema_of};
use crate::removal::{ended_batch, get};

const ROWS: [&str; 4] = [
    "Chaise;CH-1;Mobilier;149,00;12/01/2026;Atelier Nord",
    "Lampe Orme;LP-1;Luminaires;89,50;;Lumen",
    "Table;TA-1;Jardin;10;;",
    "Banc;BA-1;Mobilier;20;;Lumen",
];

fn preview(run: &Value) -> String {
    format!("{}/preview", run_path(run))
}

async fn opened(client: &Client, run: &Value, number: i32) -> Value {
    get(client, &format!("{}/rows/{number}", preview(run))).await
}

fn of<'a>(row: &'a Value, field: &str) -> &'a Value {
    let mut fields = row["fields"].as_array().unwrap().iter();
    let found = fields.find(|one| one["field"] == field);
    found.unwrap_or_else(|| panic!("no {field} in {row}"))
}

async fn numbers(client: &Client, run: &Value, query: &str) -> Vec<i64> {
    let page = get(client, &format!("{}?{query}", preview(run))).await;
    let rows = page["rows"].as_array().unwrap();
    assert_eq!(page["total"], rows.len());
    let numbers = rows.iter().map(|row| row["number"].as_i64().unwrap());
    numbers.collect()
}

/// The chair and the bench are there already: the first one changes.
async fn tried(shop: &Shop, import: &Value) -> Value {
    let there = [
        "Chaise;CH-1;Mobilier;120,00;12/01/2026;Lumen",
        "Banc;BA-1;Mobilier;20;;Lumen",
    ];
    shop.send(import, false, csv(&there)).await;
    let run = shop.send(import, true, csv(&ROWS)).await;
    assert_eq!(counts(&run), [1, 1, 1, 1]);
    run
}

#[sqlx::test(migrations = false)]
async fn each_record_is_seen_as_it_will_be(pool: PgPool) {
    let (shop, import) = Shop::ready(&pool).await;
    let claire = &shop.claire;
    let run = tried(&shop, &import).await;

    let new = opened(claire, &run, 3).await;
    assert_eq!(
        (&new["state"], &new["name"], &new["record"]),
        (&json!("created"), &json!("Lampe Orme"), &Value::Null)
    );
    assert_eq!(of(&new, "extended.category")["after"], "lighting");
    assert_eq!(of(&new, "extended.category")["before"], Value::Null);
    let supplier = of(&new, "extended.supplier");
    assert_eq!(supplier["after"]["name"], "Lumen");
    let path = format!("{SUPPLIERS}/{}", supplier["after"]["id"].as_str().unwrap());
    assert_eq!(get(claire, &path).await["name"], "Lumen");
    // What the file does not say is there too, as the record would start.
    assert_eq!(of(&new, "extended.color")["column"], Value::Null);
    assert_eq!(of(&new, "extended.price")["column"], "Prix HT");
    // Nobody is in charge: neither the file nor the import says who is.
    assert_eq!(of(&new, "assigned_user_id")["after"], Value::Null);

    let chair = opened(claire, &run, 2).await;
    assert_eq!(
        (&chair["state"], &chair["changes"]),
        (&json!("updated"), &json!(2))
    );
    assert_eq!(chair["record"], shop.product("Chaise").await["id"]);
    let price = of(&chair, "extended.price");
    assert_eq!(price["changed"], true);
    assert_eq!(
        (price["before"].as_f64(), price["after"].as_f64()),
        (Some(120.0), Some(149.0))
    );
    let supplier = of(&chair, "extended.supplier");
    assert_eq!(
        (&supplier["before"]["name"], &supplier["after"]["name"]),
        (&json!("Lumen"), &json!("Atelier Nord"))
    );
    let category = of(&chair, "extended.category");
    assert_eq!(category["changed"], false);
    assert_eq!(category["before"], category["after"]);

    let bench = opened(claire, &run, 5).await;
    assert_eq!(
        (&bench["state"], &bench["changes"]),
        (&json!("unchanged"), &json!(0))
    );
    // A refused row has no record.
    let path = format!("{}/rows/4", preview(&run));
    assert_eq!(claire.get(&path).await.0, 404);
}

#[sqlx::test(migrations = false)]
async fn they_are_searched_by_row_word_and_change(pool: PgPool) {
    let (shop, import) = Shop::ready(&pool).await;
    let claire = &shop.claire;
    let run = tried(&shop, &import).await;
    for (query, expected) in [
        ("", vec![2, 3, 5]),
        ("state=created", vec![3]),
        ("state=updated", vec![2]),
        ("state=unchanged", vec![5]),
        ("search=3", vec![3]),
        ("search=%20LAMPE", vec![3]),
        ("search=mobilier", vec![2, 5]),
        // What the record will have, not only what the file says.
        ("search=meubles", vec![2, 5]),
        ("search=rien", vec![]),
        ("field=price", vec![2]),
        ("field=category", vec![]),
        ("state=created&search=chaise", vec![]),
    ] {
        assert_eq!(numbers(claire, &run, query).await, expected, "{query}");
    }
    let changes = get(claire, &format!("{}/changes", preview(&run))).await;
    let changes: Vec<_> = changes
        .as_array()
        .unwrap()
        .iter()
        .map(|one| (one["key"].as_str().unwrap(), one["rows"].as_i64().unwrap()))
        .collect();
    assert_eq!(changes, [("price", 1), ("supplier", 1)]);
}

#[sqlx::test(migrations = false)]
async fn looking_at_them_saves_nothing(pool: PgPool) {
    let (shop, import) = Shop::ready(&pool).await;
    let inside = inside(&pool, "Recette").await;
    let state = async || -> (i64, i64) {
        sqlx::query_as(
            "SELECT (SELECT count(*) FROM kernel.events), (SELECT count(*) FROM m_shop.product)",
        )
        .fetch_one(&inside)
        .await
        .unwrap()
    };
    shop.send(&import, false, csv(&ROWS[..1])).await;
    let before = state().await;
    let run = shop.send(&import, true, csv(&ROWS)).await;
    opened(&shop.claire, &run, 3).await;
    numbers(&shop.claire, &run, "search=lampe").await;
    assert_eq!(state().await, before);

    // Once they are imported, they are looked at where they are.
    let path = format!("{}/import", run_path(&run));
    let run = shop.claire.ok("POST", &path, Value::Null).await;
    let run = shop.followed(&run).await;
    let answer = shop.claire.get(&preview(&run)).await;
    assert_eq!(why(&answer), refusal(409, "-", "already_imported"));
    let kept: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM imports.rows WHERE after IS NOT NULL OR last_event IS NOT NULL",
    )
    .fetch_one(&inside)
    .await
    .unwrap();
    assert_eq!(kept, 0);
}

#[sqlx::test(migrations = false)]
async fn what_changed_since_the_trial_is_told_and_wins(pool: PgPool) {
    let (shop, import) = Shop::ready(&pool).await;
    let run = tried(&shop, &import).await;
    assert_eq!(run["changed_since"], 0);
    let chair = shop.product("Chaise").await;
    shop.change(&chair, "Chaise", json!({ "color": "Rouge" }))
        .await;
    let run = get(&shop.claire, &run_path(&run)).await;
    assert_eq!(run["changed_since"], 1);
    let row = opened(&shop.claire, &run, 2).await;
    assert_eq!(row["changed_since"], true);
    assert_eq!(opened(&shop.claire, &run, 5).await["changed_since"], false);
    let path = format!("{}/import", run_path(&run));
    let run = shop.claire.ok("POST", &path, Value::Null).await;
    shop.followed(&run).await;
    let chair = shop.product("Chaise").await;
    assert_eq!(chair["extended"]["color"], "Rouge");
    assert_eq!(chair["extended"]["price"].as_f64(), Some(149.0));
}

#[sqlx::test(migrations = false)]
async fn a_trial_starts_again_without_its_file(pool: PgPool) {
    let (shop, import) = Shop::ready(&pool).await;
    let claire = &shop.claire;
    let run = tried(&shop, &import).await;
    let file = get(claire, &format!("{}/file", run_path(&run))).await;
    assert_eq!(file["id"], run["id"]);
    let columns = file["reading"]["columns"].as_array().unwrap();
    assert_eq!(file["reading"]["rows"], 4);
    assert_eq!(columns[1]["examples"][0], "CH-1");
    assert_eq!(
        columns[2]["unknown"]["extended.category"],
        json!(["Mobilier", "Jardin"])
    );
    // The import knows the first one already.
    assert_eq!(
        columns[2]["proposed"]["words"],
        json!({ "Mobilier": "furniture" })
    );

    // « Jardin » is explained, and the prices are left out.
    let mut settings = catalogue();
    settings["version"] = import["version"].clone();
    settings["columns"][2]["words"]["Jardin"] = json!("lighting");
    settings["columns"][3]["field"] = Value::Null;
    let path = format!("{IMPORTS}/{}", id(&import));
    claire.ok("PUT", &path, settings.clone()).await;
    let again = format!("{}/again", run_path(&run));
    let started = claire.ok("POST", &again, Value::Null).await;
    assert_eq!(
        (&started["id"], &started["state"]),
        (&run["id"], &json!("running"))
    );
    let run = shop.followed(&started).await;
    assert_eq!(counts(&run), [2, 1, 1, 0]);
    let chair = opened(claire, &run, 2).await;
    assert_eq!(chair["changes"], 1);
    assert_eq!(of(&chair, "extended.price")["column"], Value::Null);
    let table = opened(claire, &run, 4).await;
    assert_eq!(of(&table, "extended.category")["after"], "lighting");

    // While it is tried, another settling starts it again: nothing stays of the first one.
    claire.ok("POST", &again, Value::Null).await;
    settings["version"] = get(claire, &path).await["version"].clone();
    settings["columns"][2]["words"]["Jardin"] = json!("furniture");
    claire.ok("PUT", &path, settings).await;
    let started = claire.ok("POST", &again, Value::Null).await;
    let run = shop.followed(&started).await;
    assert_eq!(counts(&run), [2, 1, 1, 0]);
    let table = opened(claire, &run, 4).await;
    assert_eq!(of(&table, "extended.category")["after"], "furniture");

    // Someone else has to send a file.
    open(claire).await;
    let allowed = ["imports.run", "m_shop:product.read", "m_shop:product.write"];
    let role = json!({ "name": "Vente", "permissions": allowed });
    let role = claire.ok("POST", "/roles", role).await["id"].clone();
    let hugo = join_as(claire, "hugo", &role).await;
    ended_batch(claire).await;
    let shown = get(&hugo, &run_path(&run)).await;
    let actions = shown["actions"].as_array().unwrap();
    assert!(actions.iter().all(|one| one["key"] != "again"));
    assert_eq!(hugo.send("POST", &again, Value::Null).await.0, 404);
    let file = format!("{}/file", run_path(&run));
    assert_eq!(hugo.get(&file).await.0, 404);

    let import = format!("{}/import", run_path(&run));
    claire.ok("POST", &import, Value::Null).await;
    let answer = claire.send("POST", &again, Value::Null).await;
    assert_eq!(why(&answer), refusal(409, "-", "already_imported"));
}

#[sqlx::test(migrations = false)]
async fn a_row_whose_person_was_forgotten_is_not_tried_again(pool: PgPool) {
    let (shop, import) = Shop::ready(&pool).await;
    let run = shop.send(&import, true, csv(&ROWS[..2])).await;
    assert_eq!(counts(&run), [2, 0, 0, 0]);
    let inside = inside(&pool, "Recette").await;
    // As when what the CRM has of someone is erased.
    sqlx::query(
        "UPDATE imports.rows SET cells = NULL, after = NULL, before = NULL WHERE number = 2",
    )
    .execute(&inside)
    .await
    .unwrap();
    assert_eq!(numbers(&shop.claire, &run, "").await, [2, 3]);
    for end in ["again", "import"] {
        let path = format!("{}/{end}", run_path(&run));
        let started = shop.claire.ok("POST", &path, Value::Null).await;
        let run = shop.followed(&started).await;
        assert_eq!(counts(&run), [1, 0, 0, 1], "{end}");
    }
    assert_eq!(shop.products().await.len(), 1);
}

#[sqlx::test(migrations = false)]
async fn nobody_sees_there_what_they_do_not_see_elsewhere(pool: PgPool) {
    let (shop, import) = Shop::ready(&pool).await;
    let claire = &shop.claire;
    open(claire).await;
    let write = "m_shop:product.write";
    let allowed = ["imports.run", "m_shop:product.read", write];
    let role = json!({ "name": "Vente", "permissions": allowed });
    let role = claire.ok("POST", "/roles", role).await["id"].clone();
    let own = json!({
        "name": "Terrain", "permissions": allowed,
        "scopes": { "m_shop:product.read": "own" },
    });
    let own = claire.ok("POST", "/roles", own).await["id"].clone();
    let hugo = join_as(claire, "hugo", &role).await;
    let ines = join_as(claire, "ines", &own).await;
    ended_batch(claire).await;
    let run = tried(&shop, &import).await;

    // He does not read the suppliers.
    let chair = opened(&hugo, &run, 2).await;
    let supplier = of(&chair, "extended.supplier");
    assert_eq!(
        (&supplier["hidden"], &supplier["before"], &supplier["after"]),
        (&json!(true), &Value::Null, &Value::Null)
    );
    assert!(!chair.to_string().contains("Atelier Nord"), "{chair}");

    // She only reads her own products: these ones are those of someone else.
    let chair = opened(&ines, &run, 2).await;
    assert_eq!(
        (&chair["name"], &chair["record"], &chair["fields"]),
        (&Value::Null, &Value::Null, &json!([]))
    );
    assert_eq!(numbers(&ines, &run, "search=meubles").await, [0i64; 0]);
}

#[sqlx::test(migrations = false)]
async fn a_program_reads_what_each_row_would_make(pool: PgPool) {
    let (shop, import) = Shop::ready(&pool).await;
    let run = tried(&shop, &import).await;
    let allowed = [
        "imports.run",
        "m_shop:product.read",
        "m_shop:product.write",
        "m_shop:supplier.read",
    ];
    let given = access(&shop.claire, "ERP", &allowed).await;
    let (program, _) = key(&shop.claire, "ERP", &given).await;
    let path = format!("{}/runs/{}/rows", address(&import), id(&run));
    let first = get(&program, &format!("{path}?limit=2")).await;
    let second = get(&program, &format!("{path}?limit=2&offset=2")).await;
    assert_eq!((&first["total"], &second["total"]), (&json!(4), &json!(4)));
    let rows = [&first, &second].map(|page| page["rows"].as_array().unwrap().clone());
    let rows = rows.concat();
    let states: Vec<_> = rows
        .iter()
        .map(|row| row["state"].as_str().unwrap())
        .collect();
    assert_eq!(states, ["updated", "created", "refused", "unchanged"]);
    let supplier = of(&rows[0], "extended.supplier");
    assert_eq!(supplier["after"]["name"], "Atelier Nord");
    assert!(supplier.get("labels").is_none(), "{supplier}");
    assert_eq!(rows[2]["fields"], json!([]));

    let done = shop.send(&import, false, csv(&ROWS[..1])).await;
    let path = format!("{}/runs/{}/rows", address(&import), id(&done));
    let answer = program.get(&path).await;
    assert_eq!(why(&answer), refusal(409, "-", "already_imported"));
}

#[sqlx::test(migrations = false)]
async fn a_large_file_is_looked_at_before_its_end(pool: PgPool) {
    let (shop, import) = Shop::ready(&pool).await;
    let claire = &shop.claire;
    let there: Vec<String> = (0..1000)
        .map(|n| format!("Produit {n};P-{n};;{n};;"))
        .collect();
    let rows: Vec<&str> = there.iter().map(String::as_str).collect();
    let run = sent(claire, &import, true, csv(&rows)).await;
    // One part, then another: nothing waits for the end.
    let mut cut = Duration::from_millis(300);
    while get(claire, &run_path(&run)).await["created"] == 0 {
        let _ = tokio::time::timeout(cut, shop.work.run_pending()).await;
        cut += Duration::from_millis(300);
    }
    let shown = get(claire, &run_path(&run)).await;
    assert_eq!(shown["state"], "running");
    let page = get(claire, &format!("{}?limit=50", preview(&run))).await;
    assert!(page["total"].as_i64().unwrap() < 1000, "{page}");
    assert!(!page["rows"].as_array().unwrap().is_empty());
    assert_eq!(opened(claire, &run, 2).await["name"], "Produit 0");

    // The part that was cut is the turn of nobody until the database has let it go.
    let end = async {
        while get(claire, &run_path(&run)).await["state"] == "running" {
            shop.work.run_pending().await.unwrap();
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(120), end)
        .await
        .unwrap();

    // With as many rows as a file can have.
    let inside = inside(&pool, "Recette").await;
    sqlx::query(
        "INSERT INTO imports.rows (run_id, number, cells, state, after, before, record_id, last_event)
         SELECT run_id, n, jsonb_set(cells, '{1}', to_jsonb('R-' || n)), 'updated', after,
             '{\"price\": 1}', gen_random_uuid(), 1
         FROM imports.rows, generate_series(1002, 100001) n WHERE number = 2",
    )
    .execute(&inside)
    .await
    .unwrap();
    let mut slowest = Duration::ZERO;
    for path in [
        run_path(&run),
        preview(&run),
        format!("{}?state=updated&offset=98950", preview(&run)),
        format!("{}?search=R-99999", preview(&run)),
        format!("{}?field=price", preview(&run)),
        format!("{}/changes", preview(&run)),
        format!("{}/rows/100001", preview(&run)),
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
    assert!(slowest < Duration::from_secs(5), "{slowest:?}");
}

#[sqlx::test(migrations = false)]
async fn what_someone_has_to_accept_is_told_as_such(pool: PgPool) {
    let shop = Shop::open(&pool).await;
    let claire = &shop.claire;
    let fields = schema_of(claire, "m_shop.product").await;
    let mut iban = field("iban", "IBAN", "text");
    iban["masked"] = json!(true);
    for mut one in [field("grade", "Qualité", "text"), iban] {
        one["needs_approval"] = json!(true);
        claire.ok("POST", &fields, one).await;
    }
    ended_batch(claire).await;
    let import = json!({
        "name": "Qualités", "object": PRODUCT, "sheet": null, "on_existing": "update",
        "version": null, "columns": [
            column("Nom", "name", json!({})),
            column("Référence", "extended.reference", json!({})),
            column("Couleur", "extended.color", json!({})),
            column("Qualité", "extended.grade", json!({})),
            column("IBAN", "extended.iban", json!({})),
        ],
    });
    let import = claire.ok("POST", IMPORTS, import).await;
    let chair = json!({ "name": "Chaise", "extended": { "reference": "CH-1" } });
    claire.ok("POST", PRODUCTS, chair).await;
    let file = "Nom;Référence;Couleur;Qualité;IBAN\n\
                Chaise;CH-1;Rouge;A;FR7630006000011234567890189\n\
                Table;TA-1;Bleu;B;\n";
    let run = shop.send(&import, true, file.into()).await;
    assert_eq!(counts(&run), [1, 1, 0, 0]);

    let chair = opened(claire, &run, 2).await;
    assert_eq!(chair["changes"], 3);
    let table = opened(claire, &run, 3).await;
    for (row, name, after, changed, waits) in [
        (&chair, "color", "Rouge", true, false),
        (&chair, "grade", "A", true, true),
        (&chair, "iban", "•••• 0189", true, true),
        (&table, "color", "Bleu", false, false),
        (&table, "grade", "B", false, true),
    ] {
        let told = of(row, &format!("extended.{name}"));
        assert_eq!(
            (&told["before"], &told["after"]),
            (&Value::Null, &json!(after)),
            "{told}"
        );
        assert_eq!(
            (&told["changed"], &told["needs_approval"]),
            (&json!(changed), &json!(waits)),
            "{told}"
        );
    }
    assert!(!chair.to_string().contains("FR76"), "{chair}");
    assert_eq!(numbers(claire, &run, "field=grade").await, [2]);

    // Nothing was asked of anyone, until it is imported.
    let waiting = async || {
        let all = get(claire, "/schemas/approvals").await;
        all["changes"].as_array().map_or(0, Vec::len)
    };
    assert_eq!(waiting().await, 0);
    let path = format!("{}/import", run_path(&run));
    let run = claire.ok("POST", &path, Value::Null).await;
    shop.followed(&run).await;
    let chair = shop.product("Chaise").await;
    assert_eq!(chair["extended"]["color"], "Rouge");
    assert_eq!(chair["extended"]["grade"], Value::Null);
}
