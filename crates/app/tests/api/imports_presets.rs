//! An import whose new records are completed by a preset.

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::api_keys::{key, profile as access};
use crate::backups::join_as;
use crate::batches::open;
use crate::common::Client;
use crate::imports::{
    IMPORTS, PRODUCT, PRODUCTS, Shop, catalogue, column, counts, csv, off, run_path, sent,
};
use crate::modules::{refusal, why};
use crate::objects::{field, id, schema_of};
use crate::presets::{give, make, preset};
use crate::removal::{ended_batch, get};

const PRESETS: &str = "/presets";
const TARGET: &str = "m_shop.product";
const CHAIR: &str = "Chaise;CH-1;Mobilier;149,00;;";
const LAMP: &str = "Lampe;LP-1;;;;";

/// Products that have an origin, several brands, a seller and an IBAN. The profile of Claire
/// gives the preset « Salon ».
struct Fair {
    shop: Shop,
    salon: Value,
    admins: Value,
}

fn constant(value: Value) -> Value {
    json!({ "mode": "constant", "value": value })
}

fn copy(source: &str) -> Value {
    json!({ "mode": "copy", "source": source })
}

/// What the preset gives at first.
fn of_salon() -> Value {
    json!({
        "origin": constant(json!("fair")),
        "brands": constant(json!(["Orme", "Vela"])),
        "color": constant(json!("Bleu")),
    })
}

fn named(name: &str, extended: Value) -> Value {
    let mut all = preset(TARGET, name, json!({}));
    all["extended"] = extended;
    all
}

/// The import of the catalogue, with this preset.
fn with(preset: &Value) -> Value {
    let mut import = catalogue();
    import["preset"] = preset["id"].clone();
    import
}

impl Fair {
    async fn ready(pool: &PgPool) -> Self {
        let shop = Shop::open(pool).await;
        let claire = &shop.claire;
        let fields = schema_of(claire, TARGET).await;
        let mut origin = field("origin", "Origine", "list");
        origin["new_list"] = json!({ "labels": { "fr": "Origines" }, "tree": false });
        let mut brands = field("brands", "Marques", "text");
        brands["multiple"] = json!(true);
        let mut seller = field("seller", "Vendeur", "link");
        seller["target"] = json!("user");
        let mut iban = field("iban", "IBAN", "text");
        iban["masked"] = json!(true);
        iban["needs_approval"] = json!(true);
        for one in [origin, brands, seller, iban] {
            claire.ok("POST", &fields, one).await;
        }
        let values = Self::origins(claire).await;
        for (key, name) in [("fair", "Salon"), ("website", "Site internet")] {
            let value = json!({ "key": key, "labels": { "fr": name }, "parent_id": null });
            claire.ok("POST", &values, value).await;
        }
        let salon = make(claire, named("Salon", of_salon())).await;
        let profiles = get(claire, "/profiles").await;
        let mut admins = profiles.as_array().unwrap().iter();
        let admins = admins
            .find(|one| one["builtin"] == "admin")
            .unwrap()
            .clone();
        give(claire, &admins, &[(&salon, false)]).await;
        ended_batch(claire).await;
        Self {
            shop,
            salon,
            admins,
        }
    }

    /// The address of the values of the list of the origins.
    async fn origins(claire: &Client) -> String {
        let lists = get(claire, "/schemas/lists").await;
        let mut lists = lists.as_array().unwrap().iter();
        let list = lists.find(|list| list["labels"]["fr"] == "Origines");
        let list = list.unwrap()["key"].as_str().unwrap();
        format!("/schemas/lists/{list}/values")
    }

    async fn import(&self, input: Value) -> Value {
        self.shop.claire.ok("POST", IMPORTS, input).await
    }

    /// Saves it again with something else.
    async fn settle(&self, import: &Value, change: &[(&str, Value)]) -> Value {
        let answer = self.try_to_settle(&self.shop.claire, import, change).await;
        assert_eq!(answer.0, StatusCode::OK, "{}", answer.1);
        answer.1
    }

    async fn try_to_settle(
        &self,
        client: &Client,
        import: &Value,
        change: &[(&str, Value)],
    ) -> (StatusCode, Value) {
        let now = get(&self.shop.claire, &path_of(import)).await;
        let mut input = now["settings"].clone();
        for key in ["name", "object", "version"] {
            input[key] = now[key].clone();
        }
        for (key, value) in change {
            input[*key] = value.clone();
        }
        client.send("PUT", &path_of(import), input).await
    }

    /// Changes the presets, or what they rely on.
    async fn change(&self, method: &str, path: &str, body: Value) {
        open(&self.shop.claire).await;
        self.shop.claire.ok(method, path, body).await;
        ended_batch(&self.shop.claire).await;
    }

    async fn rewrite(&self, extended: Value) {
        let path = format!("{PRESETS}/{}", id(&self.salon));
        let update = json!({ "labels": { "fr": "Salon" }, "fields": {}, "extended": extended });
        self.change("PUT", &path, update).await;
    }

    async fn delete(&self) {
        let path = format!("{PRESETS}/{}", id(&self.salon));
        self.change("DELETE", &path, Value::Null).await;
    }

    /// What a product has in this field.
    async fn has(&self, name: &str, key: &str) -> Value {
        self.shop.product(name).await["extended"][key].clone()
    }

    async fn confirm(&self, trial: &Value) -> Value {
        let path = format!("{}/import", run_path(trial));
        let run = self.shop.claire.ok("POST", &path, Value::Null).await;
        self.shop.followed(&run).await
    }
}

fn path_of(import: &Value) -> String {
    format!("{IMPORTS}/{}", id(import))
}

/// A field of a record that a trial would make.
async fn tried(client: &Client, run: &Value, number: i32, field: &str) -> Value {
    let path = format!("{}/preview/rows/{number}", run_path(run));
    let row = get(client, &path).await;
    let mut fields = row["fields"].as_array().unwrap().iter();
    let found = fields.find(|one| one["field"] == format!("extended.{field}"));
    found
        .unwrap_or_else(|| panic!("no {field} in {row}"))
        .clone()
}

/// A field of a preset, as the settings of an import show it.
fn told(preset: &Value, field: &str) -> Value {
    let mut fields = preset["fields"].as_array().unwrap().iter();
    let found = fields.find(|one| one["field"] == format!("extended.{field}"));
    found
        .unwrap_or_else(|| panic!("no {field} in {preset}"))
        .clone()
}

async fn product_of(client: &Client) -> Value {
    let objects = get(client, "/imports/objects").await;
    let mut objects = objects.as_array().unwrap().iter();
    objects.find(|one| one["name"] == PRODUCT).unwrap().clone()
}

#[sqlx::test(migrations = false)]
async fn a_preset_completes_the_records_that_a_file_makes(pool: PgPool) {
    let fair = Fair::ready(&pool).await;
    let (shop, claire) = (&fair.shop, &fair.shop.claire);
    // One that is there, with neither an origin nor a color.
    let bench = json!({ "name": "Banc", "extended": { "reference": "BA-1" } });
    claire.ok("POST", PRODUCTS, bench).await;
    let offered = product_of(claire).await;
    assert_eq!(offered["presets"][0]["labels"]["fr"], "Salon");
    assert_eq!(told(&offered["presets"][0], "origin")["value"], "fair");

    let import = fair.import(with(&fair.salon)).await;
    assert_eq!(import["settings"]["preset"], fair.salon["id"]);
    assert_eq!(import["preset"]["labels"]["fr"], "Salon");
    let rows = [CHAIR, LAMP, "Banc;BA-1;Mobilier;20,00;;"];
    let trial = shop.send(&import, true, csv(&rows)).await;
    assert_eq!(counts(&trial), [2, 1, 0, 0], "{trial}");
    for number in [2, 3] {
        let origin = tried(claire, &trial, number, "origin").await;
        assert_eq!(
            (&origin["after"], &origin["column"]),
            (&json!("fair"), &Value::Null)
        );
        let brands = tried(claire, &trial, number, "brands").await;
        assert_eq!(brands["after"], json!(["Orme", "Vela"]));
    }
    // Nothing of it goes to a record that is there.
    let origin = tried(claire, &trial, 4, "origin").await;
    assert_eq!(
        (&origin["after"], &origin["changed"]),
        (&Value::Null, &json!(false))
    );

    let run = fair.confirm(&trial).await;
    assert_eq!(counts(&run), [2, 1, 0, 0], "{run}");
    assert_eq!(fair.has("Chaise", "origin").await, "fair");
    assert_eq!(fair.has("Lampe", "brands").await, json!(["Orme", "Vela"]));
    assert_eq!(fair.has("Banc", "origin").await, Value::Null);

    // The same values as now, each time that it runs.
    let mut others = of_salon();
    others["origin"] = constant(json!("website"));
    fair.rewrite(others).await;
    shop.send(&import, false, csv(&["Table;TA-1;;;;", CHAIR]))
        .await;
    assert_eq!(fair.has("Table", "origin").await, "website");
    assert_eq!(fair.has("Chaise", "origin").await, "fair");

    // What the import says for all wins over it.
    let fixed = json!({ "extended.origin": "fair" });
    let import = fair.settle(&import, &[("fixed", fixed)]).await;
    shop.send(&import, false, csv(&["Pot;PO-1;;;;"])).await;
    assert_eq!(fair.has("Pot", "origin").await, "fair");
    assert_eq!(fair.has("Pot", "color").await, "Bleu");

    // Without any, nothing more is filled.
    let none = [("preset", Value::Null), ("fixed", json!({}))];
    let import = fair.settle(&import, &none).await;
    assert_eq!(import["preset"], Value::Null);
    let trial = shop.send(&import, true, csv(&["Serre;SE-1;;;;"])).await;
    for key in ["origin", "brands", "color"] {
        assert_eq!(tried(claire, &trial, 2, key).await["after"], Value::Null);
    }
}

#[sqlx::test(migrations = false)]
async fn a_column_of_the_file_wins_over_the_preset(pool: PgPool) {
    let fair = Fair::ready(&pool).await;
    let (shop, claire) = (&fair.shop, &fair.shop.claire);
    let mut import = with(&fair.salon);
    import["columns"] = json!([
        column("Nom", "name", json!({})),
        column("Origine", "extended.origin", json!({})),
    ]);
    let import = fair.import(import).await;
    let file = "Nom;Origine\nChaise;Site internet\nLampe;\n";
    let trial = shop.send(&import, true, file.into()).await;
    assert_eq!(counts(&trial), [2, 0, 0, 0], "{trial}");
    let chair = tried(claire, &trial, 2, "origin").await;
    assert_eq!(
        (&chair["after"], &chair["column"]),
        (&json!("website"), &json!("Origine"))
    );
    // An empty cell says that there is none.
    assert_eq!(
        tried(claire, &trial, 3, "origin").await["after"],
        Value::Null
    );
    assert_eq!(tried(claire, &trial, 3, "color").await["after"], "Bleu");
}

#[sqlx::test(migrations = false)]
async fn an_import_waits_once_its_preset_is_deleted(pool: PgPool) {
    let fair = Fair::ready(&pool).await;
    let (shop, claire) = (&fair.shop, &fair.shop.claire);
    let import = fair.import(with(&fair.salon)).await;
    let rights = access(
        claire,
        "Catalogue",
        &["imports.run", &format!("{PRODUCT}.write")],
    )
    .await;
    let (program, _) = key(claire, "Boutique", &rights).await;
    let trial = shop.send(&import, true, csv(&[CHAIR])).await;
    // One row waits for someone.
    let run = shop
        .send(&import, false, csv(&["Pot;PO-1;Jardin;;;"]))
        .await;
    assert_eq!(counts(&run), [0, 0, 0, 1]);

    // The preset says where it is used, and can be deleted all the same.
    let presets = get(claire, PRESETS).await;
    let used = &presets[0]["used_by"];
    assert_eq!(used.as_array().unwrap().len(), 1);
    assert_eq!(
        (&used[0]["object"], &used[0]["labels"]["fr"]),
        (&json!("import"), &json!("Produits du catalogue"))
    );
    fair.delete().await;

    let now = get(claire, &path_of(&import)).await;
    assert_eq!(now["trouble"]["reason"], "preset_gone");
    assert_eq!(off(&now, "run")["reason"], "preset_gone");
    assert_eq!(off(&now, "edit"), &Value::Null);
    assert_eq!(
        (&now["preset"], &now["settings"]["preset"]),
        (&Value::Null, &fair.salon["id"])
    );
    let gone = refusal(409, "-", "preset_gone");
    for client in [claire, &program] {
        for dry in [true, false] {
            let path = format!(
                "{}?trial={dry}&file=a.csv",
                crate::imports::address(&import)
            );
            let answer = client.upload(&path, csv(&[LAMP])).await;
            assert_eq!(why(&answer), gone);
        }
    }
    let path = format!("{}/import", run_path(&trial));
    assert_eq!(why(&claire.send("POST", &path, Value::Null).await), gone);
    let path = format!("{}/refusals/rows/2", run_path(&run));
    let corrected = json!({ "cells": { "Famille": "furniture" } });
    assert_eq!(
        why(&claire.send("PUT", &path, corrected.clone()).await),
        gone
    );
    assert_eq!(shop.products().await, Vec::<Value>::new());

    // It is not saved with it again, and another choice is enough.
    let again = fair.try_to_settle(claire, &import, &[]).await;
    assert_eq!(why(&again), refusal(409, "preset", "preset_gone"));
    let import = fair.settle(&import, &[("preset", Value::Null)]).await;
    assert_eq!(import["trouble"], Value::Null);
    shop.send(&import, false, csv(&[LAMP])).await;
    assert_eq!(fair.has("Lampe", "origin").await, Value::Null);
}

#[sqlx::test(migrations = false)]
async fn a_file_on_its_way_stops_when_its_preset_goes(pool: PgPool) {
    let fair = Fair::ready(&pool).await;
    let claire = &fair.shop.claire;
    let import = fair.import(with(&fair.salon)).await;
    let run = sent(claire, &import, false, csv(&[CHAIR])).await;
    fair.delete().await;
    let run = fair.shop.followed(&run).await;
    assert_eq!(
        (&run["state"], &run["stopped"]["reason"]),
        (&json!("stopped"), &json!("preset_gone"))
    );
    assert_eq!(fair.shop.products().await, Vec::<Value>::new());
}

#[sqlx::test(migrations = false)]
async fn a_value_that_the_preset_cannot_give_any_more_is_told(pool: PgPool) {
    let fair = Fair::ready(&pool).await;
    let (shop, claire) = (&fair.shop, &fair.shop.claire);
    let import = fair.import(with(&fair.salon)).await;
    open(claire).await;
    let values = Fair::origins(claire).await;
    let list = get(claire, &values).await;
    let mut all = list.as_array().unwrap().iter();
    let value = all.find(|one| one["key"] == "fair").unwrap();
    let path = format!("{values}/{}/archive", id(value));
    claire.ok("POST", &path, Value::Null).await;
    ended_batch(claire).await;

    let now = get(claire, &path_of(&import)).await;
    assert_eq!(now["trouble"]["reason"], "preset_value_gone");
    assert_eq!(now["trouble"]["name"]["fr"], "Origine");
    assert_eq!(now["trouble"]["preset"]["fr"], "Salon");
    let origin = told(&now["preset"], "origin");
    assert_eq!(
        (&origin["value"], &origin["withdrawn"]),
        (&Value::Null, &json!(true))
    );
    // Nothing is lost once something else says it.
    let fixed = json!({ "extended.origin": "website" });
    let import = fair.settle(&import, &[("fixed", fixed)]).await;
    assert_eq!(import["trouble"], Value::Null);
    shop.send(&import, false, csv(&[CHAIR])).await;
    assert_eq!(fair.has("Chaise", "origin").await, "website");
    assert_eq!(fair.has("Chaise", "color").await, "Bleu");
}

#[sqlx::test(migrations = false)]
async fn a_required_field_can_come_from_the_preset(pool: PgPool) {
    let fair = Fair::ready(&pool).await;
    let (shop, claire) = (&fair.shop, &fair.shop.claire);
    open(claire).await;
    let fields = schema_of(claire, TARGET).await;
    for (key, name, several) in [("maker", "Fabricant", false), ("rooms", "Pièces", true)] {
        let mut one = field(key, name, "text");
        one["required"] = json!(true);
        one["multiple"] = json!(several);
        claire.ok("POST", &fields, one).await;
    }
    ended_batch(claire).await;
    // No column goes to one that has several values.
    let refused = claire.send("POST", IMPORTS, with(&fair.salon)).await;
    assert_eq!(
        why(&refused),
        refusal(409, "columns", "required_without_column")
    );
    let missing = refused.1["error"]["fields"].as_array().unwrap().len();
    assert_eq!(missing, 2);

    let mut filled = of_salon();
    filled["maker"] = constant(json!("Atelier Nord"));
    filled["rooms"] = constant(json!(["Salon"]));
    fair.rewrite(filled).await;
    let import = fair.import(with(&fair.salon)).await;
    let run = shop.send(&import, false, csv(&[CHAIR])).await;
    assert_eq!(counts(&run), [1, 0, 0, 0], "{run}");
    assert_eq!(fair.has("Chaise", "maker").await, "Atelier Nord");
    assert_eq!(fair.has("Chaise", "rooms").await, json!(["Salon"]));
}

#[sqlx::test(migrations = false)]
async fn what_enters_later_has_the_preset_too_and_is_undone_with_the_rest(pool: PgPool) {
    let fair = Fair::ready(&pool).await;
    let (shop, claire) = (&fair.shop, &fair.shop.claire);
    let near = json!({ "key": "near", "labels": { "fr": "Noms proches" }, "fields": ["name"],
                       "loose": true, "alike": { "name": { "level": "normal", "ignored": null } } });
    let rules = format!("/schemas/tables/{TARGET}/duplicate_rules");
    fair.change("POST", &rules, near).await;
    let orme = json!({ "name": "Fauteuil Orme", "extended": { "reference": "FA-1" } });
    claire.ok("POST", PRODUCTS, orme).await;
    let import = fair.import(with(&fair.salon)).await;
    let rows = [
        "Pot;PO-1;Jardin;;;",
        "Fauteuil Ormes;FA-2;;;;",
        "Fauteuil Orme;FA-1;Mobilier;;;",
        "Serre;SE-1;Jardin;;;",
    ];
    let run = shop.send(&import, false, csv(&rows)).await;
    assert_eq!(counts(&run), [0, 1, 0, 2], "{run}");
    assert_eq!(run["alike"], 1);

    let corrected = json!({ "cells": { "Famille": "furniture" } });
    let path = format!("{}/refusals/rows/2", run_path(&run));
    assert_eq!(claire.ok("PUT", &path, corrected).await["entered"], true);
    let path = format!("{}/alike/rows/3", run_path(&run));
    claire.ok("PUT", &path, json!({ "choice": "create" })).await;
    let means = json!({ "column": "Famille", "word": "Jardin", "value": "lighting" });
    let path = format!("{}/refusals/words", run_path(&run));
    let again = claire.ok("POST", &path, means).await;
    shop.followed(&again).await;
    for name in ["Pot", "Fauteuil Ormes", "Serre"] {
        assert_eq!(fair.has(name, "origin").await, "fair", "{name}");
        assert_eq!(fair.has(name, "color").await, "Bleu", "{name}");
    }
    assert_eq!(fair.has("Fauteuil Orme", "origin").await, Value::Null);

    // Undoing needs nothing of the preset.
    fair.delete().await;
    let run = shop.undo(&run).await;
    assert_eq!(run["state"], "undone", "{run}");
    let left = shop.products().await;
    let names: Vec<_> = left.iter().map(|one| &one["name"]).collect();
    assert_eq!(names, ["Fauteuil Orme"]);
    assert_eq!(left[0]["extended"]["category"], Value::Null);
}

#[sqlx::test(migrations = false)]
async fn a_preset_is_chosen_by_whoever_has_it_and_read_for_whoever_imports(pool: PgPool) {
    let fair = Fair::ready(&pool).await;
    let (shop, claire) = (&fair.shop, &fair.shop.claire);
    let mut filled = of_salon();
    filled["seller"] = copy("user.id");
    filled["color"] = copy("user.name");
    fair.rewrite(filled).await;
    open(claire).await;
    let rights = [
        "imports.run",
        "m_shop:product.read",
        "m_shop:product.write",
        "m_shop:supplier.read",
    ];
    let role = json!({ "name": "Vente", "permissions": rights });
    let role = claire.ok("POST", "/roles", role).await["id"].clone();
    let hugo = join_as(claire, "hugo", &role).await;
    let reader = json!({ "name": "Lecture", "permissions": ["imports.run"] });
    let reader = claire.ok("POST", "/roles", reader).await["id"].clone();
    let ines = join_as(claire, "ines", &reader).await;
    ended_batch(claire).await;

    // His profile gives none: nothing to choose, and the API refuses it.
    assert_eq!(product_of(&hugo).await["presets"], json!([]));
    let mut own = with(&fair.salon);
    own["name"] = json!("Autre");
    let refused = hugo.send("POST", IMPORTS, own.clone()).await;
    assert_eq!(why(&refused), refusal(403, "preset", "preset_not_offered"));
    own["preset"] = json!(uuid::Uuid::now_v7());
    let refused = hugo.send("POST", IMPORTS, own).await;
    assert_eq!(why(&refused), refusal(409, "preset", "preset_gone"));

    // The one that Claire chose stays, and he can change the rest.
    let import = fair.import(with(&fair.salon)).await;
    let seen = get(&hugo, &path_of(&import)).await;
    assert_eq!(seen["preset"]["labels"]["fr"], "Salon");
    let seller = told(&seen["preset"], "seller");
    assert_eq!(
        (&seller["copied"], &seller["value"]["name"]),
        (&json!(true), &json!("hugo"))
    );
    let changed = [("on_existing", json!("keep"))];
    let (status, saved) = fair.try_to_settle(&hugo, &import, &changed).await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(saved["settings"]["preset"], fair.salon["id"]);

    let run = sent(&hugo, &import, false, csv(&[CHAIR])).await;
    shop.followed(&run).await;
    shop.send(&import, false, csv(&[LAMP])).await;
    let me = async |client: &Client| get(client, "/auth/me").await["user"]["id"].clone();
    for (name, client, called) in [("Chaise", &hugo, "hugo"), ("Lampe", claire, "Claire")] {
        let seller = fair.has(name, "seller").await;
        assert!(
            seller
                .to_string()
                .contains(me(client).await.as_str().unwrap()),
            "{seller}"
        );
        assert_eq!(fair.has(name, "color").await, called);
        assert_eq!(fair.has(name, "origin").await, "fair");
    }
    // Nobody is told of the imports of what they do not write.
    let used = async |client: &Client| get(client, PRESETS).await[0]["used_by"].clone();
    assert_eq!(used(&hugo).await.as_array().unwrap().len(), 1);
    assert_eq!(used(&ines).await, json!([]));

    // Once their profile has it, it is theirs too.
    fair.change(
        "PUT",
        &format!("{PRESETS}/profiles/{}", id(&fair.admins)),
        json!([]),
    )
    .await;
    assert_eq!(product_of(claire).await["presets"], json!([]));
    assert_eq!(get(claire, &path_of(&import)).await["trouble"], Value::Null);
}

#[sqlx::test(migrations = false)]
async fn a_masked_value_of_a_preset_is_never_told_whole(pool: PgPool) {
    const IBAN: &str = "FR7630006000011234567890189";
    let fair = Fair::ready(&pool).await;
    let (shop, claire) = (&fair.shop, &fair.shop.claire);
    let mut filled = of_salon();
    filled["iban"] = constant(json!(IBAN));
    fair.rewrite(filled).await;
    let import = fair.import(with(&fair.salon)).await;
    let offered = product_of(claire).await;
    for all in [&import, &offered] {
        assert!(!all.to_string().contains("FR76"), "{all}");
    }
    assert_eq!(told(&import["preset"], "iban")["value"], "•••• 0189");
    let trial = shop.send(&import, true, csv(&[CHAIR])).await;
    let iban = tried(claire, &trial, 2, "iban").await;
    assert_eq!(
        (&iban["after"], &iban["needs_approval"]),
        (&json!("•••• 0189"), &json!(true))
    );
    // Someone else accepts it, as if it was typed.
    fair.confirm(&trial).await;
    assert_eq!(fair.has("Chaise", "origin").await, "fair");
    assert_eq!(fair.has("Chaise", "iban").await, Value::Null);
    let waiting = get(claire, "/schemas/approvals").await;
    assert!(waiting.to_string().contains("•••• 0189"), "{waiting}");
}

#[sqlx::test(migrations = false)]
async fn a_preset_completes_accounts_and_counts_for_their_rules(pool: PgPool) {
    let shop = Shop::open(&pool).await;
    let claire = &shop.claire;
    let rule = json!({ "key": "siren", "labels": { "fr": "Même SIREN et statut" },
                       "fields": ["registration_number", "status"], "loose": true });
    claire
        .ok("POST", "/schemas/tables/accounts/duplicate_rules", rule)
        .await;
    let customer = preset("accounts", "Client", json!({ "status": "customer" }));
    let abroad = preset("accounts.addresses", "Suisse", json!({ "country": "CH" }));
    let (customer, abroad) = (make(claire, customer).await, make(claire, abroad).await);
    let profiles = get(claire, "/profiles").await;
    give(
        claire,
        &profiles[0],
        &[(&customer, false), (&abroad, false)],
    )
    .await;
    ended_batch(claire).await;

    // Only those of the account itself.
    let objects = get(claire, "/imports/objects").await;
    let accounts = &objects.as_array().unwrap().iter();
    let accounts = accounts
        .clone()
        .find(|one| one["name"] == "account")
        .unwrap();
    assert_eq!(accounts["presets"].as_array().unwrap().len(), 1);
    assert_eq!(
        accounts["presets"][0]["fields"][0]["words"]["customer"]["fr"],
        "Client"
    );
    let input = json!({
        "name": "Clients", "object": "account", "sheet": null, "on_existing": "update",
        "version": null, "fixed": {}, "preset": abroad["id"],
        "columns": [
            column("Nom", "name", json!({})),
            column("SIREN", "registration_number", json!({})),
        ],
    });
    let refused = claire.send("POST", IMPORTS, input.clone()).await;
    assert_eq!(why(&refused), refusal(409, "preset", "preset_gone"));
    let mut input = input;
    input["preset"] = customer["id"].clone();
    let import = claire.ok("POST", IMPORTS, input).await;
    let file = |name: &str| format!("Nom;SIREN\n{name};732 829 320\n").into_bytes();
    let first = shop.send(&import, false, file("Atelier Nord")).await;
    assert_eq!(counts(&first), [1, 0, 0, 0], "{first}");
    // The same file finds its account again.
    let again = shop.send(&import, false, file("Atelier du Nord")).await;
    assert_eq!(counts(&again), [0, 1, 0, 0], "{again}");
    let accounts = get(claire, "/accounts").await;
    let accounts = accounts["items"]
        .as_array()
        .or(accounts.as_array())
        .unwrap();
    assert_eq!(
        (&accounts[0]["name"], &accounts[0]["status"]),
        (&json!("Atelier du Nord"), &json!("customer"))
    );
}
