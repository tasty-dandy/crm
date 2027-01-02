use super::*;
use crate::document;

fn source(address: Option<&str>, text: &str) -> Source {
    Source {
        address: address.map(|address| Url::parse(address).unwrap()),
        content: document::read(text).unwrap(),
    }
}

fn read_one(text: &str) -> Result<Contract, Stop> {
    read(&[source(None, text)])
}

fn refused(text: &str) -> Reason {
    match read_one(text) {
        Err(Stop::Refused(reason)) => reason,
        other => panic!("{other:?}"),
    }
}

/// A contract with one method, whose message is this schema, and these models.
fn with(schema: &str, models: &str) -> Contract {
    let text = format!(
        r#"{{ "openapi": "3.1.0", "webhooks": {{ "sent": {{ "post": {{ "requestBody": {{
        "content": {{ "application/json": {{ "schema": {schema} }} }} }} }} }} }},
        "components": {{ "schemas": {{ {models} }} }} }}"#
    );
    read_one(&text).unwrap()
}

/// `client.name: text email? [Client]`, for each property of each model.
fn lines(contract: &Contract) -> Vec<String> {
    let mut lines = Vec::new();
    for model in &contract.models {
        let name = model.name.as_deref().unwrap_or("-");
        for field in &model.fields {
            let Shape {
                wraps,
                kinds,
                format,
                nullable,
                models,
                ..
            } = &field.shape;
            let mut line = format!("{name}.{}:", field.key);
            wraps
                .iter()
                .for_each(|wrap| line += &format!(" {wrap:?} of"));
            kinds.iter().for_each(|kind| line += &format!(" {kind:?}"));
            format
                .iter()
                .for_each(|format| line += &format!(" {format}"));
            let ends = [(*nullable, " or null"), (field.required, " required")];
            ends.iter()
                .filter(|end| end.0)
                .for_each(|end| line += end.1);
            models
                .iter()
                .for_each(|model| line += &format!(" -> {}", model.rsplit('/').next().unwrap()));
            lines.push(line);
        }
    }
    lines
}

const SHOP: &str = r##"
openapi: 3.1.0
info: { title: Boutique, version: "4" }
webhooks:
  commande.creee:
    post:
      description: Envoyé à la validation du panier.
      requestBody:
        content:
          application/json:
            schema: { $ref: "#/components/schemas/Commande" }
  client.modifie:
    post:
      summary: Un client change.
      requestBody: { $ref: "#/components/requestBodies/Client" }
  ping: {}
components:
  requestBodies:
    Client:
      content:
        application/vnd.shop+json; charset=utf-8:
          schema: { $ref: "#/components/schemas/Client" }
  schemas:
    Commande:
      type: object
      required: [numero, client]
      properties:
        numero: { type: string }
        passee_le: { type: string, format: date-time }
        client: { $ref: "#/components/schemas/Client" }
        lignes: { type: array, items: { $ref: "#/components/schemas/Ligne" } }
        livraison:
          type: object
          properties:
            ville: { type: string }
    Client:
      type: object
      description: Une personne qui achète.
      required: [email]
      properties:
        email: { type: string, format: email }
        nom: { type: [string, "null"], description: Nom complet. }
        parrain: { $ref: "#/components/schemas/Client" }
    Ligne:
      type: object
      properties:
        quantite: { type: integer }
    Inutile:
      type: object
      properties: { a: { type: string } }
"##;

#[test]
fn a_simple_value_of_the_contract_is_an_example() {
    let fields = r#"{ "type": "object", "properties": {
        "a": { "type": "string", "examples": ["C-1", "C-2"], "enum": ["C-3"] },
        "b": { "type": "string", "enum": ["web", "shop"] },
        "c": { "type": "array", "items": { "type": "integer", "example": 12 } },
        "d": { "type": "number", "default": 1.5 },
        "e": { "type": "object", "example": { "x": 1 }, "properties": {} },
        "f": { "type": "string" } } }"#;
    let contract = with(fields, "");
    let of = |key: &str| {
        let mut fields = contract.models[0].fields.iter();
        let field = fields.find(|field| field.key == key).unwrap();
        field.shape.example.clone()
    };
    let found = ["a", "b", "c", "d", "e", "f"].map(of);
    let expected = [json!("C-1"), json!("web"), json!(12), json!(1.5)].map(Some);
    assert_eq!(found[..4], expected);
    assert_eq!(found[4..], [None, None]);
}

#[test]
fn a_contract_tells_its_methods_and_their_models() {
    let contract = read_one(SHOP).unwrap();
    assert_eq!(contract.title.as_deref(), Some("Boutique"));
    let names: Vec<_> = contract
        .methods
        .iter()
        .map(|one| one.name.as_str())
        .collect();
    assert_eq!(names, ["commande.creee", "client.modifie", "ping"]);
    let told = |rank: usize| contract.methods[rank].documentation.as_deref();
    assert_eq!(told(0), Some("Envoyé à la validation du panier."));
    assert_eq!(told(1), Some("Un client change."));
    assert!(contract.methods[2].body.is_none());
    let client = "#/components/schemas/Client";
    assert_eq!(contract.methods[1].body.as_ref().unwrap().models, [client]);
    assert_eq!(
        lines(&contract),
        [
            "Commande.numero: Text required",
            "Commande.passee_le: Text date-time",
            "Commande.client: Object required -> Client",
            "Commande.lignes: List of Object -> Ligne",
            "Commande.livraison: Object -> livraison",
            "Client.email: Text email required",
            "Client.nom: Text or null",
            // It contains itself.
            "Client.parrain: Object -> Client",
            "Ligne.quantite: Integer",
            "-.ville: Text",
        ]
    );
    // Told once, though two methods have it.
    let clients = contract.models.iter().filter(|one| one.key == client);
    assert_eq!(clients.count(), 1);
    assert_eq!(contract.reserved, []);
}

#[test]
fn only_what_is_exposed_is_left() {
    let contract = read_one(SHOP).unwrap().only(&["client.modifie".to_owned()]);
    assert_eq!(contract.methods.len(), 1);
    let names: Vec<_> = contract
        .models
        .iter()
        .map(|one| one.name.as_deref())
        .collect();
    assert_eq!(names, [Some("Client")]);
}

#[test]
fn what_is_no_such_contract_is_refused() {
    let version = |found: Option<&str>| Reason::ContractVersion {
        found: found.map(str::to_owned),
    };
    assert_eq!(refused(r#"{ "hello": 1 }"#), version(None));
    assert_eq!(refused("just a text"), version(None));
    assert_eq!(refused(r#"{ "swagger": "2.0" }"#), version(Some("2.0")));
    assert_eq!(
        refused("openapi: 3.0.3\nwebhooks: {a: {}}"),
        version(Some("3.0.3"))
    );
    assert_eq!(
        refused("openapi: 3.2.0\nwebhooks: {a: {}}"),
        version(Some("3.2.0"))
    );
    for none in [
        "openapi: 3.1.0",
        "openapi: 3.1\nwebhooks: {}",
        "openapi: 3.1.1\npaths: {a: {}}",
    ] {
        assert_eq!(refused(none), Reason::ContractWithoutWebhook);
    }
    let part = |part: &str| Reason::ContractPartMissing {
        part: part.to_owned(),
    };
    let lost = "openapi: 3.1.0\nwebhooks: { a: { $ref: '#/nowhere' } }";
    assert_eq!(refused(lost), part("#/nowhere"));
    let circle = "openapi: 3.1.0\nwebhooks: { a: { $ref: '#/webhooks/a' } }";
    assert_eq!(refused(circle), part("#/webhooks/a"));
    // Nothing is next to a file that someone gave.
    let next = "openapi: 3.1.0\nwebhooks: { a: { $ref: 'other.yaml#/a' } }";
    assert_eq!(refused(next), part("other.yaml#/a"));
}

#[test]
fn other_files_are_asked_for_then_read() {
    let main = "openapi: 3.1.0\nwebhooks: { a: { post: { requestBody: { content: {
        application/json: { schema: { $ref: 'models/all.yaml#/Client' } } } } } } }";
    let main = || source(Some("https://shop.example/api/contract.yaml"), main);
    let other = "https://shop.example/api/models/all.yaml";
    let Err(Stop::Missing(asked)) = read(&[main()]) else {
        panic!()
    };
    assert_eq!(asked.as_str(), other);
    let models = "Client: { properties: { email: { $ref: '#/Email' } } }\nEmail: { type: string }";
    let contract = read(&[main(), source(Some(other), models)]).unwrap();
    assert_eq!(contract.models[0].key, format!("{other}#/Client"));
    assert_eq!(lines(&contract), ["-.email: Text"]);
}

#[test]
fn what_is_made_of_others_keeps_their_names() {
    let contract = with(
        r##"{ "allOf": [
            { "$ref": "#/components/schemas/Base" },
            { "properties": { "total": { "type": "number" } }, "required": ["total", "id"] } ] }"##,
        r#""Base": { "properties": { "id": { "type": "string" } } }"#,
    );
    let model = &contract.models[0];
    assert_eq!(model.parts, ["#/components/schemas/Base"]);
    assert_eq!(model.requires, ["id"]);
    assert_eq!(
        lines(&contract),
        ["-.total: Number required", "Base.id: Text"]
    );
}

#[test]
fn a_value_can_be_one_or_another() {
    let contract = with(
        r##"{ "properties": {
            "email": { "anyOf": [{ "type": "string", "format": "email" }, { "type": "null" }] },
            "who": { "oneOf": [{ "$ref": "#/components/schemas/Person" }, { "$ref": "#/components/schemas/Firm" }] },
            "one_or_more": { "oneOf": [{ "type": "string" }, { "type": "array", "items": { "$ref": "#/components/schemas/Firm" } }] },
            "said": { "allOf": [{ "$ref": "#/components/schemas/Firm" }], "description": "Mine" },
            "by_day": { "type": "object", "additionalProperties": { "type": "array", "items": { "type": "integer" } } },
            "choice": { "enum": ["a", "b"] },
            "free": {},
            "any": true
        } }"##,
        r#""Person": { "properties": { "name": { "type": "string" } } },
           "Firm": { "properties": { "vat": { "type": "string" } } }"#,
    );
    assert_eq!(
        lines(&contract),
        [
            "-.email: Text email or null",
            "-.who: Object -> Person -> Firm",
            "-.one_or_more: Text List -> Firm",
            "-.said: Object -> Firm",
            "-.by_day: Map of List of Integer",
            "-.choice: Text",
            "-.free:",
            "-.any:",
            "Person.name: Text",
            "Firm.vat: Text",
        ]
    );
}

#[test]
fn a_name_that_the_crm_uses_is_told() {
    let contract = with(
        r##"{ "$ref": "#/components/schemas/Sent" }"##,
        r##""Sent": { "properties": { "_event_id": { "type": "string" }, "in": { "$ref": "#/components/schemas/In" } } },
           "In": { "properties": { "_source": { "type": "string" } } }"##,
    );
    // Not the one that is further inside.
    let told = Reserved {
        method: "sent".to_owned(),
        field: "_event_id".to_owned(),
    };
    assert_eq!(contract.reserved, [told]);
}

#[test]
fn what_has_no_end_is_told_or_refused() {
    let lists = r##""L": { "type": "array", "items": { "$ref": "#/components/schemas/L" } }"##;
    let contract = with(r##"{ "$ref": "#/components/schemas/L" }"##, lists);
    assert_eq!(
        contract.methods[0].body.as_ref().unwrap().wraps,
        [Wrap::List]
    );
    let itself =
        r##""A": { "oneOf": [{ "$ref": "#/components/schemas/A" }, { "type": "string" }] }"##;
    let contract = with(r##"{ "$ref": "#/components/schemas/A" }"##, itself);
    assert_eq!(
        contract.methods[0].body.as_ref().unwrap().kinds,
        [Kind::Text]
    );

    // Each leads twice to the next: two to the power of sixty.
    let twice = |rank: usize| {
        let next = format!(r##"{{ "$ref": "#/components/schemas/M{}" }}"##, rank + 1);
        format!(r#""M{rank}": {{ "oneOf": [{next}, {next}] }}"#)
    };
    let mut models: Vec<String> = (0..60).map(twice).collect();
    models.push(r#""M60": { "type": "string" }"#.to_owned());
    let text = format!(
        r##"{{ "openapi": "3.1.0", "webhooks": {{ "a": {{ "post": {{ "requestBody": {{ "content": {{
        "application/json": {{ "schema": {{ "$ref": "#/components/schemas/M0" }} }} }} }} }} }} }},
        "components": {{ "schemas": {{ {} }} }} }}"##,
        models.join(",")
    );
    let start = std::time::Instant::now();
    assert_eq!(refused(&text), Reason::ContractTooComplex);
    assert!(start.elapsed().as_secs() < 5);
}
