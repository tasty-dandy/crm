//! Files that fill fields that name members of the company, or its teams.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::backups::join;
use crate::batches::open;
use crate::common::inside;
use crate::imports::{IMPORTS, PRODUCT, Shop, catalogue, column, counts, row, run_path};
use crate::objects::{field, id, schema_of};
use crate::removal::{ended_batch, get};

/// Hugo is in the team « Ventes », and Max in « Support ».
struct Staff {
    shop: Shop,
    import: Value,
    hugo: Value,
    /// Ids of the teams, and of the profiles of those who are there.
    teams: [Value; 2],
    profiles: [Value; 2],
}

fn csv(rows: &[&str]) -> Vec<u8> {
    format!(
        "Désignation;Référence;Vendeur;Équipe\n{}\n",
        rows.join("\n")
    )
    .into_bytes()
}

impl Staff {
    async fn ready(pool: &PgPool) -> Self {
        let (shop, _) = Shop::ready(pool).await;
        let claire = &shop.claire;
        open(claire).await;
        let role = json!({ "name": "Vente", "permissions": ["m_shop:product.read"] });
        let role = claire.ok("POST", "/roles", role).await;
        let mut all = Vec::new();
        for name in ["Ventes", "Support"] {
            let team = claire.ok("POST", "/teams", json!({ "name": name })).await;
            let profile = json!({ "name": name, "role_id": role["id"], "team_id": team["id"] });
            let profile = claire.ok("POST", "/profiles", profile).await;
            all.push((team["id"].clone(), profile["id"].clone()));
        }
        let [sales, support] = <[_; 2]>::try_from(all).unwrap();
        let hugo = join(claire, "hugo", &sales.1).await;
        join(claire, "max", &support.1).await;
        let fields = schema_of(claire, "m_shop.product").await;
        let to = |key: &str, name: &str, target: &str| {
            let mut field = field(key, name, "link");
            field["target"] = json!(target);
            field
        };
        let mut seller = to("seller", "Vendeur", "user");
        seller["among_team"] = sales.0.clone();
        let mut helpers = to("helpers", "Renforts", "user");
        helpers["multiple"] = json!(true);
        for one in [seller, to("team", "Équipe", "team"), helpers] {
            claire.ok("POST", &fields, one).await;
        }
        ended_batch(claire).await;
        let mut import = catalogue();
        import["name"] = json!("Vendeurs");
        import["columns"] = json!([
            column("Désignation", "name", json!({})),
            column("Référence", "extended.reference", json!({})),
            column("Vendeur", "extended.seller", json!({ "by": "email" })),
            column("Équipe", "extended.team", json!({ "by": "name" })),
        ]);
        let import = claire.ok("POST", IMPORTS, import).await;
        Self {
            import,
            hugo: get(&hugo, "/auth/me").await["user"]["id"].clone(),
            teams: [sales.0, support.0],
            profiles: [sales.1, support.1],
            shop,
        }
    }

    async fn send(&self, trial: bool, rows: &[&str]) -> Value {
        self.shop.send(&self.import, trial, csv(rows)).await
    }
}

#[sqlx::test(migrations = false)]
async fn a_member_is_told_by_their_email_and_a_team_by_its_name(pool: PgPool) {
    let it = Staff::ready(&pool).await;
    let claire = &it.shop.claire;
    let rows = ["Chaise;CH-1;Hugo@Example.com;ventes"];
    let run = it.send(true, &rows).await;
    assert_eq!(counts(&run), [1, 0, 0, 0], "{run}");
    let path = format!("{}/preview/rows/2", run_path(&run));
    let shown = get(claire, &path).await;
    let told = |name: &str| {
        let mut fields = shown["fields"].as_array().unwrap().iter();
        fields.find(|one| one["field"] == name).unwrap()["after"].clone()
    };
    assert_eq!(
        told("extended.seller"),
        json!({ "id": it.hugo, "name": "hugo" })
    );
    assert_eq!(
        told("extended.team"),
        json!({ "id": it.teams[0], "name": "Ventes" })
    );

    let run = it.send(false, &rows).await;
    assert_eq!(counts(&run), [1, 0, 0, 0]);
    let chair = it.shop.product("Chaise").await;
    assert_eq!(chair["extended"]["seller"], it.hugo);
    assert_eq!(chair["extended"]["team"], it.teams[0]);
    let run = it.send(false, &rows).await;
    assert_eq!(counts(&run), [0, 0, 1, 0]);
}

#[sqlx::test(migrations = false)]
async fn a_field_with_several_people_is_not_offered(pool: PgPool) {
    let it = Staff::ready(&pool).await;
    let claire = &it.shop.claire;
    let objects = get(claire, "/imports/objects").await;
    let mut objects = objects.as_array().unwrap().iter();
    let product = objects.find(|one| one["name"] == PRODUCT).unwrap();
    let fields = product["fields"].as_array().unwrap();
    let by = |name: &str| {
        let field = fields.iter().find(|one| one["field"] == name)?;
        Some(field["by"][0]["key"].clone())
    };
    assert_eq!(by("extended.seller"), Some(json!("email")));
    assert_eq!(by("extended.team"), Some(json!("name")));
    assert_eq!(by("extended.helpers"), None);
    // A new file finds where they go by itself.
    let read = format!("{IMPORTS}/read?object={PRODUCT}");
    let file = csv(&["Chaise;CH-1;hugo@example.com;Ventes"]);
    let (_, shown) = claire.upload(&read, file).await;
    let proposed = &shown["columns"][2]["proposed"];
    assert_eq!(
        (&proposed["field"], &proposed["by"]),
        (&json!("extended.seller"), &json!("email"))
    );
}

#[sqlx::test(migrations = false)]
async fn who_cannot_be_named_is_refused_then_corrected(pool: PgPool) {
    let it = Staff::ready(&pool).await;
    let claire = &it.shop.claire;
    let run = it
        .send(
            false,
            &[
                "Chaise;CH-1;eve@example.com;Achats",
                "Table;TA-1;max@example.com;Support",
                "Lampe;LA-1;hugo;",
            ],
        )
        .await;
    assert_eq!(counts(&run), [0, 0, 0, 3]);
    let nobody = |who: &str| {
        format!("Vendeur : aucun membre actif de l'entreprise n'a l'adresse e-mail « {who} »")
    };
    assert_eq!(
        it.shop.refused(&run).await,
        [
            row(
                2,
                &[
                    &nobody("eve@example.com"),
                    "Équipe : aucune équipe ne s'appelle « Achats »"
                ]
            ),
            row(
                3,
                &["Vendeur : cette personne n'est pas dans l'équipe de ce champ"]
            ),
            row(4, &[&nobody("hugo")]),
        ]
    );
    let path = format!("{}/refusals/rows/2", run_path(&run));
    let cells = json!({ "Vendeur": "hugo@example.com", "Équipe": "Support" });
    let settled = claire.ok("PUT", &path, json!({ "cells": cells })).await;
    assert_eq!(settled["entered"], true, "{settled}");
    let chair = it.shop.product("Chaise").await;
    assert_eq!(chair["extended"]["seller"], it.hugo);
    assert_eq!(chair["extended"]["team"], it.teams[1]);
}

#[sqlx::test(migrations = false)]
async fn who_left_the_team_stays_and_who_left_the_company_is_not_named(pool: PgPool) {
    let it = Staff::ready(&pool).await;
    let chair = "Chaise;CH-1;hugo@example.com;";
    it.send(false, &[chair]).await;
    let inside = inside(&pool, "Recette").await;
    let change = async |query: &str, value: &Value| {
        let value: uuid::Uuid = value.as_str().unwrap().parse().unwrap();
        let hugo: uuid::Uuid = it.hugo.as_str().unwrap().parse().unwrap();
        let query = sqlx::query(sqlx::AssertSqlSafe(query.to_owned()));
        let done = query.bind(hugo).bind(value).execute(&inside).await;
        assert_eq!(done.unwrap().rows_affected(), 1);
    };
    let team = "UPDATE kernel.members SET profile_id = $2 WHERE user_id = $1";
    change(team, &it.profiles[1]).await;
    let run = it
        .send(false, &[chair, "Table;TA-1;hugo@example.com;"])
        .await;
    assert_eq!(counts(&run), [0, 0, 1, 1]);
    assert_eq!(
        it.shop.refused(&run).await,
        [row(
            3,
            &["Vendeur : cette personne n'est pas dans l'équipe de ce champ"]
        )]
    );

    change(team, &it.profiles[0]).await;
    let gone = "UPDATE kernel.members SET active = false WHERE user_id = $1 AND $2 IS NOT NULL";
    change(gone, &it.profiles[0]).await;
    let run = it.send(false, &["Table;TA-1;hugo@example.com;"]).await;
    assert_eq!(counts(&run), [0, 0, 0, 1]);
}
