//! The reference of countries, and the addresses that use it.

use crm_kernel::culture::Culture;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::common::{Client, app, client, db};

#[sqlx::test(migrations = false)]
async fn countries_have_cultures_and_these_a_language(pool: PgPool) {
    let anyone = Client {
        app: app(&db(&pool).await),
        token: String::new(),
        tenant: None,
    };
    let countries = anyone.ok("GET", "/reference/countries", Value::Null).await;
    let countries = countries.as_array().unwrap();
    // The 249 of ISO, and Kosovo.
    assert_eq!(countries.len(), 250);
    let find = |iso2| countries.iter().find(|c| c["iso2"] == iso2).unwrap();
    let swiss = find("CH");
    assert_eq!(swiss["iso3"], "CHE");
    assert_eq!(swiss["names"]["de"], "Schweiz");
    let culture = |country: &Value, tag: &str| {
        let cultures = country["cultures"].as_array().unwrap();
        cultures.iter().find(|c| c["tag"] == tag).unwrap().clone()
    };
    assert_eq!(
        culture(swiss, "fr-CH"),
        json!({ "tag": "fr-CH", "language": "fr", "lcid": 4108 })
    );
    assert_eq!(culture(swiss, "de-CH")["lcid"], 2055);
    assert_eq!(culture(swiss, "gsw-CH")["lcid"], Value::Null);
    assert_eq!(find("AQ")["cultures"], json!([]));

    let languages = anyone.ok("GET", "/reference/languages", Value::Null).await;
    let languages = languages.as_array().unwrap();
    let name = |code| &languages.iter().find(|l| l["code"] == code).unwrap()["names"];
    for country in countries {
        for culture in country["cultures"].as_array().unwrap() {
            for language in ["fr", "en", "es", "de", "it"] {
                assert!(name(culture["language"].as_str().unwrap())[language].is_string());
                assert!(country["names"][language].is_string());
            }
        }
    }

    // Those of the screens are among them.
    for known in Culture::ALL {
        let country = find(known.tag().split_once('-').unwrap().1);
        let found = culture(country, known.tag());
        assert_eq!(found["language"], known.language().code());
        assert!(found["lcid"].is_number());
    }
}

#[sqlx::test(migrations = false)]
async fn addresses_are_in_a_known_country(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Norélia").await;
    let id = client.create("Brasserie", None).await;
    let addresses = format!("/accounts/{id}/addresses");
    let address = |country: &str| json!({ "kind": "billing", "line1": "1 rue X", "city": "Paris", "country": country });

    for unknown in ["ZZ", "EU", "FRA"] {
        let (status, body) = client.send("POST", &addresses, address(unknown)).await;
        assert_eq!(status, 422);
        let expected =
            json!({ "code": "invalid", "field": "country", "reason": "unknown_country" });
        assert_eq!(body["error"], expected);
    }
    let kept = client.ok("POST", &addresses, address("xk")).await;
    assert_eq!(kept["country"], "XK");
    let path = format!("{addresses}/{}", kept["id"].as_str().unwrap());
    assert_eq!(client.status("PUT", &path, address("ZZ")).await, 422);
    assert_eq!(client.status("PUT", &path, address("FR")).await, 200);
}

#[sqlx::test(migrations = false)]
async fn countries_have_public_holidays(pool: PgPool) {
    let anyone = Client {
        app: app(&db(&pool).await),
        token: String::new(),
        tenant: None,
    };
    let countries = anyone.ok("GET", "/reference/countries", Value::Null).await;
    let countries = countries.as_array().unwrap();
    let known: Vec<_> = countries
        .iter()
        .filter(|country| country["has_holidays"] == true)
        .map(|country| country["iso2"].as_str().unwrap())
        .collect();
    assert_eq!(known.len(), 110);
    // The link of each one leads to a calendar of the package.
    for iso2 in known {
        let path = format!("/reference/countries/{iso2}/holidays?year=2027");
        assert_eq!(
            anyone.status("GET", &path, Value::Null).await,
            200,
            "{iso2}"
        );
    }

    let holidays = async |iso2: &str, year: i32| {
        let path = format!("/reference/countries/{iso2}/holidays?year={year}");
        anyone.ok("GET", &path, Value::Null).await
    };
    let on = |found: &Value, date: &str| {
        let all = found["holidays"].as_array().unwrap();
        all.iter().find(|h| h["date"] == date).unwrap().clone()
    };
    let french = holidays("FR", 2027).await;
    assert_eq!(on(&french, "2027-07-14")["name"], "Bastille Day");
    assert_eq!(on(&french, "2027-07-14")["regions"], json!([]));
    assert_eq!(
        on(&french, "2027-12-26")["regions"],
        json!(["57", "67", "68"])
    );
    // A Saturday: the day off is the next Monday.
    let british = holidays("GB", 2026).await;
    assert_eq!(on(&british, "2026-12-26")["observed"], "2026-12-28");
    let spanish = holidays("ES", 2027).await;
    assert_eq!(on(&spanish, "2027-12-25")["names"]["es"], "Navidad");

    // Without a calendar, no longer in the package, unknown, and out of the years.
    for iso2 in ["AQ", "GQ", "ZZ"] {
        let path = format!("/reference/countries/{iso2}/holidays?year=2027");
        assert_eq!(anyone.status("GET", &path, Value::Null).await, 404);
    }
    for year in [2019, 2051] {
        let path = format!("/reference/countries/FR/holidays?year={year}");
        assert_eq!(anyone.status("GET", &path, Value::Null).await, 422);
    }
}
