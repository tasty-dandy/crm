//! The cells of the globe that a tenant works with, where its addresses are, and the sets of
//! zones that it brings.

use axum::http::StatusCode;
use crm_kernel::events::Dispatcher;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::batches::{norelia, open};
use crate::common::{Client, app, client, db, db_of, inside, registry};
use crate::modules::{refusal, why};
use crate::objects::id;

const GRID: &str = "/territories/grid";

#[sqlx::test(migrations = false)]
async fn a_tenant_chooses_its_cells(pool: PgPool) {
    let db = db(&pool).await;
    let client = client(&db, &app(&db), "Tenant").await;
    let grid = client.ok("GET", GRID, Value::Null).await;
    assert_eq!(grid["chosen"], json!({ "largest": 4, "smallest": 9 }));
    assert_eq!(grid["computing"], Value::Null);
    assert_eq!(grid["save"]["key"], "save");
    assert_eq!(grid["save"]["off"], Value::Null);
    let levels = grid["levels"].as_array().unwrap();
    let areas: Vec<_> = (levels.iter())
        .map(|one| {
            (
                one["level"].as_i64().unwrap(),
                one["area"].as_f64().unwrap(),
            )
        })
        .map(|(level, area)| (level, (area * 10.0).round() / 10.0))
        .collect();
    let known = [12393.4, 1770.3, 252.9, 36.1, 5.2, 0.7, 0.1];
    assert_eq!(areas, (3..=9).zip(known).collect::<Vec<_>>());

    let wanted = json!({ "largest": 5, "smallest": 8 });
    let kept = client.ok("PUT", GRID, wanted.clone()).await;
    assert_eq!(kept["chosen"], wanted);
    client.ok("PUT", GRID, wanted.clone()).await;
    assert_eq!(client.ok("GET", GRID, Value::Null).await["chosen"], wanted);
    // Told once: the second time, nothing changed.
    let told: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM kernel.events WHERE kind = 'territory_grid.updated'",
    )
    .fetch_one(&inside(&pool, "Tenant").await)
    .await
    .unwrap();
    assert_eq!(told, 1);

    for (largest, smallest, field, reason) in [
        (8, 5, "smallest", "levels_reversed"),
        (2, 8, "largest", "level_out_of_range"),
        (4, 10, "smallest", "level_out_of_range"),
    ] {
        let wrong = json!({ "largest": largest, "smallest": smallest });
        let (status, refused) = client.send("PUT", GRID, wrong).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{refused}");
        assert_eq!(refused["error"]["field"], field);
        assert_eq!(refused["error"]["reason"], reason);
    }
    assert_eq!(client.ok("GET", GRID, Value::Null).await["chosen"], wanted);
}

/// The database finds the larger cells by itself, as the program does.
#[sqlx::test(migrations = false)]
async fn larger_cells_are_found_by_their_code(pool: PgPool) {
    let db = db(&pool).await;
    client(&db, &app(&db), "Tenant").await;
    let found: Vec<(i32, String)> = sqlx::query_as(
        "SELECT level, to_hex(territories.parent(x'0891ac2c463bffff'::bit(64)::bigint, level))
         FROM generate_series(4, 9) level ORDER BY level",
    )
    .fetch_all(&inside(&pool, "Tenant").await)
    .await
    .unwrap();
    let cell: h3o::CellIndex = "891ac2c463bffff".parse().unwrap();
    for (level, parent) in found {
        let level = h3o::Resolution::try_from(u8::try_from(level).unwrap()).unwrap();
        assert_eq!(parent, cell.parent(level).unwrap().to_string());
    }
}

const SETS: &str = "/territories/zone-sets";
const FILES: &str = "/territories/zone-files";

async fn account(client: &Client, name: &str) -> String {
    let account = json!({ "name": name, "status": "prospect", "extended": {} });
    id(&client.ok("POST", "/accounts", account).await).to_owned()
}

fn address(changes: Value) -> Value {
    let mut all = json!({ "kind": "billing", "line1": "1 place Royale", "line2": null,
                          "postal_code": "44000", "city": "Nantes", "country": "FR" });
    let all_fields = all.as_object_mut().unwrap();
    all_fields.extend(changes.as_object().unwrap().clone());
    all
}

/// Of the only address of this account, as the territory tells it.
async fn told(client: &Client, account: &str) -> Value {
    let path = format!("/territories/records/account/{account}");
    client.ok("GET", &path, Value::Null).await[0].clone()
}

#[sqlx::test(migrations = false)]
async fn an_address_is_in_the_cells_of_its_position(pool: PgPool) {
    let registry = registry();
    let db = db_of(&pool, &registry).await;
    let client = client(&db, &app(&db), "Tenant").await;
    let acme = account(&client, "ACME").await;
    let path = format!("/accounts/{acme}/addresses");
    let made = client.ok("POST", &path, address(json!({}))).await;
    let path = format!("{path}/{}", id(&made));
    // Without a position, all goes as before.
    let before = told(&client, &acme).await;
    assert_eq!(
        (&before["latitude"], &before["cells"]),
        (&Value::Null, &json!([]))
    );

    let here = json!({ "latitude": 47.2184, "longitude": -1.5536 });
    let kept = client.ok("PUT", &path, address(here)).await;
    assert_eq!(kept["is_position_outdated"], false);
    let there = told(&client, &acme).await;
    let levels = |place: &Value| -> Vec<i64> {
        let cells = place["cells"].as_array().unwrap().iter();
        cells.map(|one| one["level"].as_i64().unwrap()).collect()
    };
    assert_eq!(levels(&there), [4, 5, 6, 7, 8, 9]);
    let company = inside(&pool, "Tenant").await;
    let stored = async || -> Vec<String> {
        sqlx::query_scalar("SELECT to_hex(cell) FROM territories.positions")
            .fetch_all(&company)
            .await
            .unwrap()
    };
    assert_eq!(
        stored().await,
        [there["cells"][5]["cell"].as_str().unwrap()]
    );

    // Written otherwise, it stays there until someone looks at it.
    let moved = json!({ "line1": "2 rue Crébillon" });
    let kept = client.ok("PUT", &path, address(moved.clone())).await;
    assert_eq!(
        (&kept["latitude"], &kept["is_position_outdated"]),
        (&json!(47.2184), &json!(true))
    );
    assert_eq!(told(&client, &acme).await, there);

    // Other levels: the cells follow behind.
    let grid = json!({ "largest": 5, "smallest": 7 });
    let now = client.ok("PUT", GRID, grid).await;
    assert_eq!(now["computing"], json!({ "done": 0, "total": 1 }));
    registry.dispatcher(db.clone()).run_pending().await.unwrap();
    let now = client.ok("GET", GRID, Value::Null).await;
    assert_eq!(now["computing"], Value::Null);
    assert_eq!(
        stored().await,
        [there["cells"][3]["cell"].as_str().unwrap()]
    );

    let mut half = moved.clone();
    half["latitude"] = json!(47.0);
    let answer = client.send("PUT", &path, address(half)).await;
    assert_eq!(why(&answer), refusal(422, "longitude", "required"));
    let mut none = moved;
    none["is_position_outdated"] = json!(false);
    client.ok("PUT", &path, address(none)).await;
    assert!(stored().await.is_empty());
    let unknown = "/territories/records/account/00000000-0000-0000-0000-000000000000";
    assert_eq!(client.status("GET", unknown, Value::Null).await, 404);
}

fn square(code: &str, name: &str, people: i64, (west, south): (f64, f64), side: f64) -> Value {
    let (east, north) = (west + side, south + side);
    json!({ "type": "Feature",
            "properties": { "code": code, "nom": name, "people": people },
            "geometry": { "type": "Polygon", "coordinates": [[
                [west, south], [east, south], [east, north], [west, north], [west, south]]] } })
}

fn file(features: &[Value]) -> Vec<u8> {
    let all = json!({ "type": "FeatureCollection", "features": features });
    all.to_string().into_bytes()
}

/// Two towns next to each other, a district inside the first one, and a garden.
fn towns() -> Vec<Value> {
    vec![
        square("44000", "Nantes", 320_000, (-1.6, 47.2), 0.1),
        square("44300", "Carquefou", 20_000, (-1.5, 47.2), 0.1),
        square("44100", "Chantenay", 30_000, (-1.6, 47.2), 0.05),
        square("44999", "Jardin", 0, (-1.2, 47.2), 0.0001),
    ]
}

struct Company {
    client: Client,
    work: Dispatcher,
}

impl Company {
    async fn ready(pool: &PgPool) -> Self {
        let registry = registry();
        let db = db_of(pool, &registry).await;
        let client = client(&db, &app(&db), "Tenant").await;
        let grid = json!({ "largest": 5, "smallest": 7 });
        client.ok("PUT", GRID, grid).await;
        Self {
            client,
            work: registry.dispatcher(db),
        }
    }

    async fn bring(&self, query: &str, features: &[Value]) -> Value {
        let path = format!("{FILES}?{query}");
        let (status, sent) = self.client.upload(&path, file(features)).await;
        assert_eq!(status, 201, "{sent}");
        self.work.run_pending().await.unwrap();
        self.draft(&sent).await
    }

    async fn draft(&self, file: &Value) -> Value {
        let path = format!("{FILES}/{}", id(file));
        self.client.ok("GET", &path, Value::Null).await
    }

    async fn change(&self, file: &Value, changes: Value) -> Value {
        let columns = file["columns"].as_array().unwrap().iter().map(|one| {
            let mut one = one.clone();
            one.as_object_mut().unwrap().remove("key");
            one
        });
        let mut input = json!({ "name": file["name"], "source": file["source"],
                                "notice": file["notice"], "smallest_wins": file["smallest_wins"],
                                "columns": columns.collect::<Vec<_>>() });
        let fields = input.as_object_mut().unwrap();
        fields.extend(changes.as_object().unwrap().clone());
        let path = format!("{FILES}/{}", id(file));
        self.client.ok("PUT", &path, input).await
    }

    async fn save(&self, file: &Value) -> Value {
        let path = format!("{FILES}/{}/save", id(file));
        self.client.ok("POST", &path, Value::Null).await
    }

    async fn zones(&self, set: &Value) -> Vec<(String, String)> {
        let path = format!("{SETS}/{}/zones", id(set));
        let page = self.client.ok("GET", &path, Value::Null).await;
        let items = page["items"].as_array().unwrap().iter();
        let told = |one: &Value, key: &str| one[key].as_str().unwrap().to_owned();
        items
            .map(|one| (told(one, "code"), told(one, "title")))
            .collect()
    }

    /// Code of the zone of this place.
    async fn at(&self, latitude: f64, longitude: f64) -> Value {
        let path = format!("/territories/place?latitude={latitude}&longitude={longitude}");
        let place = self.client.ok("GET", &path, Value::Null).await;
        place["zones"][0]["code"].clone()
    }
}

#[sqlx::test(migrations = false)]
async fn a_file_of_contours_becomes_a_set_of_zones(pool: PgPool) {
    let company = Company::ready(&pool).await;
    let client = &company.client;
    let all = client.ok("GET", SETS, Value::Null).await;
    assert_eq!(
        (&all["sets"], &all["bring"]["off"]),
        (&json!([]), &Value::Null)
    );

    let (status, refused) = client
        .upload(&format!("{FILES}?name=a.zip"), b"PK".to_vec())
        .await;
    assert_eq!(
        (status.as_u16(), &refused["error"]["reason"]),
        (422, &json!("not_geojson"))
    );

    let draft = company
        .bring("name=Codes%20postaux.geojson", &towns())
        .await;
    assert_eq!(draft["name"], "Codes postaux");
    let roles: Vec<_> = (draft["columns"].as_array().unwrap().iter())
        .map(|one| {
            (
                one["source"].as_str().unwrap(),
                one["role"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        roles,
        [
            ("code", "identifier"),
            ("nom", "title"),
            ("people", "property")
        ]
    );
    assert_eq!(draft["computing"], Value::Null);
    // The garden has the centre of no cell, and nobody said who has the district.
    assert_eq!(
        draft["problems"],
        json!({ "too_small": 1, "overlapping": 2 })
    );
    assert_eq!(
        (&draft["ready"], &draft["overlapping"]),
        (&json!(1), &json!(1))
    );
    let pair = &draft["overlaps"][0];
    assert_eq!(pair["labels"], json!(["Nantes", "Chantenay"]));
    let all = client.ok("GET", SETS, Value::Null).await;
    assert_eq!(all["drafts"][0]["name"], "Codes postaux");

    // Either one by one, or the smallest one each time.
    let chosen = json!({ "winners": [[pair["second"], pair["first"]]], "source": "La Poste" });
    let changed = company.change(&draft, chosen).await;
    assert_eq!(changed["problems"], json!({ "too_small": 1 }));
    assert_eq!(changed["overlaps"][0]["wins"], pair["second"]);
    let changed = company
        .change(&changed, json!({ "smallest_wins": true }))
        .await;
    assert_eq!(changed["ready"], 3);

    let set = company.save(&changed).await;
    assert_eq!(
        (&set["key"], &set["zones"]),
        (&json!("codes_postaux"), &json!(3))
    );
    assert_eq!(set["source"], "La Poste");
    let zones = company.zones(&set).await;
    let codes: Vec<_> = zones.iter().map(|(code, _)| code.as_str()).collect();
    assert_eq!(codes, ["44000", "44100", "44300"]);
    assert_eq!(company.at(47.28, -1.52).await, "44000");
    assert_eq!(company.at(47.22, -1.58).await, "44100");
    assert_eq!(company.at(47.25, -1.45).await, "44300");
    assert_eq!(company.at(48.85, 2.35).await, Value::Null);

    // What the map shows, near and from far.
    let file = set["file_id"].as_str().unwrap();
    let near = "west=-1.7&south=47.1&east=-1.1&north=47.4";
    let drawn = client
        .ok("GET", &format!("{FILES}/{file}/cells?{near}"), Value::Null)
        .await;
    assert_eq!(
        (&drawn["level"], drawn["zones"].as_array().unwrap().len()),
        (&json!(7), 3)
    );
    let contours = client
        .ok(
            "GET",
            &format!("{FILES}/{file}/contours?{near}"),
            Value::Null,
        )
        .await;
    assert_eq!(contours["zones"].as_array().unwrap().len(), 4);
    let world = "west=-180&south=-85&east=180&north=85";
    client
        .ok("GET", &format!("{FILES}/{file}/cells?{world}"), Value::Null)
        .await;

    // Other levels: the zones stay until the new cells are there.
    client
        .ok("PUT", GRID, json!({ "largest": 5, "smallest": 8 }))
        .await;
    assert_eq!(company.at(47.22, -1.58).await, "44100");
    let now = client.ok("GET", SETS, Value::Null).await;
    assert!(now["sets"][0]["computing"].is_object());
    company.work.run_pending().await.unwrap();
    let now = client.ok("GET", SETS, Value::Null).await;
    assert_eq!(now["sets"][0]["computing"], Value::Null);
    assert_eq!(company.at(47.22, -1.58).await, "44100");
    assert_eq!(company.at(47.25, -1.45).await, "44300");
}

#[sqlx::test(migrations = false)]
async fn a_new_version_keeps_the_zones_with_the_same_code(pool: PgPool) {
    let company = Company::ready(&pool).await;
    let client = &company.client;
    let mut towns = towns();
    towns.truncate(2);
    let draft = company.bring("name=Towns.json", &towns).await;
    let set = company.save(&draft).await;
    let page = client
        .ok("GET", &format!("{SETS}/{}/zones", id(&set)), Value::Null)
        .await;
    let nantes = page["items"][0]["id"].clone();

    // One that changes its name, one that goes, and a new one.
    towns[0]["properties"]["nom"] = json!("Nantes Métropole");
    towns[1] = square("44230", "Saint-Sébastien", 27_000, (-1.5, 47.1), 0.1);
    let next = company
        .bring(&format!("name=2028.json&set={}", id(&set)), &towns)
        .await;
    assert_eq!(next["name"], "Towns");
    assert_eq!(
        next["changes"],
        json!({ "added": 1, "changed": 1, "gone": 1, "gone_labels": ["Carquefou"] })
    );
    // Nothing changes before someone saves it.
    assert_eq!(company.zones(&set).await[1].0, "44300");
    company.save(&next).await;
    let zones = company.zones(&set).await;
    assert_eq!(
        zones[0],
        ("44000".to_owned(), "Nantes Métropole".to_owned())
    );
    assert_eq!(zones[1].0, "44230");
    let page = client
        .ok("GET", &format!("{SETS}/{}/zones", id(&set)), Value::Null)
        .await;
    assert_eq!(page["items"][0]["id"], nantes);
    assert_eq!(company.at(47.25, -1.45).await, Value::Null);

    // The former file is erased behind, and a draft that is thrown away too.
    let other = company
        .bring(&format!("name=2029.json&set={}", id(&set)), &towns)
        .await;
    client
        .ok("DELETE", &format!("{FILES}/{}", id(&other)), Value::Null)
        .await;
    company.work.run_pending().await.unwrap();
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM territories.zone_files")
        .fetch_one(&inside(&pool, "Tenant").await)
        .await
        .unwrap();
    assert_eq!(left, 1);
}

#[sqlx::test(migrations = false)]
async fn what_a_zone_says_is_known_of_its_accounts(pool: PgPool) {
    let company = Company::ready(&pool).await;
    let client = &company.client;
    let draft = company.bring("name=Towns.json", &towns()[..2]).await;
    let set = company.save(&draft).await;
    let accounts = [("Ouest", -1.55), ("Est", -1.45), ("Ailleurs", 2.35)];
    let mut ids = Vec::new();
    for (name, longitude) in accounts {
        let acme = account(client, name).await;
        let here = json!({ "latitude": 47.25, "longitude": longitude, "is_primary": true });
        let path = format!("/accounts/{acme}/addresses");
        client.ok("POST", &path, address(here)).await;
        ids.push(acme);
    }
    let path = format!(
        "/views/account/measures?ids={}&columns=zone.towns.nom,zone.towns.people",
        ids.join(",")
    );
    let known = client.ok("GET", &path, Value::Null).await;
    let west = json!({ "zone.towns.nom": "Nantes", "zone.towns.people": 320_000 });
    assert_eq!(known[&ids[0]], west);
    assert_eq!(known[&ids[2]]["zone.towns.nom"], Value::Null);

    // Lists are filtered and sorted with it, and guards read it.
    let names = async |query: &str| -> Vec<String> {
        let page = client
            .ok("GET", &format!("/accounts?{query}"), Value::Null)
            .await;
        let items = page["items"].as_array().unwrap().iter();
        let name = |one: &Value| one["name"].as_str().unwrap().to_owned();
        items.map(name).collect()
    };
    assert_eq!(names("zone.towns.nom=Carquefou").await, ["Est"]);
    let sorted = names("sort=zone.towns.people").await;
    assert_eq!(sorted, ["Est", "Ouest", "Ailleurs"]);
    let guard = json!({ "key": "big_town", "labels": { "fr": "Grande ville" }, "object": "account",
        "definition": { "matching": "all", "conditions": [
            { "type": "field", "field": "zone.towns.people", "is": "above", "value": 100_000 }] } });
    let guard = client.ok("POST", "/guards", guard).await;
    assert_eq!(names("guard=big_town").await, ["Ouest"]);

    // So the set stays, and the property too.
    let path = format!("{SETS}/{}", id(&set));
    let (status, refused) = client.send("DELETE", &path, Value::Null).await;
    assert_eq!(status, 409, "{refused}");
    let next = company
        .bring(&format!("name=b.json&set={}", id(&set)), &towns()[..2])
        .await;
    let columns = next["columns"].as_array().unwrap()[..2].to_vec();
    let less: Vec<Value> = (columns.into_iter())
        .map(|mut one| {
            one.as_object_mut().unwrap().remove("key");
            one
        })
        .collect();
    let next = company.change(&next, json!({ "columns": less })).await;
    let save = format!("{FILES}/{}/save", id(&next));
    assert_eq!(client.status("POST", &save, Value::Null).await, 409);

    let guard = format!("/guards/{}", id(&guard));
    client.ok("DELETE", &guard, Value::Null).await;
    client.ok("POST", &save, Value::Null).await;
    client.ok("DELETE", &path, Value::Null).await;
    assert_eq!(client.ok("GET", SETS, Value::Null).await["sets"], json!([]));
}

#[sqlx::test(migrations = false)]
async fn a_copy_has_the_zones_and_works_out_their_cells(pool: PgPool) {
    let registry = registry();
    let db = db_of(&pool, &registry).await;
    let norelia = norelia(&db).await;
    let company = Company {
        client: Client {
            app: norelia.client.app.clone(),
            token: norelia.client.token.clone(),
            tenant: norelia.client.tenant.clone(),
        },
        work: registry.dispatcher(db.clone()),
    };
    let draft = company.bring("name=Towns.json", &towns()[..2]).await;
    company.save(&draft).await;
    let copy = norelia.copy(norelia.input("Recette")).await;
    let copied = Company {
        client: norelia.within(&copy),
        ..company
    };
    open(&copied.client).await;
    copied.work.run_pending().await.unwrap();
    assert_eq!(copied.at(47.25, -1.45).await, "44300");
    let sets = copied.client.ok("GET", SETS, Value::Null).await;
    assert_eq!(copied.zones(&sets["sets"][0]).await.len(), 2);
}
