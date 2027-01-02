//! Files that fill masked fields, such as an IBAN: the records get the whole values, and nobody
//! reads them whole in an import, not even who sees them in the records: nothing would say it.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::api_keys::{key, profile as access};
use crate::backups::join_as;
use crate::batches::open;
use crate::common::Client;
use crate::imports::{
    IMPORTS, PRODUCT, PRODUCTS, Shop, address, catalogue, column, counts, download, off, row,
    run_path,
};
use crate::modules::{refusal, why};
use crate::objects::{field, id, schema_of};
use crate::removal::{ended_batch, get};

const FIRST: &str = "FR7630006000011234567890189";
/// It ends as the first one: both have the same mask.
const SECOND: &str = "DE89370400440532013000189";
const MASK: &str = "•••• 0189";

const PERMISSIONS: [&str; 3] = ["imports.run", "m_shop:product.read", "m_shop:product.write"];

fn csv(rows: &[&str]) -> Vec<u8> {
    format!("Désignation;Référence;Prix HT;IBAN\n{}\n", rows.join("\n")).into_bytes()
}

/// Everyone who can import, and whoever has the role that sees the values whole.
struct Team {
    shop: Shop,
    import: Value,
    iban: Value,
    hugo: Client,
    ines: Client,
}

impl Team {
    async fn ready(pool: &PgPool) -> Self {
        let (shop, _) = Shop::ready(pool).await;
        let claire = &shop.claire;
        open(claire).await;
        let role = async |name: &str| {
            let role = json!({ "name": name, "permissions": PERMISSIONS });
            claire.ok("POST", "/roles", role).await["id"].clone()
        };
        let (plain, trusted) = (role("Vente").await, role("Comptabilité").await);
        let mut iban = field("iban", "IBAN", "text");
        iban["masked"] = json!(true);
        iban["seen_by"] = json!([trusted]);
        let fields = schema_of(claire, "m_shop.product").await;
        let iban = claire.ok("POST", &fields, iban).await;
        let hugo = join_as(claire, "hugo", &plain).await;
        let ines = join_as(claire, "ines", &trusted).await;
        ended_batch(claire).await;
        let mut import = catalogue();
        import["name"] = json!("Coordonnées");
        import["columns"] = Self::columns("extended.iban");
        let import = claire.ok("POST", IMPORTS, import).await;
        Self {
            shop,
            import,
            iban,
            hugo,
            ines,
        }
    }

    fn columns(iban: &str) -> Value {
        json!([
            column("Désignation", "name", json!({})),
            column("Référence", "extended.reference", json!({})),
            column("Prix HT", "extended.price", json!({ "form": "comma" })),
            column("IBAN", iban, json!({})),
        ])
    }

    /// The whole value of a product, for an administrator.
    async fn whole(&self, name: &str) -> Value {
        let product = self.shop.product(name).await;
        assert_eq!(product["extended"]["iban"], MASK);
        let path = format!("/schemas/masked/{PRODUCT}/{}/reveal", id(&product));
        let asked = json!({ "field": self.iban["id"] });
        self.shop.claire.ok("POST", &path, asked).await["value"].clone()
    }

    async fn send(&self, trial: bool, rows: &[&str]) -> Value {
        self.shop.send(&self.import, trial, csv(rows)).await
    }
}

fn refusals(run: &Value) -> String {
    format!("{}/refusals", run_path(run))
}

fn cell<'a>(opened: &'a Value, name: &str) -> &'a Value {
    let mut columns = opened["columns"].as_array().unwrap().iter();
    columns.find(|one| one["name"] == name).unwrap()
}

fn assert_masked(told: &str) {
    let whole = [FIRST, SECOND].iter().any(|one| told.contains(&one[..10]));
    assert!(told.contains(MASK) && !whole, "{told}");
}

#[sqlx::test(migrations = false)]
async fn undoing_gives_a_masked_value_back(pool: PgPool) {
    let team = Team::ready(&pool).await;
    let chair = |iban: &str| format!("Chaise;CH-1;10;{iban}");
    let run = team.send(false, &[&chair(FIRST)]).await;
    assert_eq!(counts(&run), [1, 0, 0, 0]);
    assert_eq!(team.whole("Chaise").await, FIRST);

    // The same one changes nothing, and another one does, even when both look the same.
    let run = team.send(false, &[&chair(FIRST)]).await;
    assert_eq!(counts(&run), [0, 0, 1, 0]);
    let run = team.send(false, &[&chair("")]).await;
    assert_eq!(counts(&run), [0, 0, 1, 0]);
    let run = team.send(false, &[&chair(SECOND)]).await;
    assert_eq!(counts(&run), [0, 1, 0, 0]);
    assert_eq!(team.whole("Chaise").await, SECOND);

    // Whoever undoes it gives back a value that they do not see.
    let path = format!("{}/undo", run_path(&run));
    let undoing = team.hugo.ok("POST", &path, Value::Null).await;
    let undone = team.shop.followed(&undoing).await;
    assert_eq!(
        (&undone["restored"], &undone["left"]),
        (&json!(1), &json!([]))
    );
    assert!(!undone.to_string().contains("FR76"), "{undone}");
    assert_eq!(team.whole("Chaise").await, FIRST);
    let product = team.shop.product("Chaise").await;
    let history = format!("{PRODUCTS}/{}/history", id(&product));
    let history = get(&team.shop.claire, &history).await.to_string();
    assert!(!history.contains(&FIRST[..10]) && !history.contains(&SECOND[..10]));

    // What is told of a value is not a value.
    let run = team.send(false, &[&chair(MASK)]).await;
    let text = "IBAN : valeur masquée, à remplacer par la valeur entière";
    assert_eq!(team.shop.refused(&run).await, [row(2, &[text])]);
    assert_eq!(team.whole("Chaise").await, FIRST);
}

#[sqlx::test(migrations = false)]
async fn a_refused_row_tells_no_more_than_the_record(pool: PgPool) {
    let team = Team::ready(&pool).await;
    let (shop, claire, hugo) = (&team.shop, &team.shop.claire, &team.hugo);
    let rows = [
        format!("Chaise;CH-1;abc;{FIRST}"),
        format!("Table;TA-1;abc;{SECOND}"),
    ];
    let run = team.send(false, &[&rows[0], &rows[1]]).await;
    assert_eq!(counts(&run), [0, 0, 0, 2]);
    let at = |number: i32| format!("{}/rows/{number}", refusals(&run));

    let api = format!("{}/runs/{}/refusals", address(&team.import), id(&run));
    for path in [refusals(&run), at(2), api] {
        let told = get(hugo, &path).await.to_string();
        assert_masked(&told);
        // Neither an administrator, nor whoever has the role that sees it.
        for client in [claire, &team.ines] {
            assert_masked(&get(client, &path).await.to_string());
        }
    }
    // Neither what is shown to settle the import.
    let read = format!(
        "{IMPORTS}/read?object={PRODUCT}&import={}",
        id(&team.import)
    );
    for client in [hugo, claire] {
        let (_, shown) = client.upload(&read, csv(&[&rows[0]])).await;
        assert_eq!(shown["columns"][3]["examples"], json!([MASK]));
    }
    // Searching tells nothing either.
    for client in [hugo, claire] {
        let path = format!("{}?search={}", refusals(&run), &FIRST[..12]);
        assert_eq!(get(client, &path).await["total"], 0);
    }
    let opened = get(hugo, &at(2)).await;
    let iban = cell(&opened, "IBAN");
    assert_eq!(
        (&iban["masked"], &iban["hidden"]),
        (&json!(true), &json!(false))
    );
    assert_eq!(cell(&get(claire, &at(2)).await, "IBAN")["masked"], true);

    // The file never puts a mask in a record: its rows wait for the whole value.
    let file = download(hugo, &format!("/api{}/file", refusals(&run))).await;
    let checked = shop.send(&team.import, true, file).await;
    assert_eq!(counts(&checked), [0, 0, 0, 2]);
    let (_, texts) = &shop.refused(&checked).await[0];
    assert!(
        texts.iter().any(|text| text.contains("valeur masquée")),
        "{texts:?}"
    );

    // What they do not see of the row stays, sent back as it was told or not at all.
    for (number, cells) in [
        (2, json!({ "Prix HT": "10", "IBAN": MASK })),
        (3, json!({ "Prix HT": "20" })),
    ] {
        let settled = hugo.ok("PUT", &at(number), json!({ "cells": cells })).await;
        assert_eq!(settled["entered"], true, "{settled}");
    }
    assert_eq!(team.whole("Chaise").await, FIRST);
    assert_eq!(team.whole("Table").await, SECOND);
}

#[sqlx::test(migrations = false)]
async fn a_masked_column_does_not_go_where_it_would_show(pool: PgPool) {
    let team = Team::ready(&pool).await;
    let (claire, hugo) = (&team.shop.claire, &team.hugo);
    let run = team
        .send(false, &[&format!("Chaise;CH-1;abc;{FIRST}")])
        .await;
    let path = format!("{IMPORTS}/{}", id(&team.import));
    let mut import = catalogue();
    import["name"] = json!("Coordonnées");
    import["version"] = team.import["version"].clone();
    import["columns"] = Team::columns("extended.color");
    hugo.ok("PUT", &path, import).await;

    let refused = "masked_column_moved";
    let at = format!("{}/rows/2", refusals(&run));
    let opened = get(hugo, &at).await;
    assert_eq!(off(&opened, "correct")["reason"], refused);
    assert_eq!(cell(&opened, "IBAN")["text"], MASK);
    let cells = json!({ "cells": { "Prix HT": "10" } });
    let answer = hugo.send("PUT", &at, cells.clone()).await;
    assert_eq!(why(&answer), refusal(409, "-", refused));
    let retry = format!("{}/retry", refusals(&run));
    let answer = hugo
        .send("POST", &retry, json!({ "confirmed": false }))
        .await;
    assert_eq!(why(&answer), refusal(409, "-", refused));

    // Whoever sent the file decides: they know what it has.
    assert_eq!(claire.ok("PUT", &at, cells).await["entered"], true);
    let chair = team.shop.product("Chaise").await;
    assert_eq!(chair["extended"]["color"], FIRST);
}

#[sqlx::test(migrations = false)]
async fn a_key_reads_no_more_than_its_owner(pool: PgPool) {
    let team = Team::ready(&pool).await;
    let run = team
        .send(false, &[&format!("Chaise;CH-1;abc;{FIRST}")])
        .await;
    let path = format!("{}/runs/{}/refusals", address(&team.import), id(&run));
    let claire = &team.shop.claire;
    let given = access(claire, "ERP", &PERMISSIONS).await;
    let (program, _) = key(claire, "ERP", &given).await;
    let told = get(&program, &path).await.to_string();
    assert!(told.contains(MASK) && !told.contains(FIRST), "{told}");
}

#[sqlx::test(migrations = false)]
async fn the_preview_says_whether_a_masked_value_changes(pool: PgPool) {
    let team = Team::ready(&pool).await;
    let chair = |iban: &str| format!("Chaise;CH-1;10;{iban}");
    team.send(false, &[&chair(FIRST)]).await;
    let new = format!("Table;TA-1;20;{SECOND}");
    for (iban, changes) in [(FIRST, 0), (SECOND, 1)] {
        let run = team.send(true, &[&chair(iban), &new]).await;
        let all = format!("{}/preview", run_path(&run));
        let opened = format!("{all}/rows/2");
        let api = format!("{}/runs/{}/rows", address(&team.import), id(&run));
        for client in [&team.shop.claire, &team.hugo, &team.ines] {
            let row = get(client, &opened).await;
            assert_eq!(row["changes"], changes, "{row}");
            let fields = row["fields"].as_array().unwrap();
            let iban = fields.iter().find(|one| one["field"] == "extended.iban");
            let iban = iban.unwrap();
            // Both end alike: what is told still says that it is another one.
            assert_eq!(iban["before"] != iban["after"], changes == 1, "{iban}");
            assert_eq!(iban["changed"], changes == 1);
            assert_masked(&row.to_string());
            assert_masked(&get(client, &api).await.to_string());
            assert_masked(&get(client, &format!("{all}/rows/3")).await.to_string());
            for word in [&FIRST[..12], &SECOND[..12]] {
                let found = get(client, &format!("{all}?search={word}")).await;
                assert_eq!(found["total"], 0);
            }
        }
        // Not even in the base.
        let inside = crate::common::inside(&pool, "Recette").await;
        let kept: String = sqlx::query_scalar(
            "SELECT string_agg(concat(after, before), '') FROM imports.rows WHERE after IS NOT NULL",
        )
        .fetch_one(&inside)
        .await
        .unwrap();
        assert_masked(&kept);
    }
}
