//! The fields of the objects of a tenant that lead to a record of another one.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::backups::{BACKUPS, go_back, join_as, put};
use crate::batches::{BATCH, open};
use crate::common::{Client, db, inside};
use crate::modules::{MODULES, change, files, module, refusal, why};
use crate::objects::{DEALS, add as add_object, close, field, id, object, ready, schema_of};
use crate::updates::update_of;

fn link(key: &str, name: &str, target: &str) -> Value {
    let mut link = field(key, name, "link");
    link["target"] = json!(target);
    link
}

async fn needs(recette: &Client, module: &str, name: &str, needs: &[&str]) {
    let path = format!("{MODULES}/{module}");
    recette.ok("PUT", &path, change(name, needs)).await;
}

/// « Compte » of an opportunity.
async fn account(recette: &Client) -> (String, Value) {
    needs(recette, "sales", "Ventes", &["base"]).await;
    let fields = schema_of(recette, "m_sales.deal").await;
    let link = link("account", "Compte", "accounts");
    let link = recette.ok("POST", &fields, link).await;
    (fields, link)
}

fn deal(name: &str, extended: Value) -> Value {
    json!({ "name": name, "assigned_user_id": null, "extended": extended })
}

async fn names(client: &Client, target: &str, query: &str) -> Vec<(String, bool)> {
    let path = format!("/schemas/links/{target}?{query}");
    let found = client.ok("GET", &path, Value::Null).await;
    let found = found.as_array().unwrap().iter();
    let told = |one: &Value| {
        let name = one["name"].as_str().unwrap().to_owned();
        (name, one["archived"].as_bool().unwrap())
    };
    found.map(told).collect()
}

#[sqlx::test(migrations = false)]
async fn a_field_leads_to_an_object_within_reach(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let fields = schema_of(&recette, "m_sales.deal").await;
    let to = |target: &str| link("account", "Compte", target);

    // Nothing of the base module without saying so.
    let answer = recette.send("POST", &fields, to("accounts")).await;
    assert_eq!(why(&answer), refusal(422, "target", "object_out_of_reach"));
    assert_eq!(answer.1["error"]["module"], "base");
    let (_, made) = account(&recette).await;
    assert_eq!(made["target"], "accounts");

    let mut several = link("others", "Autres", "accounts");
    several["multiple"] = json!(true);
    let mut text = field("others", "Autres", "text");
    text["target"] = json!("accounts");
    for (input, field, reason) in [
        (field("others", "Autres", "link"), "target", "link_mismatch"),
        (text, "target", "link_mismatch"),
        (several, "multiple", "single_link"),
        (to("nowhere"), "target", "unknown_object"),
        // A linked table has no page to go to.
        (to("accounts.addresses"), "target", "unknown_object"),
    ] {
        let mut input = input;
        input["key"] = json!("others");
        input["labels"] = json!({ "fr": "Autres" });
        let answer = recette.send("POST", &fields, input).await;
        assert_eq!(why(&answer), refusal(422, field, reason));
    }

    // To its own module too, even to itself.
    add_object(&recette, "sales", object("quote", "Devis", "Devis")).await;
    for (key, target) in [("quote", "m_sales.quote"), ("before", "m_sales.deal")] {
        recette.ok("POST", &fields, link(key, key, target)).await;
    }
    // Not to a module that its own does not need, nor the other way round.
    let support = module("support", "Support", &["sales"]);
    recette.ok("POST", MODULES, support).await;
    add_object(&recette, "support", object("ticket", "Ticket", "Tickets")).await;
    let answer = recette
        .send(
            "POST",
            &fields,
            link("ticket", "Ticket", "m_support.ticket"),
        )
        .await;
    assert_eq!(why(&answer), refusal(422, "target", "object_out_of_reach"));
    let tickets = schema_of(&recette, "m_support.ticket").await;
    recette
        .ok("POST", &tickets, link("deal", "Affaire", "m_sales.deal"))
        .await;

    // The base module never leads to another one, not even to itself, and a group
    // is not in a single module.
    let accounts = schema_of(&recette, "accounts").await;
    for target in ["m_sales.deal", "contacts"] {
        let answer = recette
            .send("POST", &accounts, link("deal", "Affaire", target))
            .await;
        assert_eq!(why(&answer), refusal(422, "type", "link_not_here"));
    }
    let site = field("site", "Site", "object");
    let site = recette.ok("POST", &fields, site).await;
    let nested = format!(
        "/schemas/{}/fields",
        site["nested_schema_id"].as_str().unwrap()
    );
    let answer = recette.send("POST", &nested, to("accounts")).await;
    assert_eq!(why(&answer), refusal(422, "type", "link_not_here"));

    // It can be asked for, and always leads to the same object.
    let one = format!("{fields}/{}", id(&made));
    let mut next = json!({ "labels": { "fr": "Client" }, "multiple": false, "required": true,
                           "position": made["position"] });
    let changed = recette.ok("PUT", &one, next.clone()).await;
    assert_eq!(changed["required"], true);
    assert_eq!(changed["target"], "accounts");
    next["multiple"] = json!(true);
    let answer = recette.send("PUT", &one, next.clone()).await;
    assert_eq!(why(&answer), refusal(422, "multiple", "single_link"));
    next["target"] = json!("contacts");
    assert_eq!(recette.status("PUT", &one, next).await, 422);

    // Its module cannot do without the base module any more, even once archived.
    recette
        .ok("POST", &format!("{one}/archive"), Value::Null)
        .await;
    let answer = recette
        .send("PUT", &format!("{MODULES}/sales"), change("Ventes", &[]))
        .await;
    assert_eq!(why(&answer), refusal(409, "needs.base", "module_in_use"));
    let uses = &answer.1["error"]["uses"];
    assert_eq!(uses, &json!([{ "field": { "fr": "Client" } }]));
    // Unused, it can go.
    assert_eq!(recette.status("DELETE", &one, Value::Null).await, 204);
    needs(&recette, "sales", "Ventes", &[]).await;
}

#[sqlx::test(migrations = false)]
async fn a_record_leads_to_another(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, _, recette) = ready(&db).await;
    account(&recette).await;
    // The tables linked to an object do the same.
    let lines = json!({ "object": "m_sales.deal", "key": "lines", "labels": { "fr": "Lignes" } });
    let path = format!("{MODULES}/sales/linked_tables");
    recette.ok("POST", &path, lines).await;
    let of_lines = schema_of(&recette, "m_sales.deal__lines").await;
    let person = link("person", "Personne", "contacts");
    recette.ok("POST", &of_lines, person).await;
    close(&recette).await;
    let durand = recette.create("Aciéries Durand", None).await;
    let morel = recette.create("Morel", None).await;

    // Found by name, whatever the accents.
    assert_eq!(names(&recette, "accounts", "").await.len(), 2);
    let found = names(&recette, "accounts", "search=ACIERIES").await;
    assert_eq!(found, [("Aciéries Durand".to_owned(), false)]);
    assert_eq!(names(&recette, "accounts", "search=zzz").await, []);
    for target in ["nowhere", "accounts.addresses"] {
        let path = format!("/schemas/links/{target}");
        assert_eq!(recette.status("GET", &path, Value::Null).await, 404);
    }

    let made = recette
        .ok("POST", DEALS, deal("Lyon", json!({ "account": durand })))
        .await;
    assert_eq!(made["extended"]["account"], json!(durand));
    let record = format!("{DEALS}/{}", id(&made));
    // Production is another tenant.
    let elsewhere = norelia.client.create("Ailleurs", None).await;
    let nobody = "01890000-0000-7000-8000-000000000000";
    for (value, reason) in [
        (json!(nobody), "unknown_record"),
        (json!("Durand"), "unknown_record"),
        (json!(12), "unknown_record"),
        (json!(elsewhere), "unknown_record"),
        // That of another object.
        (made["id"].clone(), "unknown_record"),
    ] {
        let body = deal("Brest", json!({ "account": value }));
        let answer = recette.send("POST", DEALS, body).await;
        assert_eq!(why(&answer), refusal(422, "extended.account", reason));
    }

    // Another one, then nothing: the history tells it.
    let mut version = made["version"].clone();
    let save = async |version: &Value, extended: Value| {
        let body = json!({ "version": version, "record": deal("Lyon", extended) });
        recette.send("PUT", &record, body).await
    };
    let next = save(&version, json!({ "account": morel })).await.1;
    version = next["version"].clone();
    let history = recette
        .ok("GET", &format!("{record}/history"), Value::Null)
        .await;
    // Its own columns first, then those of its properties.
    let change = history[0]["changes"].as_array().unwrap().last().unwrap();
    assert_eq!(change["before"]["x_account"], json!(durand), "{history}");
    assert_eq!(change["after"]["x_account"], json!(morel));

    // An archived one is no longer offered. It stays where it is.
    let away = async |account: &str| {
        let shown = format!("/accounts/{account}");
        let shown = recette.ok("GET", &shown, Value::Null).await;
        let version = json!({ "version": shown["version"] });
        recette
            .ok("POST", &format!("/accounts/{account}/archive"), version)
            .await;
    };
    away(&durand).await;
    away(&morel).await;
    assert_eq!(names(&recette, "accounts", "").await, []);
    let query = format!("ids={morel},{nobody}");
    let found = names(&recette, "accounts", &query).await;
    assert_eq!(found, [("Morel".to_owned(), true)]);
    let answer = save(&version, json!({ "account": durand })).await;
    assert_eq!(
        why(&answer),
        refusal(422, "extended.account", "linked_record_archived")
    );
    let body = json!({ "version": version,
                       "record": deal("Lyon Est", json!({ "account": morel })) });
    let kept = recette.ok("PUT", &record, body).await;
    assert_eq!(kept["extended"]["account"], json!(morel));
    let emptied = save(&kept["version"], json!({})).await.1;
    assert_eq!(emptied["extended"], json!({}));

    // In a line too, next to its field.
    let rows = format!("/linked/m_sales.deal__lines/{}", id(&made));
    let person = json!({ "contact": { "last_name": "Petit", "first_name": "Inès" } });
    let person = recette.ok("POST", "/contacts", person).await;
    let line = json!({ "extended": { "person": person["id"] } });
    recette.ok("POST", &rows, line).await;
    let line = json!({ "extended": { "person": durand } });
    let answer = recette.send("POST", &rows, line).await;
    assert_eq!(
        why(&answer),
        refusal(422, "extended.person", "unknown_record")
    );
    let found = names(&recette, "contacts", "search=petit").await;
    assert_eq!(found.len(), 1);
    assert!(found[0].0.contains("Inès"));
}

#[sqlx::test(migrations = false)]
async fn nobody_learns_the_name_of_what_they_do_not_see(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    account(&recette).await;
    let deals = ["m_sales:deal.read", "m_sales:deal.write"];
    let role = json!({ "name": "Ventes", "permissions": deals });
    let role = recette.ok("POST", "/roles", role).await;
    let ines = join_as(&recette, "ines", &role["id"]).await;
    // Those of their own accounts only.
    let all = [&deals[..], &["accounts.read"]].concat();
    let role = json!({ "name": "Siens", "permissions": all,
                       "scopes": { "accounts.read": "own" } });
    let role = recette.ok("POST", "/roles", role).await;
    let hugo = join_as(&recette, "hugo", &role["id"]).await;
    close(&recette).await;
    let durand = recette.create("Aciéries Durand", None).await;
    let made = recette
        .ok("POST", DEALS, deal("Lyon", json!({ "account": durand })))
        .await;
    let record = format!("{DEALS}/{}", id(&made));
    let query = format!("ids={durand}");
    for someone in [&ines, &hugo] {
        assert_eq!(names(someone, "accounts", "search=durand").await, []);
        assert_eq!(names(someone, "accounts", &query).await, []);
        let body = deal("Brest", json!({ "account": durand }));
        let answer = someone.send("POST", DEALS, body).await;
        assert_eq!(
            why(&answer),
            refusal(422, "extended.account", "unknown_record")
        );
        // The rest of a record can still be changed.
        let shown = someone.ok("GET", &record, Value::Null).await;
        assert_eq!(shown["extended"]["account"], json!(durand));
        let body = json!({ "version": shown["version"],
                           "record": deal("Lyon Sud", shown["extended"].clone()) });
        let kept = someone.ok("PUT", &record, body).await;
        assert_eq!(kept["extended"]["account"], json!(durand));
    }
}

#[sqlx::test(migrations = false)]
async fn links_go_to_production_and_to_copies(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette) = ready(&db).await;
    let claire = &norelia.client;
    let base = copy["version"]["number"].as_i64().unwrap();
    close(&recette).await;
    put(claire, &copy, base + 1).await;

    open(&recette).await;
    let (fields, _) = account(&recette).await;
    // Two objects that lead to each other, and one to itself.
    add_object(&recette, "sales", object("quote", "Devis", "Devis")).await;
    let quotes = schema_of(&recette, "m_sales.quote").await;
    for (fields, link) in [
        (&quotes, link("deal", "Affaire", "m_sales.deal")),
        (&quotes, link("person", "Personne", "contacts")),
        (&fields, link("quote", "Devis", "m_sales.quote")),
        (&fields, link("before", "Précédente", "m_sales.deal")),
    ] {
        recette.ok("POST", fields, link).await;
    }
    let contracts =
        json!({ "object": "accounts", "key": "contracts", "labels": { "fr": "Contrats" } });
    let path = format!("{MODULES}/sales/linked_tables");
    recette.ok("POST", &path, contracts).await;
    let of_contracts = schema_of(&recette, "m_sales.base__accounts__contracts").await;
    recette
        .ok("POST", &of_contracts, link("other", "Garant", "accounts"))
        .await;
    close(&recette).await;
    put(claire, &copy, base + 2).await;
    let kept = files(&pool, &norelia).await;
    let its = kept["modules/sales/schemas.fields.json"].as_str().unwrap();
    assert!(its.contains("\"target\": \"accounts\""), "{its}");

    // Far more accounts than a copy takes: the oldest are out of it.
    let first = claire.create("Le premier", None).await;
    let guarantor = claire.create("Le garant", None).await;
    let parent = claire.create("La maison mère", None).await;
    let lost = claire.create("Le perdu", None).await;
    let child = claire.create("La filiale", Some(&parent)).await;
    let person = json!({ "contact": { "last_name": "Petit", "first_name": "Inès" } });
    let person = claire.ok("POST", "/contacts", person).await;
    let alone = json!({ "contact": { "last_name": "Seul", "first_name": "Luc" } });
    let alone = claire.ok("POST", "/contacts", alone).await;
    let contract = json!({ "extended": { "other": guarantor } });
    let rows = format!("/linked/m_sales.base__accounts__contracts/{first}");
    claire.ok("POST", &rows, contract).await;
    let of = |account: &str| json!({ "account": account });
    let old = claire.ok("POST", DEALS, deal("Vieille", of(&child))).await;
    let mut extended = of(&first);
    extended["before"] = old["id"].clone();
    let lyon = claire.ok("POST", DEALS, deal("Lyon", extended)).await;
    let quote = deal(
        "Devis",
        json!({ "deal": lyon["id"], "person": person["id"] }),
    );
    let quote = claire.ok("POST", "/records/sales/quote", quote).await;
    let mut extended = lyon["extended"].clone();
    extended["quote"] = quote["id"].clone();
    let body = json!({ "version": lyon["version"], "record": deal("Lyon", extended) });
    let lyon = claire
        .ok("PUT", &format!("{DEALS}/{}", id(&lyon)), body)
        .await;
    crowd(&pool, id(&old)).await;

    let second = norelia.copy(norelia.input("Essais")).await;
    let essais = norelia.within(&second);
    // What the sample leads to is there, however far.
    let copied = essais
        .ok("GET", &format!("{DEALS}/{}", id(&lyon)), Value::Null)
        .await;
    assert_eq!(copied["extended"], lyon["extended"], "{copied}");
    let there = async |path: String| essais.status("GET", &path, Value::Null).await;
    for account in [&first, &guarantor, &child, &parent] {
        assert_eq!(there(format!("/accounts/{account}")).await, 200);
    }
    assert_eq!(there(format!("/accounts/{lost}")).await, 404);
    assert_eq!(there(format!("{DEALS}/{}", id(&old))).await, 200);
    assert_eq!(there(format!("/contacts/{}", id(&person))).await, 200);
    assert_eq!(there(format!("/contacts/{}", id(&alone))).await, 404);
    // Without what tells who they are.
    let query = format!("ids={}", id(&person));
    let told = names(&essais, "contacts", &query).await;
    assert!(!told[0].0.contains("Petit"), "{told:?}");

    // Back to before the links, then forward again.
    let backups = claire.ok("GET", BACKUPS, Value::Null).await;
    go_back(claire, &backups[0]).await;
    let made = claire.ok("POST", DEALS, deal("Lyon", json!({}))).await;
    assert_eq!(made["extended"], json!({}));
    put(claire, &copy, base + 2).await;
    let body = deal("Lyon", of(&child));
    let answer = claire.send("POST", DEALS, body).await;
    // The account went with the backup.
    assert_eq!(
        why(&answer),
        refusal(422, "extended.account", "unknown_record")
    );

    // Given up, a new one leaves nothing.
    open(&recette).await;
    recette
        .ok("POST", &fields, link("payer", "Payeur", "accounts"))
        .await;
    recette.ok("DELETE", BATCH, Value::Null).await;
    let shown = recette.ok("GET", "/schemas", Value::Null).await;
    assert!(!shown.to_string().contains("payer"));
}

/// More accounts and opportunities than a copy takes, all of them later. This
/// old one is out of the latest.
async fn crowd(pool: &PgPool, old: &str) {
    let database = inside(pool, "Norélia").await;
    let mut tx = database.begin().await.unwrap();
    for query in [
        "SELECT set_config('app.actor', 'migration', true),
                set_config('app.operation_id', gen_random_uuid()::text, true)",
        "INSERT INTO accounts.accounts (id, name, status, created_at)
         SELECT gen_random_uuid(), 'Compte ' || i, 'customer', now() + interval '1 hour'
         FROM generate_series(1, 1000) i",
        "INSERT INTO m_sales.deal (id, name, created_at)
         SELECT gen_random_uuid(), 'Affaire ' || i, now() + interval '1 hour'
         FROM generate_series(1, 999) i",
        "UPDATE m_sales.deal SET created_at = created_at + interval '2 hours'
         WHERE name = 'Lyon'",
    ] {
        sqlx::query(query).execute(&mut *tx).await.unwrap();
    }
    let latest: bool = sqlx::query_scalar(
        "SELECT $1::uuid IN (SELECT id FROM m_sales.deal ORDER BY created_at DESC, id LIMIT 1000)",
    )
    .bind(old)
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    assert!(!latest);
    tx.commit().await.unwrap();
}

#[sqlx::test(migrations = false)]
async fn what_comes_with_a_module_leads_to_what_does_too(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette) = ready(&db).await;
    let claire = &norelia.client;
    let (fields, made) = account(&recette).await;
    // Asked from people, never from the module: it knows of no account.
    let required = json!({ "labels": { "fr": "Compte" }, "multiple": false, "required": true,
                           "position": made["position"] });
    recette
        .ok("PUT", &format!("{fields}/{}", id(&made)), required)
        .await;
    add_object(&recette, "sales", object("plan", "Formule", "Formules")).await;
    recette
        .ok("POST", &fields, link("plan", "Formule", "m_sales.plan"))
        .await;
    recette
        .ok("POST", &fields, link("next", "Suivante", "m_sales.deal"))
        .await;
    let of = |object: &str| format!("{MODULES}/sales/objects/{object}/reference");
    let data = |name: &str, extended: Value| json!({ "name": name, "extended": extended });
    let plan = recette
        .ok("POST", &of("plan"), data("Essentiel", json!({})))
        .await;
    let other = recette
        .ok("POST", &of("plan"), data("Complet", json!({})))
        .await;
    let nobody = json!("01890000-0000-7000-8000-000000000000");
    for (key, value) in [
        ("account", &nobody),
        ("plan", &nobody),
        // That of another object.
        ("next", &plan["record_id"]),
    ] {
        let mut extended = json!({});
        extended[key] = value.clone();
        let answer = recette.send("POST", &of("deal"), data("A", extended)).await;
        let field = format!("extended.{key}");
        assert_eq!(why(&answer), refusal(422, &field, "not_reference"));
    }
    let second = recette
        .ok(
            "POST",
            &of("deal"),
            data("Seconde", json!({ "plan": plan["record_id"] })),
        )
        .await;
    let first = data(
        "Première",
        json!({ "plan": plan["record_id"], "next": second["record_id"] }),
    );
    let first = recette.ok("POST", &of("deal"), first).await;
    // It is relied on.
    let one = |object: &str, one: &Value| format!("{}/{}", of(object), id(one));
    let answer = recette
        .send("DELETE", &one("deal", &second), Value::Null)
        .await;
    assert_eq!(why(&answer), refusal(409, "-", "reference_linked"));
    assert_eq!(answer.1["error"]["name"], "Première");

    // In production, all of them at once.
    close(&recette).await;
    put(claire, &copy, 2).await;
    let record = |one: &Value| format!("{DEALS}/{}", one["record_id"].as_str().unwrap());
    let shown = claire.ok("GET", &record(&first), Value::Null).await;
    assert_eq!(shown["extended"], first["extended"]);

    // A correction tells names.
    open(&recette).await;
    let next = data(
        "Première",
        json!({ "plan": other["record_id"], "next": second["record_id"] }),
    );
    recette.ok("PUT", &one("deal", &first), next).await;
    close(&recette).await;
    let shown = claire.ok("GET", &update_of(&copy), Value::Null).await;
    let corrected = &shown["deliveries"][0]["corrected"][0]["fields"][0];
    assert_eq!(corrected["before"], "Essentiel", "{shown}");
    assert_eq!(corrected["after"], "Complet");
    put(claire, &copy, 3).await;
    let shown = claire.ok("GET", &record(&first), Value::Null).await;
    assert_eq!(shown["extended"]["plan"], other["record_id"]);

    // A new environment has them, and what people linked to them.
    let account = claire.create("Aciéries Durand", None).await;
    let mine = json!({ "account": account, "plan": plan["record_id"] });
    let mine = claire.ok("POST", DEALS, deal("Lyon", mine)).await;
    let third = norelia.copy(norelia.input("Essais")).await;
    let essais = norelia.within(&third);
    let shown = essais
        .ok("GET", &format!("{DEALS}/{}", id(&mine)), Value::Null)
        .await;
    assert_eq!(shown["extended"], mine["extended"], "{shown}");
    let query = format!("ids={}", plan["record_id"].as_str().unwrap());
    let told = names(&essais, "m_sales.plan", &query).await;
    assert_eq!(told, [("Essentiel".to_owned(), false)]);
}
