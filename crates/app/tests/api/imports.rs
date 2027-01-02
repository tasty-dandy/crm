//! Files of spreadsheets that fill the objects of a tenant, without any script.

use std::io::Cursor;

use axum::http::StatusCode;
use calamine::{Reader, Xlsx};
use crm_kernel::events::Dispatcher;
use rust_xlsxwriter::{Formula, Workbook};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::api_keys::{key, profile as access};
use crate::backups::join_as;
use crate::batches::{norelia, open};
use crate::common::{Client, app, client, db_of, inside, registry};
use crate::copies::Company;
use crate::modules::{MODULES, module, refusal, why};
use crate::objects::{add as add_object, field, id, object, schema_of};
use crate::removal::{ended_batch, get};
use crate::workflow_actions::{button, step};

pub const IMPORTS: &str = "/imports";
pub const PRODUCT: &str = "m_shop:product";
pub const PRODUCTS: &str = "/records/shop/product";
pub const SUPPLIERS: &str = "/records/shop/supplier";
const TITLES: &str = "Désignation;Référence;Famille;Prix HT;En vente depuis;Fournisseur";

/// A copy whose objects are settled, and where records can be written.
pub struct Shop {
    pub norelia: Company,
    pub claire: Client,
    pub work: Dispatcher,
}

fn rule(key: &str, name: &str, field: &str) -> Value {
    json!({ "key": key, "labels": { "fr": name }, "fields": [field], "loose": true })
}

pub fn column(name: &str, field: &str, more: Value) -> Value {
    let mut column = json!({ "name": name, "field": field });
    (column.as_object_mut().unwrap()).extend(more.as_object().unwrap().clone());
    column
}

/// The import of the products of the catalogue.
pub fn catalogue() -> Value {
    json!({
        "name": "Produits du catalogue", "object": PRODUCT, "sheet": null,
        "on_existing": "update", "version": null,
        "columns": [
            column("Désignation", "name", json!({})),
            column("Référence", "extended.reference", json!({})),
            column("Famille", "extended.category", json!({ "words": { "Mobilier": "furniture" } })),
            column("Prix HT", "extended.price", json!({ "form": "comma" })),
            column("En vente depuis", "extended.since", json!({ "form": "day_month_year" })),
            column("Fournisseur", "extended.supplier", json!({ "by": "name" })),
        ],
    })
}

pub fn csv(rows: &[&str]) -> Vec<u8> {
    format!("{TITLES}\n{}\n", rows.join("\n")).into_bytes()
}

impl Shop {
    /// The products have a reference, a list, a price, a day and a supplier.
    pub async fn open(pool: &PgPool) -> Self {
        let registry = registry();
        let db = db_of(pool, &registry).await;
        let norelia = norelia(&db).await;
        let copy = norelia.copy(norelia.input("Recette")).await;
        let claire = norelia.within(&copy);
        open(&claire).await;
        let shop = module("shop", "Boutique", &[]);
        claire.ok("POST", MODULES, shop).await;
        let supplier = object("supplier", "Fournisseur", "Fournisseurs");
        add_object(&claire, "shop", supplier).await;
        add_object(&claire, "shop", object("product", "Produit", "Produits")).await;
        let fields = schema_of(&claire, "m_shop.product").await;
        let mut category = field("category", "Catégorie", "list");
        category["new_list"] = json!({ "labels": { "fr": "Catégories" }, "tree": false });
        let mut supplier = field("supplier", "Fournisseur", "link");
        supplier["target"] = json!("m_shop.supplier");
        let mut price = field("price", "Prix HT", "number");
        price["minimum"] = json!(0);
        for one in [
            field("reference", "Référence", "text"),
            category,
            price,
            field("since", "En vente depuis", "date"),
            field("color", "Couleur", "text"),
            supplier,
        ] {
            claire.ok("POST", &fields, one).await;
        }
        let lists = get(&claire, "/schemas/lists").await;
        let mut lists = lists.as_array().unwrap().iter();
        let list = lists.find(|list| list["labels"]["fr"] == "Catégories");
        let values = list.unwrap()["key"].as_str().unwrap();
        let values = format!("/schemas/lists/{values}/values");
        for (key, name) in [("furniture", "Meubles"), ("lighting", "Luminaires")] {
            let value = json!({ "key": key, "labels": { "fr": name }, "parent_id": null });
            claire.ok("POST", &values, value).await;
        }
        let shop = Self {
            norelia,
            claire,
            work: registry.dispatcher(db),
        };
        let reference = rule("reference", "Même référence", "extended.reference");
        shop.rule(reference).await;
        shop
    }

    pub async fn rule(&self, rule: Value) -> Value {
        let path = "/schemas/tables/m_shop.product/duplicate_rules";
        self.claire.ok("POST", path, rule).await
    }

    /// Once all is settled, with two suppliers and the import.
    pub async fn ready(pool: &PgPool) -> (Self, Value) {
        let shop = Self::open(pool).await;
        ended_batch(&shop.claire).await;
        for name in ["Atelier Nord", "Lumen"] {
            shop.claire
                .ok("POST", SUPPLIERS, json!({ "name": name }))
                .await;
        }
        let import = shop.claire.ok("POST", IMPORTS, catalogue()).await;
        (shop, import)
    }

    /// Sends a file, waits for its end, and gives what became of it.
    pub async fn send(&self, import: &Value, trial: bool, file: Vec<u8>) -> Value {
        let run = sent(&self.claire, import, trial, file).await;
        self.followed(&run).await
    }

    pub async fn followed(&self, run: &Value) -> Value {
        self.work.run_pending().await.unwrap();
        let run = get(&self.claire, &run_path(run)).await;
        assert!(
            run["state"] != "running" && run["state"] != "undoing" && run["retrying"] != true,
            "{run}"
        );
        run
    }

    pub async fn undo(&self, run: &Value) -> Value {
        let path = format!("{}/undo", run_path(run));
        let run = self.claire.ok("POST", &path, Value::Null).await;
        self.followed(&run).await
    }

    pub async fn products(&self) -> Vec<Value> {
        let page = get(&self.claire, &format!("{PRODUCTS}?sort=name")).await;
        page["items"].as_array().unwrap().clone()
    }

    pub async fn product(&self, name: &str) -> Value {
        let products = self.products().await;
        let mut products = products.into_iter();
        let found = products.find(|one| one["name"] == name);
        found.unwrap_or_else(|| panic!("no {name}"))
    }

    pub async fn change(&self, product: &Value, name: &str, extended: Value) -> Value {
        let path = format!("{PRODUCTS}/{}", id(product));
        let mut fields = product["extended"].clone();
        (fields.as_object_mut().unwrap()).extend(extended.as_object().unwrap().clone());
        let input = json!({ "version": product["version"],
                            "record": { "name": name, "extended": fields } });
        self.claire.ok("PUT", &path, input).await
    }

    /// Why each row was refused: its number, and its sentences.
    pub async fn refused(&self, run: &Value) -> Vec<(i64, Vec<String>)> {
        let path = format!("{}/refusals", run_path(run));
        let page = get(&self.claire, &path).await;
        let rows = page["rows"].as_array().unwrap().iter();
        let texts = |row: &Value| {
            let problems = row["problems"].as_array().unwrap().iter();
            let texts = problems.map(|one| one["text"].as_str().unwrap().to_owned());
            texts.collect()
        };
        rows.map(|row| (row["number"].as_i64().unwrap(), texts(row)))
            .collect()
    }
}

pub fn run_path(run: &Value) -> String {
    format!("{IMPORTS}/runs/{}", id(run))
}

pub fn address(import: &Value) -> String {
    format!("/v1/imports/{}", import["key"].as_str().unwrap())
}

pub async fn sent(client: &Client, import: &Value, trial: bool, file: Vec<u8>) -> Value {
    let path = format!("{}?trial={trial}&file=catalogue.csv", address(import));
    let (status, run) = client.upload(&path, file).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{run}");
    run
}

/// Made, changed, as they were, refused.
pub fn counts(run: &Value) -> [i64; 4] {
    ["created", "updated", "unchanged", "refused"].map(|key| run[key].as_i64().unwrap())
}

pub fn off<'a>(run: &'a Value, key: &str) -> &'a Value {
    let mut actions = run["actions"].as_array().unwrap().iter();
    let action = actions.find(|action| action["key"] == key);
    &action.unwrap_or_else(|| panic!("no {key} in {run}"))["off"]
}

pub fn row(number: i64, texts: &[&str]) -> (i64, Vec<String>) {
    (number, texts.iter().map(|&text| text.to_owned()).collect())
}

/// A file of Excel with these sheets.
fn book(sheets: &[(&str, &[&[&str]])]) -> Vec<u8> {
    let mut book = Workbook::new();
    for (name, rows) in sheets {
        let sheet = book.add_worksheet();
        sheet.set_name(*name).unwrap();
        for (row, cells) in (0..).zip(*rows) {
            for (column, cell) in (0..).zip(*cells) {
                sheet.write_string(row, column, *cell).unwrap();
            }
        }
    }
    book.save_to_buffer().unwrap()
}

#[sqlx::test(migrations = false)]
async fn a_file_shows_its_columns_and_where_they_could_go(pool: PgPool) {
    let (shop, import) = Shop::ready(&pool).await;
    let claire = &shop.claire;
    let objects = get(claire, "/imports/objects").await;
    let mut objects = objects.as_array().unwrap().clone();
    objects.sort_by_key(|one| one["name"].to_string());
    let names: Vec<_> = objects.iter().map(|one| &one["name"]).collect();
    // Neither the accounts nor the contacts.
    assert_eq!(names, [PRODUCT, "m_shop:supplier"]);
    let product = &objects[0];
    assert_eq!(product["rules"][0]["labels"]["fr"], "Même référence");
    assert_eq!(product["rules"][0]["fields"], json!(["extended.reference"]));
    assert_eq!(objects[1]["rules"], json!([]));
    let fields = product["fields"].as_array().unwrap().iter();
    let of = |name: &str| fields.clone().find(|one| one["field"] == name).unwrap();
    assert_eq!(of("name")["required"], true);
    assert_eq!(
        of("extended.category")["values"][0]["labels"]["fr"],
        "Meubles"
    );
    assert_eq!(of("extended.supplier")["by"][0]["key"], "name");

    let file = "Nom;référence;Catégorie;Prix HT;En vente depuis;Remarque\n\
                Chaise;CH-1;Meubles;1 249,90;31/01/2026;neuve\n\
                Lampe;LA-1;Éclairage;15;01/02/2026;\n";
    let read = format!("/imports/read?object={PRODUCT}");
    let (status, shown) = claire.upload(&read, file.into()).await;
    assert_eq!(status, 200, "{shown}");
    assert_eq!(shown["rows"], 2);
    let columns = shown["columns"].as_array().unwrap();
    let proposed: Vec<_> = columns
        .iter()
        .map(|one| &one["proposed"]["field"])
        .collect();
    let expected = [
        json!("name"),
        json!("extended.reference"),
        json!("extended.category"),
        json!("extended.price"),
        json!("extended.since"),
        Value::Null,
    ];
    assert_eq!(proposed, expected.iter().collect::<Vec<_>>());
    assert_eq!(columns[0]["examples"], json!(["Chaise", "Lampe"]));
    assert_eq!(
        columns[2]["unknown"]["extended.category"],
        json!(["Éclairage"])
    );
    assert_eq!(columns[3]["proposed"]["form"], "comma");
    assert_eq!(columns[4]["proposed"]["form"], "day_month_year");

    // For an import that is there, its columns keep their place, and nothing new is settled.
    let read = format!("{read}&import={}", id(&import));
    let file = "Désignation;Famille;Prix HT;Couleur\nChaise;Mobilier;3;Rouge\n";
    let (_, shown) = claire.upload(&read, file.into()).await;
    let columns = shown["columns"].as_array().unwrap();
    assert_eq!(
        columns[1]["proposed"]["words"],
        json!({ "Mobilier": "furniture" })
    );
    let known: Vec<_> = columns
        .iter()
        .map(|one| one["known"].as_bool().unwrap())
        .collect();
    assert_eq!(known, [true, true, true, false]);
    assert_eq!(columns[3]["proposed"]["field"], Value::Null);
}

#[sqlx::test(migrations = false)]
async fn what_could_not_work_is_not_saved(pool: PgPool) {
    let shop = Shop::open(&pool).await;
    let fields = schema_of(&shop.claire, "m_shop.product").await;
    let mut brand = field("brand", "Marque", "text");
    brand["required"] = json!(true);
    shop.claire.ok("POST", &fields, brand).await;
    ended_batch(&shop.claire).await;
    let claire = &shop.claire;
    let refused = async |input: &Value| claire.send("POST", IMPORTS, input.clone()).await;

    let (status, answer) = refused(&catalogue()).await;
    assert_eq!(status, 409);
    assert_eq!(answer["error"]["reason"], "required_without_column");
    assert_eq!(answer["error"]["fields"][0]["fr"], "Marque");
    assert_eq!(answer["error"]["fields"].as_array().unwrap().len(), 1);

    let with = |rank: usize, one: Value| {
        let mut input = catalogue();
        let columns = input["columns"].as_array_mut().unwrap();
        columns.push(column("Marque", "extended.brand", json!({})));
        columns[rank] = one;
        input
    };
    let brand = column("Marque", "extended.brand", json!({}));
    for (rank, wrong, reason) in [
        (
            2,
            column(
                "Famille",
                "extended.category",
                json!({ "words": { "Jardin": "garden" } }),
            ),
            "word_without_value",
        ),
        (
            5,
            column("Fournisseur", "extended.supplier", json!({})),
            "found_by_nothing",
        ),
        (
            5,
            column("Code", "extended.reference", json!({})),
            "field_twice",
        ),
        (5, column("Code", "extended.nope", json!({})), "fields_gone"),
        (
            1,
            column("DÉSIGNATION", "extended.reference", json!({})),
            "column_twice",
        ),
        (
            6,
            column("Marque", "extended.brand", json!({ "clear": true })),
            "never_emptied",
        ),
    ] {
        let answer = refused(&with(rank, wrong)).await;
        assert_eq!(answer.1["error"]["reason"], reason, "{}", answer.1);
        assert_eq!(answer.1["error"]["field"], format!("columns[{rank}]"));
    }
    // Accounts and contacts are not filled this way.
    let mut account = with(6, brand.clone());
    account["object"] = json!("account");
    let answer = refused(&account).await;
    assert_eq!(why(&answer), refusal(422, "object", "object_not_filled"));

    let made = claire.ok("POST", IMPORTS, with(6, brand.clone())).await;
    assert_eq!(made["key"], "produits-du-catalogue");
    let answer = refused(&with(6, brand)).await;
    assert_eq!(why(&answer), refusal(409, "name", "import_exists"));
}

#[sqlx::test(migrations = false)]
async fn a_trial_tells_all_and_saves_nothing_then_the_good_rows_enter(pool: PgPool) {
    let (shop, import) = Shop::ready(&pool).await;
    let claire = &shop.claire;
    let chair = json!({ "name": "Chaise", "extended": { "reference": "CH-1", "price": 10,
                        "color": "red" } });
    let chair = claire.ok("POST", PRODUCTS, chair).await;
    let file = csv(&[
        "Chaise Oslo;ch-1;Mobilier;12,50;31/01/2026;Atelier Nord",
        "Lampe;LA-1;Luminaires;1 249,90;;Lumen",
        "Table;;Jardin;abc;31/02/2026;Personne",
        "Lampe bis;LA-1;;;;",
        ";BU-1;;;;",
        "Buffet;BU-2;;-4;;",
    ]);
    let trial = shop.send(&import, true, file).await;
    assert_eq!(trial["state"], "done", "{trial}");
    assert_eq!(counts(&trial), [1, 1, 0, 4]);
    let refused = [
        row(
            4,
            &[
                "Famille : « Jardin » n'est pas dans la liste",
                "Prix HT : « abc » n'est pas un nombre",
                "En vente depuis : « 31/02/2026 » n'est pas une date",
                "Fournisseur : aucune fiche trouvée pour « Personne »",
            ],
        ),
        row(5, &["Même fiche que la ligne 3 du fichier"]),
        row(6, &["Désignation : à remplir"]),
        row(7, &["Prix HT : au moins 0"]),
    ];
    assert_eq!(shop.refused(&trial).await, refused);
    // Nothing was saved, not even a trace.
    assert_eq!(shop.products().await, std::slice::from_ref(&chair));
    let history = format!("{PRODUCTS}/{}/history", id(&chair));
    assert_eq!(get(claire, &history).await.as_array().unwrap().len(), 1);
    assert_eq!(
        get(claire, IMPORTS).await["imports"][0]["last"],
        Value::Null
    );

    assert_eq!(*off(&trial, "import"), Value::Null);
    let path = format!("{}/import", run_path(&trial));
    let run = claire.ok("POST", &path, Value::Null).await;
    let run = shop.followed(&run).await;
    assert_eq!(
        (run["trial"].clone(), counts(&run)),
        (json!(false), [1, 1, 0, 4])
    );
    assert_eq!(shop.refused(&run).await, refused);
    let products = shop.products().await;
    assert_eq!(products.len(), 2);
    let oslo = shop.product("Chaise Oslo").await;
    assert_eq!(oslo["id"], chair["id"]);
    let fields = &oslo["extended"];
    assert_eq!(fields["category"], "furniture");
    assert_eq!(fields["price"], 12.5);
    assert_eq!(fields["since"], "2026-01-31");
    // A field without a column is never changed.
    assert_eq!(fields["color"], "red");
    let lamp = shop.product("Lampe").await;
    assert_eq!(lamp["extended"]["price"], 1249.9);
    // Nothing is imported twice.
    let again = claire.send("POST", &path, Value::Null).await;
    assert_eq!(why(&again), refusal(409, "-", "already_imported"));
}

#[sqlx::test(migrations = false)]
async fn what_the_company_refuses_is_refused_to_a_file_too(pool: PgPool) {
    let shop = Shop::open(&pool).await;
    let claire = &shop.claire;
    let red = json!({ "labels": { "fr": "Est rouge" }, "object": PRODUCT, "definition": {
        "matching": "all", "conditions": [
            { "type": "field", "field": "extended.color", "is": "is", "value": "red" }] } });
    let red = claire.ok("POST", "/guards", red).await;
    let red = red["key"].as_str().unwrap();
    for (name, action) in [("ne change plus", "edit"), ("ne s'archive pas", "archive")] {
        let rule = crate::refusals::rule(PRODUCT, name, action, red);
        claire.ok("POST", "/refusals/rules", rule).await;
    }
    ended_batch(claire).await;
    let import = json!({
        "name": "Couleurs", "object": PRODUCT, "sheet": null, "on_existing": "update",
        "version": null, "columns": [
            column("Nom", "name", json!({})),
            column("Référence", "extended.reference", json!({})),
            column("Couleur", "extended.color", json!({})),
        ],
    });
    let import = claire.ok("POST", IMPORTS, import).await;
    for (reference, color) in [("CH-1", "red"), ("TA-1", "blue")] {
        let product = json!({ "name": "Avant", "extended": {
            "reference": reference, "color": color } });
        claire.ok("POST", PRODUCTS, product).await;
    }
    let file = "Nom;Référence;Couleur\nChaise;CH-1;blue\nTable;TA-1;green\nLampe;LA-1;red";
    for trial in [true, false] {
        let run = shop.send(&import, trial, file.into()).await;
        assert_eq!(counts(&run), [1, 1, 0, 1], "{run}");
        let refused = [row(2, &["Non : ne change plus"])];
        assert_eq!(shop.refused(&run).await, refused);
        if !trial {
            // The lamp is red: the company does not let it be archived either.
            let undone = shop.undo(&run).await;
            assert_eq!(
                [&undone["archived"], &undone["restored"], &undone["kept"]],
                [0, 1, 1]
            );
        }
    }
}

#[sqlx::test(migrations = false)]
async fn what_someone_has_to_accept_waits_after_a_file_too(pool: PgPool) {
    let shop = Shop::open(&pool).await;
    let claire = &shop.claire;
    let all = schema_of(claire, "m_shop.product").await;
    let schema = get(claire, all.trim_end_matches("/fields")).await;
    let mut fields = schema["fields"].as_array().unwrap().iter();
    let color = fields.find(|one| one["key"] == "color").unwrap();
    let path = format!("{all}/{}", id(color));
    let color = json!({ "labels": { "fr": "Couleur" }, "type": "text", "multiple": false,
                        "required": false, "position": 0, "needs_approval": true });
    claire.ok("PUT", &path, color).await;
    ended_batch(claire).await;
    let import = json!({
        "name": "Couleurs", "object": PRODUCT, "sheet": null, "on_existing": "update",
        "version": null, "columns": [
            column("Nom", "name", json!({})),
            column("Référence", "extended.reference", json!({})),
            column("Couleur", "extended.color", json!({})),
        ],
    });
    let import = claire.ok("POST", IMPORTS, import).await;
    let chair = json!({ "name": "Chaise", "extended": { "reference": "CH-1" } });
    let chair = claire.ok("POST", PRODUCTS, chair).await;

    let asked = format!("/schemas/approvals/records/{PRODUCT}/{}", id(&chair));
    let waiting = async || {
        let all = get(claire, &asked).await;
        let color = shop.product("Chaise").await["extended"]["color"].clone();
        (all["waiting"].as_array().unwrap().len(), color)
    };
    let file = || "Nom;Référence;Couleur\nChaise;CH-1;red".into();
    let trial = shop.send(&import, true, file()).await;
    assert_eq!(counts(&trial), [0, 1, 0, 0], "{trial}");
    assert_eq!(waiting().await, (0, Value::Null));
    let run = shop.send(&import, false, file()).await;
    assert_eq!(counts(&run), [0, 1, 0, 0], "{run}");
    assert_eq!(waiting().await, (1, Value::Null));
    // Nobody can accept it once the import is undone.
    let undone = shop.undo(&run).await;
    assert_eq!(
        (&undone["restored"], &undone["kept"]),
        (&json!(1), &json!(0))
    );
    assert_eq!(waiting().await, (0, Value::Null));
}

#[sqlx::test(migrations = false)]
async fn an_empty_cell_leaves_the_value_unless_it_is_asked_otherwise(pool: PgPool) {
    let (shop, import) = Shop::ready(&pool).await;
    let claire = &shop.claire;
    shop.send(
        &import,
        false,
        csv(&["Chaise;CH-1;Meubles;10;31/01/2026;Lumen"]),
    )
    .await;
    let run = shop.send(&import, false, csv(&["Chaise;CH-1;;;;"])).await;
    assert_eq!(counts(&run), [0, 0, 1, 0]);
    let chair = shop.product("Chaise").await;
    assert_eq!(chair["extended"]["price"], 10);

    let mut settings = catalogue();
    settings["version"] = json!(1);
    settings["columns"][3]["clear"] = json!(true);
    let path = format!("{IMPORTS}/{}", id(&import));
    let saved = claire.ok("PUT", &path, settings.clone()).await;
    assert_eq!(saved["version"], 2);
    let late = claire.send("PUT", &path, settings).await;
    assert_eq!(why(&late), refusal(409, "-", "import_changed"));
    let run = shop.send(&import, false, csv(&["Chaise;CH-1;;;;"])).await;
    assert_eq!(counts(&run), [0, 1, 0, 0]);
    let fields = &shop.product("Chaise").await["extended"];
    assert_eq!(fields["price"], Value::Null);
    assert_eq!(fields["category"], "furniture");
}

#[sqlx::test(migrations = false)]
async fn the_rules_of_the_object_say_which_record_it_is(pool: PgPool) {
    let shop = Shop::open(&pool).await;
    shop.rule(rule("name", "Même nom", "name")).await;
    ended_batch(&shop.claire).await;
    let claire = &shop.claire;
    let mut kept = catalogue();
    kept["on_existing"] = json!("keep");
    let import = claire.ok("POST", IMPORTS, kept).await;
    for (name, reference) in [("Chaise", "CH-1"), ("Table", "TA-1"), ("Vieux", "VI-1")] {
        let one = json!({ "name": name, "extended": { "reference": reference } });
        claire.ok("POST", PRODUCTS, one).await;
    }
    let old = format!("{PRODUCTS}/{}/archive", id(&shop.product("Vieux").await));
    claire.ok("POST", &old, Value::Null).await;

    let file = csv(&[
        "Autre nom;CH-1;;;;",
        "Chaise;TA-1;;;;",
        "Nouveau;VI-1;;;;",
        "Lampe;LA-1;;;;",
    ]);
    let run = shop.send(&import, false, file).await;
    // « Chaise » is not touched, and nothing is made twice.
    assert_eq!(counts(&run), [1, 0, 1, 2]);
    let refused = shop.refused(&run).await;
    assert_eq!(refused[0].0, 3);
    let both = &refused[0].1[0];
    assert!(
        both.starts_with("Correspond à deux fiches différentes"),
        "{both}"
    );
    for name in ["Même référence", "Même nom", "Chaise", "Table"] {
        assert!(both.contains(name), "{both}");
    }
    assert_eq!(refused[1], row(4, &["La fiche « Vieux » est archivée"]));
    assert_eq!(shop.products().await.len(), 3);
}

#[sqlx::test(migrations = false)]
async fn the_refused_rows_are_corrected_in_their_file(pool: PgPool) {
    let (shop, import) = Shop::ready(&pool).await;
    let claire = &shop.claire;
    let file = csv(&["=1+1;CH-1;Jardin;10;;", "Lampe;LA-1;;;;"]);
    let run = shop.send(&import, false, file).await;
    assert_eq!(counts(&run), [1, 0, 0, 1]);
    assert_eq!(*off(&run, "download"), Value::Null);
    let path = format!("/api{}/refusals/file", run_path(&run));
    let refused = download(claire, &path).await;
    let mut book = Xlsx::new(Cursor::new(refused.clone())).unwrap();
    let sheet = book.worksheet_range_at(0).unwrap().unwrap();
    let rows: Vec<Vec<String>> = sheet
        .rows()
        .map(|row| row.iter().map(ToString::to_string).collect())
        .collect();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0][6], "Raison");
    // A text, and not a formula.
    assert_eq!(rows[1][0], "=1+1");
    assert_eq!(rows[1][6], "Famille : « Jardin » n'est pas dans la liste");

    // The file comes back with the word settled: the column of the reasons says nothing.
    let mut settings = catalogue();
    settings["version"] = json!(1);
    settings["columns"][2]["words"] = json!({ "Mobilier": "furniture", "Jardin": "furniture" });
    claire
        .ok("PUT", &format!("{IMPORTS}/{}", id(&import)), settings)
        .await;
    let run = shop.send(&import, false, refused).await;
    assert_eq!(counts(&run), [1, 0, 0, 0]);
    assert_eq!(run["ignored"], json!([]));
    assert_eq!(shop.product("=1+1").await["extended"]["price"], 10);
}

pub async fn download(client: &Client, path: &str) -> Vec<u8> {
    use axum::body::{Body, to_bytes};
    use tower::ServiceExt;

    let request = axum::http::Request::builder().uri(path);
    let request = request.header("authorization", format!("Bearer {}", client.token));
    let request = match &client.tenant {
        Some(tenant) => request.header("x-tenant", tenant),
        None => request,
    };
    let request = request.body(Body::empty()).unwrap();
    let response = client.app.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    bytes.to_vec()
}

#[sqlx::test(migrations = false)]
async fn a_file_that_changed_is_told_before_anything(pool: PgPool) {
    let (shop, import) = Shop::ready(&pool).await;
    let claire = &shop.claire;
    let path = address(&import);
    let file = "Désignation;Famille;Prix HT;Fournisseur\nChaise;;;\n";
    let (status, answer) = claire.upload(&path, file.into()).await;
    assert_eq!(status, 422);
    assert_eq!(answer["error"]["reason"], "columns_missing");
    assert_eq!(
        answer["error"]["columns"],
        json!(["Référence", "En vente depuis"])
    );
    assert_eq!(
        get(claire, IMPORTS).await["imports"][0]["last"],
        Value::Null
    );

    // In another order and another case, with one more.
    let file = "couleur;RÉFÉRENCE;désignation;Famille;Prix HT;En vente depuis;Fournisseur\n\
                Rouge;CH-1;Chaise;;;;\n";
    let run = shop.send(&import, false, file.into()).await;
    assert_eq!(run["ignored"], json!(["couleur"]));
    assert_eq!(counts(&run), [1, 0, 0, 0]);
    let chair = shop.product("Chaise").await;
    assert_eq!(chair["extended"]["reference"], "CH-1");
    assert_eq!(chair["extended"]["color"], Value::Null);

    // A field that the import fills was archived.
    open(claire).await;
    let fields = schema_of(claire, "m_shop.product").await;
    let all = get(claire, fields.trim_end_matches("/fields")).await;
    let mut all = all["fields"].as_array().unwrap().iter();
    let price = all.find(|one| one["key"] == "price").unwrap();
    let gone = format!("{fields}/{}/archive", id(price));
    claire.ok("POST", &gone, Value::Null).await;
    ended_batch(claire).await;
    let shown = get(claire, IMPORTS).await["imports"][0].clone();
    assert_eq!(shown["trouble"]["reason"], "fields_gone");
    assert_eq!(shown["trouble"]["columns"], json!(["Prix HT"]));
    assert_eq!(off(&shown, "run")["reason"], "fields_gone");
    let answer = claire.upload(&path, csv(&["Lampe;LA-1;;;;"])).await;
    assert_eq!(why(&answer), refusal(409, "-", "fields_gone"));
}

#[sqlx::test(migrations = false)]
async fn a_file_that_cannot_be_read_is_refused(pool: PgPool) {
    let (shop, import) = Shop::ready(&pool).await;
    let claire = &shop.claire;
    let path = address(&import);
    let mut protected = vec![0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1];
    protected.extend("EncryptedPackage".encode_utf16().flat_map(u16::to_le_bytes));
    for (file, reason) in [
        (Vec::new(), "file_empty"),
        (b" \n\n".to_vec(), "file_empty"),
        (format!("{TITLES}\n").into_bytes(), "file_empty"),
        (protected, "file_protected"),
        (b"PK\x03\x04 nothing".to_vec(), "file_unreadable"),
        (vec![b'a', 0, 1, 2], "file_unreadable"),
        (vec![b'a'; 50 * 1024 * 1024 + 1], "file_too_big"),
    ] {
        let answer = claire.upload(&path, file).await;
        assert_eq!(why(&answer), refusal(422, "file", reason));
    }

    // The same rows, as other programs write them.
    let (latin, _, _) = encoding(&csv(&["Chaise;CH-1;Meubles;10;;"]));
    assert_eq!(
        counts(&shop.send(&import, false, latin).await),
        [1, 0, 0, 0]
    );
    let mut marked = vec![0xef, 0xbb, 0xbf];
    marked.extend(csv(&["Chaise;CH-1;Luminaires;10;;"]));
    assert_eq!(
        counts(&shop.send(&import, false, marked).await),
        [0, 1, 0, 0]
    );

    // The space that is left is looked at before.
    let (tenant, customer) = (claire.tenant.clone().unwrap(), &shop.norelia.customer);
    let resources = format!("/auth/customers/{}/resources", customer.as_str().unwrap());
    let limits = json!({ "tenants": 5, "space_gb": 1 });
    let given = json!({ "server_id": shop.norelia.main, "limits": limits,
                        "copies": { "servers": [shop.norelia.main],
                                    "limits": { "copies": 3, "space_gb": 1 } } });
    shop.norelia.client.ok("PUT", &resources, given).await;
    sqlx::query(
        "INSERT INTO system.tenant_sizes (tenant_id, bytes, measured_at)
         VALUES ($1::uuid, 999999000, now())
         ON CONFLICT (tenant_id) DO UPDATE SET bytes = excluded.bytes",
    )
    .bind(tenant)
    .execute(&pool)
    .await
    .unwrap();
    let rows = "Chaise;CH-1;Meubles;10;;".to_owned();
    let answer = claire.upload(&path, csv(&vec![rows.as_str(); 1000])).await;
    assert_eq!(why(&answer), refusal(409, "-", "no_space_for_file"));
}

/// As Excel writes a CSV in France.
fn encoding(text: &[u8]) -> (Vec<u8>, (), ()) {
    let text = std::str::from_utf8(text).unwrap();
    (text.chars().map(|one| one as u8).collect(), (), ())
}

#[sqlx::test(migrations = false)]
async fn the_sheet_is_chosen_once(pool: PgPool) {
    let (shop, _) = Shop::ready(&pool).await;
    let claire = &shop.claire;
    let titles: &[&str] = &["Nom", "Référence"];
    let file = book(&[
        ("Notice", &[&["À lire"], &["Rien"]]),
        ("Produits", &[titles, &["Chaise", "CH-1"]]),
    ]);
    let read = format!("/imports/read?object={PRODUCT}");
    let (_, shown) = claire.upload(&read, file.clone()).await;
    assert_eq!(shown["sheets"], json!(["Notice", "Produits"]));
    assert_eq!(shown["sheet"], "Notice");
    let (_, shown) = claire
        .upload(&format!("{read}&sheet=Produits"), file.clone())
        .await;
    let columns = shown["columns"].as_array().unwrap();
    let columns: Vec<_> = columns.iter().map(|one| one["proposed"].clone()).collect();
    let input = json!({ "name": "Feuilles", "object": PRODUCT, "sheet": "Produits",
                        "on_existing": "update", "columns": columns, "version": null });
    let import = claire.ok("POST", IMPORTS, input).await;
    assert_eq!(counts(&shop.send(&import, false, file).await), [1, 0, 0, 0]);
    let other = book(&[("Notice", &[titles]), ("Autre", &[titles])]);
    let answer = claire.upload(&address(&import), other).await;
    assert_eq!(why(&answer), refusal(422, "file", "sheet_missing"));

    // A formula gives what the spreadsheet last saw, and never runs.
    let mut workbook = Workbook::new();
    let sheet = workbook.add_worksheet();
    for (column, title) in (0..).zip(titles) {
        sheet.write_string(0, column, *title).unwrap();
    }
    let formula = Formula::new("=\"Cha\"&\"ise\"").set_result("Lampe");
    sheet.write_formula(1, 0, formula).unwrap();
    sheet.write_string(1, 1, "LA-1").unwrap();
    let file = workbook.save_to_buffer().unwrap();
    assert_eq!(counts(&shop.send(&import, false, file).await), [1, 0, 0, 0]);
    shop.product("Lampe").await;
}

#[sqlx::test(migrations = false)]
async fn a_program_sends_a_file_and_follows_it(pool: PgPool) {
    let (shop, import) = Shop::ready(&pool).await;
    let claire = &shop.claire;
    let all = [
        "imports.run",
        "m_shop:product.read",
        "m_shop:product.write",
        "m_shop:supplier.read",
    ];
    let (program, _) = key(claire, "ERP", &access(claire, "ERP", &all).await).await;
    let file = csv(&["Chaise;CH-1;Jardin;;;", "Lampe;LA-1;;;;"]);
    let trial = sent(&program, &import, true, file.clone()).await;
    assert_eq!(
        (&trial["state"], &trial["trial"]),
        (&json!("running"), &json!(true))
    );
    shop.work.run_pending().await.unwrap();
    let path = format!("{}/runs/{}", address(&import), id(&trial));
    let trial = get(&program, &path).await;
    assert_eq!(
        (&trial["state"], counts(&trial)),
        (&json!("done"), [1, 0, 0, 1])
    );
    assert_eq!(shop.products().await.len(), 0);

    let run = sent(&program, &import, false, file).await;
    shop.work.run_pending().await.unwrap();
    let path = format!("{}/runs/{}", address(&import), id(&run));
    assert_eq!(counts(&get(&program, &path).await), [1, 0, 0, 1]);
    let refused = get(&program, &format!("{path}/refusals")).await;
    assert_eq!(refused["total"], 1);
    assert_eq!(refused["rows"][0]["number"], 2);
    let problem = &refused["rows"][0]["problems"][0];
    assert_eq!(
        (&problem["reason"], &problem["column"]),
        (&json!("unknown_word"), &json!("Famille"))
    );
    assert_eq!(refused["rows"][0]["cells"]["Désignation"], "Chaise");
    download(&program, &format!("/api{path}/refusals/file")).await;
    // The screens are not for programs.
    assert_eq!(program.get(IMPORTS).await.0, 403);
    // Who did it is told with their connection.
    let shown = get(claire, &run_path(&run)).await;
    assert_eq!(
        (&shown["by"], &shown["connection"]),
        (&json!("Claire"), &json!("ERP"))
    );

    let few = access(
        claire,
        "Lecture",
        &["m_shop:product.read", "m_shop:product.write"],
    )
    .await;
    let (few, _) = key(claire, "Lecture", &few).await;
    let answer = few
        .upload(&address(&import), csv(&["Table;TA-1;;;;"]))
        .await;
    assert_eq!(answer.0, 403);
}

#[sqlx::test(migrations = false)]
async fn importing_gives_no_other_right(pool: PgPool) {
    let (shop, import) = Shop::ready(&pool).await;
    let claire = &shop.claire;
    open(claire).await;
    let role = async |name: &str, permissions: Value| {
        let role = json!({ "name": name, "permissions": permissions });
        let role = claire.ok("POST", "/roles", role).await;
        join_as(claire, name, &role["id"]).await
    };
    let writes = ["m_shop:product.read", "m_shop:product.write"];
    // Writing is not importing.
    let emma = role("emma", json!(writes)).await;
    assert_eq!(emma.get(IMPORTS).await.0, 403);
    // Importing is not writing: they do not know that it is there.
    let marc = role("marc", json!(["imports.run", "m_shop:product.read"])).await;
    let shown = get(&marc, IMPORTS).await;
    assert_eq!(shown["imports"], json!([]));
    assert_eq!(
        off(&json!({ "actions": [shown["create"]] }), "create")["reason"],
        "nothing_to_fill"
    );
    assert_eq!(get(&marc, "/imports/objects").await, json!([]));
    let answer = marc
        .upload(&address(&import), csv(&["Chaise;CH-1;;;;"]))
        .await;
    assert_eq!(answer.0, 403, "{}", answer.1);
    assert_eq!(marc.status("POST", IMPORTS, catalogue()).await, 403);

    // Neither are links to what they do not see.
    let hugo = role("hugo", json!(["imports.run", writes[0], writes[1]])).await;
    let objects = get(&hugo, "/imports/objects").await;
    let fields = objects[0]["fields"].as_array().unwrap().iter();
    assert!(
        fields
            .clone()
            .all(|one| one["field"] != "extended.supplier"),
        "{objects}"
    );
    let answer = hugo
        .upload(&address(&import), csv(&["Chaise;CH-1;;;;Lumen"]))
        .await;
    assert_eq!(answer.0, 403, "{}", answer.1);

    // What is taken away meanwhile stops it, and what was written is told.
    let mut input = catalogue();
    input["name"] = json!("Sans fournisseur");
    input["columns"].as_array_mut().unwrap().pop();
    let simple = hugo.ok("POST", IMPORTS, input).await;
    let run = sent(&hugo, &simple, false, csv(&["Chaise;CH-1;;;;"])).await;
    let roles = get(claire, "/roles").await;
    let mut roles = roles.as_array().unwrap().iter();
    let found = roles.find(|one| one["name"] == "hugo").unwrap();
    let less = json!({ "name": "hugo", "permissions": ["imports.run", writes[0]] });
    claire
        .ok("PUT", &format!("/roles/{}", id(found)), less)
        .await;
    let run = shop.followed(&run).await;
    assert_eq!((&run["state"], counts(&run)), (&json!("stopped"), [0; 4]));
    assert_eq!(run["stopped"]["reason"], "missing_permission");
}

#[sqlx::test(migrations = false)]
async fn a_neighbour_sees_nothing(pool: PgPool) {
    let (shop, import) = Shop::ready(&pool).await;
    let run = shop.send(&import, false, csv(&["Chaise;CH-1;;;;"])).await;
    let registry = registry();
    let db = db_of(&pool, &registry).await;
    let other = client(&db, &app(&db), "Voisine").await;
    assert_eq!(get(&other, IMPORTS).await["imports"], json!([]));
    for path in [format!("{IMPORTS}/{}", id(&import)), run_path(&run)] {
        assert_eq!(other.get(&path).await.0, 404);
    }
    let answer = other
        .upload(&address(&import), csv(&["Chaise;CH-1;;;;"]))
        .await;
    assert_eq!(answer.0, 404);
    // Nor does the production: each environment has its own.
    assert_eq!(
        get(&shop.norelia.client, IMPORTS).await["imports"],
        json!([])
    );
}

#[sqlx::test(migrations = false)]
async fn the_last_run_is_undone_but_for_what_changed_since(pool: PgPool) {
    let (shop, import) = Shop::ready(&pool).await;
    let claire = &shop.claire;
    let first = shop
        .send(
            &import,
            false,
            csv(&["Chaise;CH-1;;10;;", "Table;TA-1;;20;;"]),
        )
        .await;
    let file = csv(&[
        "Chaise Oslo;CH-1;Meubles;12;;",
        "Table;TA-1;;25;;",
        "Lampe;LA-1;;30;;",
        "Buffet;BU-1;;40;;",
    ]);
    let run = shop.send(&import, false, file).await;
    assert_eq!(counts(&run), [2, 2, 0, 0]);
    shop.change(
        &shop.product("Table").await,
        "Table",
        json!({ "color": "red" }),
    )
    .await;
    shop.change(&shop.product("Buffet").await, "Buffet bas", json!({}))
        .await;

    let shown = get(claire, &format!("{IMPORTS}/{}", id(&import))).await;
    let runs = shown["runs"].as_array().unwrap();
    assert_eq!(runs.len(), 2);
    assert_eq!(
        (&runs[0]["id"], off(&runs[0], "undo")),
        (&run["id"], &Value::Null)
    );
    assert_eq!(off(&runs[1], "undo")["reason"], "not_last_run");
    let undo = |run: &Value| format!("{}/undo", run_path(run));
    let refused = claire.send("POST", &undo(&first), Value::Null).await;
    assert_eq!(why(&refused), refusal(409, "-", "not_last_run"));

    let told = get(claire, &undo(&run)).await;
    let numbers = ["archived", "restored", "kept"].map(|key| told[key].as_i64().unwrap());
    assert_eq!(numbers, [1, 1, 2]);
    let names: Vec<_> = told["names"].as_array().unwrap().iter().collect();
    let mut names: Vec<_> = names
        .iter()
        .map(|one| one["name"].as_str().unwrap())
        .collect();
    names.sort_unstable();
    assert_eq!(names, ["Buffet bas", "Table"]);

    let undone = shop.undo(&run).await;
    assert_eq!(undone["state"], "undone", "{undone}");
    let numbers = ["archived", "restored", "kept"].map(|key| undone[key].as_i64().unwrap());
    assert_eq!(numbers, [1, 1, 2]);
    assert_eq!(undone["undone_by"], "Claire");
    assert_eq!(undone["left"].as_array().unwrap().len(), 2);
    assert_eq!(undone["left"][0]["why"], "Modifiée depuis");
    let chair = shop.product("Chaise").await;
    assert_eq!(chair["extended"]["price"], 10);
    assert_eq!(chair["extended"]["category"], Value::Null);
    assert_eq!(shop.product("Table").await["extended"]["price"], 25);
    let left: Vec<_> = shop
        .products()
        .await
        .iter()
        .map(|one| one["name"].clone())
        .collect();
    assert_eq!(left, ["Buffet bas", "Chaise", "Table"]);
    let again = claire.send("POST", &undo(&run), Value::Null).await;
    assert_eq!(why(&again), refusal(409, "-", "already_undone"));
}

#[sqlx::test(migrations = false)]
async fn the_history_says_which_import_and_who(pool: PgPool) {
    let (shop, import) = Shop::ready(&pool).await;
    let claire = &shop.claire;
    let run = shop.send(&import, false, csv(&["Chaise;CH-1;;;;"])).await;
    let history = format!("{PRODUCTS}/{}/history", id(&shop.product("Chaise").await));
    let made = get(claire, &history).await[0].clone();
    assert_eq!(made["brought"]["name"], "Produits du catalogue", "{made}");
    assert_eq!(made["brought"]["id"], import["id"]);
    assert_eq!(made["actor_name"], "Claire", "{made}");
    shop.undo(&run).await;
    let gone = get(claire, &history).await[0].clone();
    assert_eq!(gone["brought"]["name"], "Produits du catalogue", "{gone}");
}

#[sqlx::test(migrations = false)]
async fn what_the_records_start_is_told_before_and_starts(pool: PgPool) {
    let shop = Shop::open(&pool).await;
    let claire = &shop.claire;
    let launch = json!({ "key": "launch", "labels": { "fr": "Mise en vente" }, "object": PRODUCT,
        "definition": { "starts": [{ "event": "m_shop:product.created" }], "steps": [
            step("waiting", "En attente", json!([button("Vendre", "sold")])),
            step("sold", "En vente", json!([])),
        ] } });
    claire.ok("POST", "/workflows/shop", launch).await;
    ended_batch(claire).await;
    let import = claire.ok("POST", IMPORTS, catalogue()).await;
    let file = csv(&["Chaise;CH-1;;;;", "Table;TA-1;;;;"]);
    let trial = shop.send(&import, true, file).await;
    let starts = json!([{ "labels": { "fr": "Mise en vente" }, "automation": false,
                          "count": 2, "at_most": false }]);
    assert_eq!(trial["starts"], starts);
    let path = format!("{}/import", run_path(&trial));
    claire.ok("POST", &path, Value::Null).await;
    shop.work.run_pending().await.unwrap();
    shop.work.run_pending().await.unwrap();
    let followed = format!(
        "/workflows/records/{PRODUCT}/{}",
        id(&shop.product("Table").await)
    );
    let (status, shown) = claire.get(&followed).await;
    assert_eq!(status, 200, "{shown}");
    assert!(shown.to_string().contains("En attente"), "{shown}");
}

#[sqlx::test(migrations = false)]
async fn a_stop_in_the_middle_doubles_nothing(pool: PgPool) {
    let (shop, import) = Shop::ready(&pool).await;
    let rows: Vec<String> = (0..180)
        .map(|n| format!("Produit {n};P-{n};;{n};;"))
        .collect();
    let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
    let run = sent(&shop.claire, &import, false, csv(&rows)).await;
    // Cut wherever it is, several times.
    for cut in [150, 250, 400] {
        let pending = shop.work.run_pending();
        let _ = tokio::time::timeout(std::time::Duration::from_millis(cut), pending).await;
    }
    // Another file waits for the end of this one.
    let shown = get(&shop.claire, &run_path(&run)).await;
    if shown["state"] == "running" {
        let answer = shop
            .claire
            .upload(&address(&import), csv(&["Autre;A-1;;;;"]))
            .await;
        assert_eq!(why(&answer), refusal(409, "-", "import_running"));
    }
    let run = shop.followed(&run).await;
    assert_eq!(
        (&run["state"], counts(&run)),
        (&json!("done"), [180, 0, 0, 0])
    );
    let page = get(&shop.claire, PRODUCTS).await;
    assert_eq!(page["total"], 180);
    // What the rows had is not kept once they entered.
    let inside = inside(&pool, "Recette").await;
    let kept: i64 = sqlx::query_scalar("SELECT count(*) FROM imports.rows WHERE cells IS NOT NULL")
        .fetch_one(&inside)
        .await
        .unwrap();
    assert_eq!(kept, 0);
}

#[sqlx::test(migrations = false)]
async fn what_the_refused_rows_had_is_not_kept_for_ever(pool: PgPool) {
    let (shop, import) = Shop::ready(&pool).await;
    let run = shop
        .send(&import, false, csv(&["Chaise;CH-1;Jardin;;;"]))
        .await;
    let trial = shop.send(&import, true, csv(&["Table;TA-1;;;;"])).await;
    let inside = inside(&pool, "Recette").await;
    sqlx::query("UPDATE imports.runs SET keep_until = now() - interval '1 minute'")
        .execute(&inside)
        .await
        .unwrap();
    shop.work.run_pending().await.unwrap();
    assert_eq!(shop.claire.get(&run_path(&trial)).await.0, 404);
    let run = get(&shop.claire, &run_path(&run)).await;
    assert_eq!(run["refused"], 1);
    assert_eq!(off(&run, "download")["reason"], "rows_gone");
    // Its number and its reason stay, without what was typed.
    let page = get(&shop.claire, &format!("{}/refusals", run_path(&run))).await;
    assert_eq!(page["rows"][0]["cells"], json!({}));
    assert_eq!(page["rows"][0]["problems"][0]["reason"], "unknown_word");
    assert!(!page.to_string().contains("Jardin"), "{page}");
}
