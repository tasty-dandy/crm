//! What a field added to a table is asked, by type: its grid on the screen, and the
//! parameters of a program that adds or changes one.

use std::collections::BTreeSet;

use axum::extract::State;
use axum::{Extension, Router, routing::get};
use crm_kernel::building::{Built, Form, Site};
use crm_kernel::culture::{self, Labels, Language, Names};
use crm_kernel::elements::{self, Element, Kind};
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::parameters::{Parameter, ParameterChoice, ParameterKind, When};
use crm_kernel::structure::TableKind;
use crm_kernel::{Context, Db, Error, Named, Permission, Reason as Common, Result, TenantTx};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sqlx::types::Json as Jsonb;
use ts_rs::TS;
use uuid::Uuid;

use crate::agreeing::CONFIRMED;
use crate::asked::{self, ActionForm, CHANGES, COUNTER, ENTRY, GENERAL, PRIVACY, ROWS};
use crate::building::{LABELS, labels_told, texts};
use crate::formula::Piece;
use crate::menus::{AddedField, Locks, ModuleAction, Told};
use crate::model::{
    Field, FieldFormat, FieldInput, FieldType, FieldUpdate, Settled, file_rules, visible_characters,
};
use crate::numbers::{self, NumberingInput};
use crate::personal::{self, Personal};
use crate::reach::block_of;
use crate::routes::Tables;
use crate::rules::Norm;
use crate::structure::FIELDS;
use crate::{
    Reason, Table, approvals, business, elements as own_elements, event_building,
    gathered_building, held, keys, masked, modules, named, one, own, reach, searchable, sources,
    store,
};

const ADD_FIELD: &str = "add_field";
const UPDATE: &str = "update";

pub const TYPE: &str = "type";
pub const KEY: &str = "key";
const FORMAT: &str = "format";
pub const LIST: &str = "list";
pub const TARGET: &str = "target";
const MULTIPLE: &str = "multiple";
const NORM: &str = "norm";
const GUARD: &str = "guard";
const SEARCH_GUARD: &str = "search_guard";
const REQUIRED: &str = "required";
pub const PERSONAL: &str = "personal";
pub const SEARCHABLE: &str = "searchable";
const MASKED: &str = "masked";
const VISIBLE: &str = "visible_characters";
/// The id of a role follows.
const SEEN_BY: &str = "seen_by.";
const NEEDS_APPROVAL: &str = "needs_approval";
/// The same.
const APPROVERS: &str = "approvers.";
const AMONG_TEAM: &str = "among_team";
const ACCEPTS: &str = "accepts";
const MAX_SIZE: &str = "max_size";
const OPENS_RECORD: &str = "opens_record";
const TELLS_HISTORY: &str = "tells_history";
/// Told by whoever opens records that already name people.
const OPENS_KNOWN: &str = "opens_record.known";
const ONLY_ONE: &str = "only_one";
/// Told by whoever asks it while records have several.
const ONLY_KNOWN: &str = "only_one.known";
const ALWAYS_ONE: &str = "always_one";
const FILLED_BY: &str = "filled_by";
const BY_HAND: &str = "hand";
const BY_FORMULA: &str = "formula";
const BY_RELATED: &str = "related";
const FORMULA: &str = "formula";
const BY_NUMBER: &str = "number";
/// What a field is numbered with.
const COUNTER_KEY: &str = "numbering.counter";
const DIGITS: &str = "numbering.digits";
const START: &str = "numbering.start";
const RULE: &str = "numbering.rule";
/// Told by whoever has the records that are there numbered.
const NUMBERED_KNOWN: &str = "numbering.known";
const ADVANCE: &str = "advance_counter";
pub const NEXT: &str = "next";
/// Told by whoever has the values typed by hand replaced.
const FORMULA_KNOWN: &str = "formula.known";
pub const AFTER: &str = "after";
/// Before all the others. Not the key of a field.
const FIRST: &str = "-first";

const NO_LIMIT: &str = "none";
const TODAY: &str = "today";
pub const FIXED: &str = "fixed";
/// What limits a date, then the parameter with the day.
pub const LIMITS: [(&str, &str); 2] = [("minimum.kind", "minimum"), ("maximum.kind", "maximum")];

type Given = Map<String, Value>;

pub fn routes() -> Router<Db> {
    Router::new()
        .route("/tables/{target}/new-field/form", get(new_field))
        .route("/fields/{id}/form", get(field))
}

#[derive(Serialize, TS)]
#[ts(export)]
struct FieldForm {
    #[serde(flatten)]
    form: ActionForm,
    /// All that can be done with it, this one included.
    actions: Vec<Told>,
}

#[derive(Deserialize)]
struct Within {
    /// The group that will have it.
    group: Option<Uuid>,
}

async fn new_field(
    State(db): State<Db>,
    Extension(known): Tables,
    ctx: Context,
    Path(target): Path<String>,
    Query(Within { group }): Query<Within>,
) -> Result<Json<FieldForm>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let place = Place::at(&mut tx, known, &target, group).await?;
    let locks = Locks::of(&mut tx).await?;
    let action = ModuleAction::AddField.told(place.lock(&locks));
    let parameters = parameters(&mut tx, known, &place, None, &Given::new()).await?;
    let form = ActionForm::of(action, parameters);
    Ok(Json(FieldForm {
        form,
        actions: Vec::new(),
    }))
}

async fn field(
    State(db): State<Db>,
    Extension(known): Tables,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<Json<FieldForm>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let (place, of) = Place::of(&mut tx, known, id).await?;
    let locks = Locks::of(&mut tx).await?;
    let added = AddedField {
        elsewhere: false,
        used: of.used,
        archived: of.field.archived_at.is_some(),
        group: of.field.nested_schema_id.is_some(),
        counter: AddedField::counter_of(&tx, &of.field),
    };
    let lock = place.lock(&locks);
    let parameters = parameters(&mut tx, known, &place, Some(&of), &Given::new()).await?;
    let mut actions = added.actions(lock);
    // Proposed to whoever deletes it, even if nothing has a value.
    if of.field.archived_at.is_none() && !of.used && !place.is_event {
        actions.push(ModuleAction::Archive.told(lock));
    }
    Ok(Json(FieldForm {
        form: ActionForm::of(ModuleAction::Update.told(lock), parameters),
        actions,
    }))
}

/// Where a field is, or will be.
pub struct Place {
    /// None until the table has its first field.
    pub schema: Option<Uuid>,
    /// The table, unless it is in a group.
    table: Option<&'static Table>,
    pub is_event: bool,
    /// One of its fields can lead to an object.
    takes_links: bool,
    /// The modules of the records that have it.
    modules: BTreeSet<String>,
    /// The fields of the same schema, in order.
    pub beside: Vec<Field>,
}

/// One that is there already.
pub struct Known {
    pub field: Field,
    /// Some records have a value.
    pub used: bool,
    /// The group that it is in is.
    pub personal_group: bool,
}

impl Known {
    /// One that is in no group.
    pub fn alone(field: &Field) -> Self {
        Self {
            field: field.clone(),
            used: false,
            personal_group: false,
        }
    }
}

impl Place {
    /// For the fields of a table that is not made yet, in this module.
    pub fn within(module: &str) -> Self {
        Self {
            schema: None,
            table: None,
            is_event: false,
            takes_links: true,
            modules: BTreeSet::from([module.to_owned()]),
            beside: Vec::new(),
        }
    }

    /// For those of an event that is not made yet.
    pub fn of_new_event(module: &str) -> Self {
        Self {
            is_event: true,
            takes_links: false,
            ..Self::within(module)
        }
    }

    /// For a new field. `target`: what the schemas call the table.
    pub async fn at(
        tx: &mut TenantTx,
        known: &'static [Table],
        target: &str,
        group: Option<Uuid>,
    ) -> Result<Self> {
        if let Some(group) = group {
            let fields = store::all_fields(tx).await?;
            let group = fields.iter().find(|field| field.id == group);
            let nested = group.and_then(|group| group.nested_schema_id);
            return Self::in_schema(tx, known, nested.ok_or(Error::NotFound)?).await;
        }
        if let Some(schema) = store::id_for_target(tx, target).await? {
            return Self::in_schema(tx, known, schema).await;
        }
        let tables = own::tables(tx, known).await?;
        let table = tables.into_iter().find(|table| table.target == target);
        Ok(Self {
            schema: None,
            table: Some(table.ok_or(Error::NotFound)?),
            is_event: false,
            takes_links: true,
            modules: BTreeSet::from([block_of(target).to_owned()]),
            beside: Vec::new(),
        })
    }

    async fn in_schema(tx: &mut TenantTx, known: &'static [Table], schema: Uuid) -> Result<Self> {
        let properties = store::properties(tx).await?;
        let modules = reach::modules(&properties).remove(&schema);
        let modules = modules.into_iter().flatten().map(str::to_owned).collect();
        let target = store::target_of(tx, schema).await?;
        let tables = own::tables(tx, known).await?;
        let mut tables = tables.into_iter();
        let table = tables.find(|table| Some(table.target) == target.as_deref());
        let is_event = business::is_event(target.as_deref());
        Ok(Self {
            schema: Some(schema),
            table,
            is_event,
            takes_links: table.is_some() && !is_event,
            modules,
            beside: store::fields(tx, schema).await?,
        })
    }

    async fn of(tx: &mut TenantTx, known: &'static [Table], id: Uuid) -> Result<(Self, Known)> {
        let fields = store::all_fields(tx).await?;
        let field = fields.iter().find(|field| field.id == id);
        let field = field.ok_or(Error::NotFound)?.clone();
        let place = Self::in_schema(tx, known, field.schema_id).await?;
        let tables = own::tables(tx, known).await?;
        let used = !store::used_fields(tx, &tables, Some(id)).await?.is_empty();
        let personal = Personal::read(tx).await?;
        let known = Known {
            used,
            personal_group: !field.personal && personal.has_added(id),
            field,
        };
        Ok((place, known))
    }

    fn lock<'a>(&self, locks: &'a Locks) -> Option<&'a Error> {
        if self.is_event {
            locks.modules.as_ref()
        } else {
            locks.fields.as_ref()
        }
    }

    /// Those that are not archived, but this one.
    pub fn others(&self, except: Option<Uuid>) -> Vec<&Field> {
        let fields = self.beside.iter();
        fields
            .filter(|one| one.archived_at.is_none() && Some(one.id) != except)
            .collect()
    }

    /// What comes before a field, or before a new one.
    fn before(&self, id: Option<Uuid>) -> &str {
        let active = self.others(None);
        let at = active.iter().position(|one| Some(one.id) == id);
        let at = at.unwrap_or(active.len());
        let before = at.checked_sub(1).and_then(|at| active.get(at));
        before.map_or(FIRST, |one| &one.key)
    }

    /// The modules whose lists and objects it can have: those that it needs come first.
    fn reach(&self, all: &[modules::Module]) -> Vec<String> {
        let mut reach: Option<Vec<String>> = None;
        for module in &self.modules {
            let needs = all.iter().find(|one| one.key == *module);
            let needs = needs.map(|one| one.needs.clone()).unwrap_or_default();
            let here: Vec<_> = needs.into_iter().chain([module.clone()]).collect();
            reach = Some(match reach {
                None => here,
                Some(reach) => reach.into_iter().filter(|one| here.contains(one)).collect(),
            });
        }
        reach.unwrap_or_default()
    }
}

pub fn text<'a>(given: &'a Given, name: &str) -> Option<&'a str> {
    given.get(name)?.as_str().filter(|text| !text.is_empty())
}

fn read<T: serde::de::DeserializeOwned>(value: Option<&Value>) -> Option<T> {
    T::deserialize(value?).ok()
}

const ALL_TYPES: [FieldType; 8] = [
    FieldType::Text,
    FieldType::Number,
    FieldType::Date,
    FieldType::Boolean,
    FieldType::List,
    FieldType::Link,
    FieldType::File,
    FieldType::Object,
];

pub fn type_names(field_type: FieldType) -> Names {
    match field_type {
        FieldType::Text => Names::new("Texte", "Text", "Texto", "Text", "Testo"),
        FieldType::Number => Names::new("Nombre", "Number", "Número", "Zahl", "Numero"),
        FieldType::Date => Names::new("Date", "Date", "Fecha", "Datum", "Data"),
        FieldType::Boolean => Names::new(
            "Oui ou non",
            "Yes or no",
            "Sí o no",
            "Ja oder Nein",
            "Sì o no",
        ),
        FieldType::List => Names::new(
            "Liste de valeurs",
            "List of values",
            "Lista de valores",
            "Werteliste",
            "Elenco di valori",
        ),
        FieldType::Link => Names::new(
            "Lien vers un objet",
            "Link to an object",
            "Enlace a un objeto",
            "Verknüpfung mit einem Objekt",
            "Collegamento a un oggetto",
        ),
        FieldType::File => FILE,
        FieldType::Object => Names::new(
            "Groupe de champs",
            "Group of fields",
            "Grupo de campos",
            "Feldgruppe",
            "Gruppo di campi",
        ),
    }
}

pub const FILE: Names = Names::new("Fichier", "File", "Archivo", "Datei", "File");
const FILE_HELP: Names = Names::new(
    "Une photo, un logo, un contrat : une image ou un document.",
    "A photo, a logo, a contract: an image or a document.",
    "Una foto, un logotipo, un contrato: una imagen o un documento.",
    "Ein Foto, ein Logo, ein Vertrag: ein Bild oder ein Dokument.",
    "Una foto, un logo, un contratto: un'immagine o un documento.",
);
const ACCEPTED_HELP: Names = Names::new(
    "Un programme ou un script est toujours refusé.",
    "A program or a script is always refused.",
    "Un programa o un script siempre se rechaza.",
    "Ein Programm oder ein Skript wird immer abgelehnt.",
    "Un programma o uno script viene sempre rifiutato.",
);
const LARGEST_HELP: Names = Names::new(
    "Jusqu'à 100 Mo. Les fichiers déjà là restent.",
    "Up to 100 MB. The files already there stay.",
    "Hasta 100 MB. Los archivos que ya están se quedan.",
    "Bis zu 100 MB. Vorhandene Dateien bleiben.",
    "Fino a 100 MB. I file già presenti restano.",
);
const SEVERAL_FILES: Names = Names::new(
    "Plusieurs fichiers",
    "Several files",
    "Varios archivos",
    "Mehrere Dateien",
    "Più file",
);
const SEVERAL_FILES_HELP: Names = Names::new(
    "Jusqu'à 50. Le premier sert d'image à la fiche, si c'en est une.",
    "Up to 50. The first one is the picture of the record, if it is an image.",
    "Hasta 50. El primero es la imagen de la ficha, si es una imagen.",
    "Bis zu 50. Die erste dient als Bild des Eintrags, wenn es ein Bild ist.",
    "Fino a 50. Il primo è l'immagine della scheda, se è un'immagine.",
);

fn accepted() -> Vec<ParameterChoice> {
    vec![
        ParameterChoice::new(
            "any",
            Names::new(
                "Images et documents",
                "Images and documents",
                "Imágenes y documentos",
                "Bilder und Dokumente",
                "Immagini e documenti",
            ),
        ),
        ParameterChoice::new(
            "images",
            Names::new(
                "Images seulement",
                "Images only",
                "Solo imágenes",
                "Nur Bilder",
                "Solo immagini",
            ),
        ),
        ParameterChoice::new(
            "documents",
            Names::new(
                "Documents (PDF, Word, Excel…)",
                "Documents (PDF, Word, Excel…)",
                "Documentos (PDF, Word, Excel…)",
                "Dokumente (PDF, Word, Excel …)",
                "Documenti (PDF, Word, Excel…)",
            ),
        ),
    ]
}

fn format_choice(format: FieldFormat) -> ParameterChoice {
    let (names, help) = match format {
        FieldFormat::SingleLine => (
            Names::new(
                "Ligne simple",
                "Single line",
                "Una línea",
                "Eine Zeile",
                "Una riga",
            ),
            Names::new(
                "Une zone de saisie sur une ligne.",
                "A box on one line.",
                "Un campo de una sola línea.",
                "Ein Feld mit einer Zeile.",
                "Un campo su una sola riga.",
            ),
        ),
        FieldFormat::Multiline => (
            Names::new(
                "Plusieurs lignes",
                "Several lines",
                "Varias líneas",
                "Mehrere Zeilen",
                "Più righe",
            ),
            Names::new(
                "Une grande zone, sur toute la largeur.",
                "A large box, over the whole width.",
                "Un campo grande, a todo el ancho.",
                "Ein großes Feld über die ganze Breite.",
                "Un campo grande, su tutta la larghezza.",
            ),
        ),
        FieldFormat::Mermaid => (
            Names::new(
                "Schéma Mermaid",
                "Mermaid diagram",
                "Diagrama Mermaid",
                "Mermaid-Diagramm",
                "Diagramma Mermaid",
            ),
            Names::new(
                "Le texte du schéma se tape, le schéma s'affiche en dessous, sur toute la largeur.",
                "The text of the diagram is typed, and the diagram shows below, over the whole width.",
                "Se escribe el texto del diagrama y el diagrama aparece debajo, a todo el ancho.",
                "Der Text des Diagramms wird eingegeben, das Diagramm erscheint darunter über die ganze Breite.",
                "Si scrive il testo del diagramma e il diagramma appare sotto, su tutta la larghezza.",
            ),
        ),
    };
    let key = json!(format).as_str().unwrap_or_default().to_owned();
    ParameterChoice::new(key, names).help(help)
}

const FORMAT_NAMES: Names = Names::new("Format", "Format", "Formato", "Format", "Formato");
const TYPE_NAMES: Names = Names::new("Type", "Type", "Tipo", "Typ", "Tipo");
const TYPE_HELP: Names = Names::new(
    "Le type peut changer tant qu'aucune fiche n'a de valeur dans ce champ.",
    "The type can change as long as no record has a value for this field.",
    "El tipo puede cambiar mientras ninguna ficha tenga un valor en este campo.",
    "Der Typ kann geändert werden, solange kein Eintrag einen Wert in diesem Feld hat.",
    "Il tipo può cambiare finché nessuna scheda ha un valore in questo campo.",
);
const GROUP_EXAMPLE: Names = Names::new(
    "Exemple : des sites, avec une ville et une surface. Vous choisirez ses champs juste après.",
    "Example: sites, with a city and a floor area. You will choose its fields next.",
    "Ejemplo: sedes, con una ciudad y una superficie. Elegirá sus campos a continuación.",
    "Beispiel: Standorte mit Ort und Fläche. Die Felder wählen Sie direkt im Anschluss.",
    "Esempio: delle sedi, con una città e una superficie. Sceglierà i campi subito dopo.",
);
const EXAMPLE: Names = Names::new(
    "Exemple : Chiffre d'affaires",
    "Example: Revenue",
    "Ejemplo: Facturación",
    "Beispiel: Umsatz",
    "Esempio: Fatturato",
);
const FILLED: Names = Names::new(
    "Se remplit",
    "Filled in",
    "Se rellena",
    "Wird ausgefüllt",
    "Si compila",
);
const BY_HAND_NAMES: Names = Names::new("À la main", "By hand", "A mano", "Von Hand", "A mano");
const BY_FORMULA_NAMES: Names = Names::new(
    "Avec les champs de la fiche",
    "With the fields of the record",
    "Con los campos de la ficha",
    "Mit den Feldern des Eintrags",
    "Con i campi della scheda",
);
const BY_FORMULA_HELP: Names = Names::new(
    "Le CRM calcule la valeur et la tient à jour. Personne ne peut l'écrire.",
    "The CRM works out the value and keeps it up to date. Nobody can type it.",
    "El CRM calcula el valor y lo mantiene al día. Nadie puede escribirlo.",
    "Das CRM berechnet den Wert und hält ihn aktuell. Niemand kann ihn eingeben.",
    "Il CRM calcola il valore e lo tiene aggiornato. Nessuno può scriverlo.",
);
const BY_RELATED_NAMES: Names = Names::new(
    "Avec les fiches reliées",
    "With the linked records",
    "Con las fichas vinculadas",
    "Mit den verknüpften Einträgen",
    "Con le schede collegate",
);
const FORMULA_NAMES: Names = Names::new(
    "Le calcul",
    "The calculation",
    "El cálculo",
    "Die Berechnung",
    "Il calcolo",
);
/// Only for programs, as [`HOW_TO`].
const FORMULA_HOW: Names = Names::new(
    "Une suite de morceaux : {\"kind\":\"field\",\"key\":\"extended.quantity\"}, {\"kind\":\"sign\",\"sign\":\"times\"}, {\"kind\":\"number\",\"value\":\"2\"}. Un refus dit quel morceau ne va pas.",
    "A sequence of pieces: {\"kind\":\"field\",\"key\":\"extended.quantity\"}, {\"kind\":\"sign\",\"sign\":\"times\"}, {\"kind\":\"number\",\"value\":\"2\"}. A refusal tells which piece is wrong.",
    "Una serie de piezas: {\"kind\":\"field\",\"key\":\"extended.quantity\"}, {\"kind\":\"sign\",\"sign\":\"times\"}, {\"kind\":\"number\",\"value\":\"2\"}. Un rechazo indica qué pieza falla.",
    "Eine Folge von Teilen: {\"kind\":\"field\",\"key\":\"extended.quantity\"}, {\"kind\":\"sign\",\"sign\":\"times\"}, {\"kind\":\"number\",\"value\":\"2\"}. Eine Ablehnung nennt das falsche Teil.",
    "Una serie di pezzi: {\"kind\":\"field\",\"key\":\"extended.quantity\"}, {\"kind\":\"sign\",\"sign\":\"times\"}, {\"kind\":\"number\",\"value\":\"2\"}. Un rifiuto dice quale pezzo non va.",
);
const BY_NUMBER_NAMES: Names = Names::new(
    "Avec un numéro automatique",
    "With an automatic number",
    "Con un número automático",
    "Mit einer automatischen Nummer",
    "Con un numero automatico",
);
const BY_NUMBER_HELP: Names = Names::new(
    "Le CRM donne un numéro à chaque nouvelle fiche, et il ne change plus. Personne ne le remplit, ni ne le change.",
    "The CRM gives each new record a number, and it never changes. Nobody fills it in, nor changes it.",
    "El CRM da un número a cada ficha nueva, y ya no cambia. Nadie lo rellena ni lo cambia.",
    "Das CRM gibt jedem neuen Eintrag eine Nummer, und sie ändert sich nie. Niemand füllt sie aus oder ändert sie.",
    "Il CRM dà un numero a ogni nuova scheda, e non cambia più. Nessuno lo compila né lo cambia.",
);
const COUNTER_HELP: Names = Names::new(
    "Son nom dans les règles. Il ne change plus ensuite.",
    "Its name in the rules. It never changes afterwards.",
    "Su nombre en las reglas. Después ya no cambia.",
    "Sein Name in den Regeln. Er ändert sich danach nicht mehr.",
    "Il suo nome nelle regole. Dopo non cambia più.",
);
const DIGITS_HELP: Names = Names::new(
    "Des zéros complètent : 109 devient 00109. Un numéro plus long garde tous ses chiffres.",
    "Filled up with zeros: 109 becomes 00109. A longer number keeps all its digits.",
    "Se completa con ceros: 109 pasa a ser 00109. Un número más largo conserva todas sus cifras.",
    "Mit Nullen aufgefüllt: 109 wird 00109. Eine längere Nummer behält alle Stellen.",
    "Si completa con zeri: 109 diventa 00109. Un numero più lungo mantiene tutte le cifre.",
);
const START_HELP: Names = Names::new(
    "Plus grand que le prochain numéro, le compteur y va tout de suite. Plus petit, rien ne change : il ne recule jamais.",
    "Higher than the next number, the counter goes there at once. Lower, nothing changes: it never goes back.",
    "Si es mayor que el próximo número, el contador salta ahí enseguida. Si es menor, nada cambia: nunca retrocede.",
    "Größer als die nächste Nummer: Der Zähler springt sofort dorthin. Kleiner: Nichts ändert sich, er geht nie zurück.",
    "Se è maggiore del prossimo numero, il contatore ci va subito. Se è minore, non cambia nulla: non torna mai indietro.",
);
const RULE_HELP: Names = Names::new(
    "Écrite pour vous. Modifiable : la règle reçoit aussi la fiche, et year et month.",
    "Written for you. You can change it: the rule is given the record too, and year and month.",
    "Escrita para usted. Se puede cambiar: la regla recibe también la ficha, y year y month.",
    "Für Sie geschrieben. Änderbar: Die Regel bekommt auch den Eintrag sowie year und month.",
    "Scritta per voi. Modificabile: la regola riceve anche la scheda, e year e month.",
);
/// Only for programs, as [`HOW_TO`].
const RULE_HOW: Names = Names::new(
    "En JSLT, une ligne : \"T-\" + autonum(\"ticket_number\"), ou \"D-\" + $.year + \"-\" + autonum(\"quote_number\"). Écrite toute seule par défaut.",
    "In JSLT, one line: \"T-\" + autonum(\"ticket_number\"), or \"D-\" + $.year + \"-\" + autonum(\"quote_number\"). Written by itself by default.",
    "En JSLT, una línea: \"T-\" + autonum(\"ticket_number\"), o \"D-\" + $.year + \"-\" + autonum(\"quote_number\"). Se escribe sola por defecto.",
    "In JSLT, eine Zeile: \"T-\" + autonum(\"ticket_number\") oder \"D-\" + $.year + \"-\" + autonum(\"quote_number\"). Wird sonst von selbst geschrieben.",
    "In JSLT, una riga: \"T-\" + autonum(\"ticket_number\"), o \"D-\" + $.year + \"-\" + autonum(\"quote_number\"). Altrimenti si scrive da sola.",
);
const NUMBER_THESE: Names = Names::new(
    "Donner un numéro aux {count} déjà là, dans l'ordre de leur création",
    "Give a number to the {count} already there, in the order they were made",
    "Dar un número a los {count} que ya están, en el orden de su creación",
    "Den {count} vorhandenen eine Nummer geben, in der Reihenfolge ihrer Erstellung",
    "Dare un numero ai {count} già presenti, nell'ordine di creazione",
);
const NEXT_HELP: Names = Names::new(
    "Seulement vers l'avant : un numéro déjà donné ne revient jamais.",
    "Only forward: a number that was given never comes back.",
    "Solo hacia delante: un número ya dado nunca vuelve.",
    "Nur vorwärts: Eine vergebene Nummer kommt nie wieder.",
    "Solo in avanti: un numero già dato non torna mai.",
);
const REPLACE_VALUES: Names = Names::new(
    "Remplacer les valeurs déjà saisies par le résultat du calcul",
    "Replace the values already typed with the result of the calculation",
    "Sustituir los valores ya escritos por el resultado del cálculo",
    "Bereits eingegebene Werte durch das Ergebnis der Berechnung ersetzen",
    "Sostituire i valori già inseriti con il risultato del calcolo",
);
const LIST_NAMES: Names = Names::new("Liste", "List", "Lista", "Liste", "Elenco");
const TO: Names = Names::new("Vers", "To", "Hacia", "Zielobjekt", "Verso");
const PLACE: Names = Names::new("Place", "Place", "Posición", "Position", "Posizione");
const AT_FIRST: Names = Names::new(
    "En premier",
    "First",
    "En primer lugar",
    "An erster Stelle",
    "Per primo",
);
const AT_END: Names = Names::new("À la fin", "At the end", "Al final", "Am Ende", "Alla fine");
const REQUIRED_NAMES: Names = Names::new(
    "Obligatoire",
    "Required",
    "Obligatorio",
    "Pflichtfeld",
    "Obbligatorio",
);
const CONSTRAINT: Names = Names::new(
    "Contrainte",
    "Constraint",
    "Restricción",
    "Bedingung",
    "Vincolo",
);
const CONSTRAINT_HELP: Names = Names::new(
    "La fiche choisie doit remplir ce guard. Sinon, rien ne s'enregistre.",
    "The record chosen has to meet this guard. Otherwise, nothing is saved.",
    "La ficha elegida debe cumplir este guard. Si no, no se guarda nada.",
    "Der gewählte Eintrag muss diesen Guard erfüllen. Sonst wird nichts gespeichert.",
    "La scheda scelta deve soddisfare questo guard. Altrimenti non si salva nulla.",
);
const SEARCH_FILTER: Names = Names::new(
    "Filtre de recherche",
    "Search filter",
    "Filtro de búsqueda",
    "Suchfilter",
    "Filtro di ricerca",
);
const SEARCH_FILTER_HELP: Names = Names::new(
    "La recherche ne propose que les fiches qui remplissent ce guard. Rien n'est refusé.",
    "The search only offers the records that meet this guard. Nothing is refused.",
    "La búsqueda solo propone las fichas que cumplen este guard. No se rechaza nada.",
    "Die Suche schlägt nur Einträge vor, die diesen Guard erfüllen. Nichts wird abgelehnt.",
    "La ricerca propone solo le schede che soddisfano questo guard. Non viene rifiutato nulla.",
);
const SEVERAL: Names = Names::new(
    "Plusieurs valeurs possibles",
    "Several values possible",
    "Varios valores posibles",
    "Mehrere Werte möglich",
    "Più valori possibili",
);
const ANSWERS: Names = Names::new("Plusieurs", "Several", "Varios", "Mehrere", "Più valori");
const AMONG_HELP: Names = Names::new(
    "Seules les personnes de cette équipe sont proposées. Vide : toute l'entreprise.",
    "Only the people of this team are offered. Empty: the whole company.",
    "Solo se proponen las personas de este equipo. Vacío: toda la empresa.",
    "Nur die Personen dieses Teams werden angeboten. Leer: das ganze Unternehmen.",
    "Vengono proposte solo le persone di questo team. Vuoto: tutta l'azienda.",
);
const OPENS_HELP: Names = Names::new(
    "Elles voient la fiche même si leur rôle les limite à leurs fiches. Modifier dépend toujours de leur rôle.",
    "They see the record even if their role limits them to their own. Changing it still depends on their role.",
    "Ven la ficha aunque su rol las limite a las suyas. Modificarla sigue dependiendo de su rol.",
    "Sie sehen den Eintrag, auch wenn ihre Rolle sie auf ihre eigenen beschränkt. Ändern hängt weiter von ihrer Rolle ab.",
    "Vedono la scheda anche se il loro ruolo le limita alle proprie. Modificarla dipende sempre dal ruolo.",
);
const TELLS_HELP: Names = Names::new(
    "La fiche montre aussi ce qui s'est passé sur celle d'où elle vient. Rien n'est recopié.",
    "The record also shows what happened on the one that it comes from. Nothing is copied.",
    "La ficha muestra también lo que pasó en aquella de la que viene. No se copia nada.",
    "Der Eintrag zeigt auch, was auf dem Eintrag geschah, von dem er kommt. Nichts wird kopiert.",
    "La scheda mostra anche ciò che è successo su quella da cui proviene. Nulla viene copiato.",
);
const OPENS_THESE: Names = Names::new(
    "Fiches qui s'ouvrent aux personnes désignées : {count}",
    "Records that open to the people named: {count}",
    "Fichas que se abren a las personas designadas: {count}",
    "Einträge, die für die genannten Personen sichtbar werden: {count}",
    "Schede che si aprono alle persone indicate: {count}",
);
const ONLY_HELP: Names = Names::new(
    "Cocher une ligne décoche l'autre : l'adresse de facturation d'un compte, par exemple.",
    "Ticking a line unticks the other one: the billing address of an account, for example.",
    "Marcar una línea desmarca la otra: la dirección de facturación de una cuenta, por ejemplo.",
    "Das Ankreuzen einer Zeile hebt die andere auf: etwa die Rechnungsadresse einer Firma.",
    "Spuntare una riga toglie la spunta all'altra: l'indirizzo di fatturazione di un'azienda, per esempio.",
);
const ONLY_THESE: Names = Names::new(
    "Fiches avec plusieurs lignes cochées : {count}. La plus récente reste cochée.",
    "Records with several ticked lines: {count}. The most recent one stays ticked.",
    "Fichas con varias líneas marcadas: {count}. La más reciente sigue marcada.",
    "Einträge mit mehreren angekreuzten Zeilen: {count}. Die neueste bleibt angekreuzt.",
    "Schede con più righe spuntate: {count}. La più recente resta spuntata.",
);
const ALWAYS_HELP: Names = Names::new(
    "La première ligne est cochée d'office. Non : une fiche peut n'en avoir aucune.",
    "The first line is ticked automatically. No: a record can have none.",
    "La primera línea se marca automáticamente. No: una ficha puede no tener ninguna.",
    "Die erste Zeile wird automatisch angekreuzt. Nein: Ein Eintrag kann keine haben.",
    "La prima riga viene spuntata automaticamente. No: una scheda può non averne nessuna.",
);
const REPEATABLE: Names = Names::new(
    "Répétable dans une fiche",
    "Repeatable in a record",
    "Repetible en una ficha",
    "In einem Eintrag wiederholbar",
    "Ripetibile in una scheda",
);
const PERSONAL_HELP: Names = Names::new(
    "Permet de reconnaître quelqu'un. Dans la fiche d'un contact, la valeur est vidée quand la personne est anonymisée.",
    "It can tell who someone is. In the record of a contact, the value is emptied when the person is anonymised.",
    "Permite reconocer a alguien. En la ficha de un contacto, el valor se vacía cuando se anonimiza a la persona.",
    "Daran lässt sich jemand erkennen. Im Eintrag eines Kontakts wird der Wert geleert, wenn die Person anonymisiert wird.",
    "Permette di riconoscere qualcuno. Nella scheda di un contatto, il valore viene svuotato quando la persona viene anonimizzata.",
);
const PERSONAL_GROUP: Names = Names::new(
    "Oui, comme le groupe qui contient ce champ.",
    "Yes, like the group that has this field.",
    "Sí, como el grupo que contiene este campo.",
    "Ja, wie die Gruppe, die dieses Feld enthält.",
    "Sì, come il gruppo che contiene questo campo.",
);
const SEARCHABLE_HELP: Names = Names::new(
    "Ce qu'on tape avec Ctrl+K est aussi cherché dans ce champ.",
    "What people type with Ctrl+K is also looked for in this field.",
    "Lo que se escribe con Ctrl+K también se busca en este campo.",
    "Was mit Strg+K eingegeben wird, wird auch in diesem Feld gesucht.",
    "Ciò che si scrive con Ctrl+K viene cercato anche in questo campo.",
);
const MASKED_HELP: Names = Names::new(
    "Seuls les derniers caractères sont affichés, partout. Voir la valeur entière est noté dans l'historique.",
    "Only the last characters are shown, everywhere. Seeing the whole value is noted in the history.",
    "Solo se muestran los últimos caracteres, en todas partes. Ver el valor entero queda anotado en el historial.",
    "Überall werden nur die letzten Zeichen angezeigt. Wer den ganzen Wert ansieht, steht im Verlauf.",
    "Vengono mostrati solo gli ultimi caratteri, ovunque. Vedere il valore intero viene annotato nella cronologia.",
);
const ADMINISTRATORS: Names = Names::new(
    "Un administrateur le peut toujours.",
    "An administrator always can.",
    "Un administrador siempre puede.",
    "Ein Administrator kann es immer.",
    "Un amministratore può sempre farlo.",
);
const SEEN_BY_ROLE: Names = Names::new(
    "{role} peut voir en entier",
    "{role} can see it whole",
    "{role} puede verlo entero",
    "{role} kann den ganzen Wert sehen",
    "{role} può vederlo per intero",
);
const APPROVED_BY_ROLE: Names = Names::new(
    "{role} peut valider",
    "{role} can approve",
    "{role} puede aprobar",
    "{role} kann freigeben",
    "{role} può approvare",
);
const APPROVAL_HELP: Names = Names::new(
    "L'ancienne valeur reste utilisée jusqu'à la validation. Sans rôle choisi, seuls les administrateurs peuvent valider.",
    "The old value stays in use until it is approved. Without any role, only administrators can approve.",
    "El valor anterior se sigue usando hasta la aprobación. Sin ningún rol elegido, solo los administradores pueden aprobar.",
    "Bis zur Freigabe gilt der alte Wert. Ohne gewählte Rolle können nur Administratoren freigeben.",
    "Il vecchio valore resta in uso fino all'approvazione. Senza ruoli scelti, solo gli amministratori possono approvare.",
);
const NEVER_THEIR_OWN: Names = Names::new(
    "Un administrateur le peut toujours, sauf pour son propre changement.",
    "An administrator always can, except for their own change.",
    "Un administrador siempre puede, salvo para su propio cambio.",
    "Ein Administrator kann es immer, außer bei der eigenen Änderung.",
    "Un amministratore può sempre farlo, tranne per la propria modifica.",
);
const WAITING: Names = Names::new(
    "Changements en attente ({count})",
    "Waiting changes ({count})",
    "Cambios pendientes ({count})",
    "Offene Änderungen ({count})",
    "Modifiche in attesa ({count})",
);
const WAITING_HELP: Names = Names::new(
    "Ce champ ne sera plus à valider. Dites ce que deviennent les changements déjà demandés.",
    "This field will no longer need approval. Say what becomes of the changes already requested.",
    "Este campo ya no necesitará aprobación. Indique qué pasa con los cambios ya solicitados.",
    "Dieses Feld braucht keine Freigabe mehr. Geben Sie an, was mit den bereits angefragten Änderungen geschieht.",
    "Questo campo non dovrà più essere approvato. Indichi che cosa succede alle modifiche già richieste.",
);
const ACCEPT_THEM: Names = Names::new(
    "Les accepter",
    "Accept them",
    "Aceptarlos",
    "Annehmen",
    "Accettarle",
);
const CANCEL_THEM: Names = Names::new(
    "Les annuler",
    "Cancel them",
    "Anularlos",
    "Aufheben",
    "Annullarle",
);
const NORM_NAMES: Names = Names::new("Norme", "Format", "Norma", "Norm", "Norma");
const OF_COMPANY: Names = Names::new(
    "De l'entreprise",
    "Of the company",
    "De la empresa",
    "Des Unternehmens",
    "Dell'azienda",
);
const OF_CRM: Names = Names::new("Du CRM", "Of the CRM", "Del CRM", "Des CRM", "Del CRM");
const MINIMUM: Names = Names::new("Minimum", "Minimum", "Mínimo", "Minimum", "Minimo");
const MAXIMUM: Names = Names::new("Maximum", "Maximum", "Máximo", "Maximum", "Massimo");
const EMPTY_LIMIT: Names = Names::new(
    "Vide : pas de limite.",
    "Empty: no limit.",
    "Vacío: sin límite.",
    "Leer: keine Grenze.",
    "Vuoto: nessun limite.",
);
const LIMIT_NAMES: [(Names, Names); 2] = [
    (
        Names::new(
            "Pas avant",
            "Not before",
            "No antes de",
            "Nicht vor",
            "Non prima di",
        ),
        Names::new(
            "Premier jour",
            "First day",
            "Primer día",
            "Erster Tag",
            "Primo giorno",
        ),
    ),
    (
        Names::new(
            "Pas après",
            "Not after",
            "No después de",
            "Nicht nach",
            "Non dopo",
        ),
        Names::new(
            "Dernier jour",
            "Last day",
            "Último día",
            "Letzter Tag",
            "Ultimo giorno",
        ),
    ),
];
const NOTHING: Names = Names::new(
    "Aucune limite",
    "No limit",
    "Sin límite",
    "Keine Grenze",
    "Nessun limite",
);
const DAY_OF_ENTRY: Names = Names::new(
    "Le jour de la saisie",
    "The day of entry",
    "El día en que se escribe",
    "Tag der Eingabe",
    "Il giorno dell'inserimento",
);
const FIXED_DAY: Names = Names::new(
    "Une date fixe",
    "A fixed date",
    "Una fecha fija",
    "Festes Datum",
    "Una data fissa",
);

/// Only for programs: on the screen, all of it is in sight.
const HOW_TO: Names = Names::new(
    "Décrivez l'action avec un type pour avoir ses réglages. Pour relier à un objet qui existe : « link ». Pour des lignes propres à cet objet, comme des activités : l'action « Ajouter une table liée » de l'objet.",
    "Describe the action with a type to have its settings. To link to an object that exists: “link”. For lines of this object's own, such as activities: the action “Add a linked table” of the object.",
    "Describa la acción con un tipo para tener sus ajustes. Para enlazar con un objeto que existe: «link». Para líneas propias de este objeto, como actividades: la acción «Añadir una tabla vinculada» del objeto.",
    "Beschreiben Sie die Aktion mit einem Typ, um seine Einstellungen zu erhalten. Für eine Verknüpfung mit einem vorhandenen Objekt: „link“. Für eigene Zeilen dieses Objekts, etwa Aktivitäten: die Aktion „Verknüpfte Tabelle hinzufügen“ des Objekts.",
    "Descriva l'azione con un tipo per avere le sue impostazioni. Per collegare a un oggetto che esiste: «link». Per righe proprie di questo oggetto, come le attività: l'azione «Aggiungi una tabella collegata» dell'oggetto.",
);
const WITHIN_REACH: Names = Names::new(
    "Seulement de ce module et de ceux dont il a besoin. Pour un autre, faites d'abord « Modifier le module », dans « A besoin de ».",
    "Only of this module and of those that it needs. For another one, first use “Change the module”, in “Needs”.",
    "Solo de este módulo y de los que necesita. Para otro, use primero «Modificar el módulo», en «Necesita».",
    "Nur aus diesem Modul und aus denen, die es benötigt. Für ein anderes zuerst „Modul ändern“ verwenden, unter „Benötigt“.",
    "Solo di questo modulo e di quelli di cui ha bisogno. Per un altro, usi prima «Modifica il modulo», in «Ha bisogno di».",
);

fn after(names: &Labels) -> Labels {
    let first = || names.iter().next().map(|(_, name)| name);
    Labels::in_each(|read| {
        let name = names.get(read).or_else(first).unwrap_or_default();
        match read {
            Language::Fr => format!("Après {name}"),
            Language::En => format!("After {name}"),
            Language::Es => format!("Después de {name}"),
            Language::De => format!("Nach {name}"),
            Language::It => format!("Dopo {name}"),
        }
    })
}

/// Every parameter, whatever the type: each tells when it is asked. `given`: what a program
/// said so far.
async fn parameters(
    tx: &mut TenantTx,
    tables: &'static [Table],
    place: &Place,
    known: Option<&Known>,
    given: &Given,
) -> Result<Vec<Parameter>> {
    let fields: Vec<_> = known.iter().map(|known| &known.field).collect();
    parameters_with(tx, tables, place, known, &[given], &fields).await
}

/// The same for several fields at once: `given` is what was said of each one, and `has` those
/// that are there.
pub async fn parameters_with(
    tx: &mut TenantTx,
    tables: &'static [Table],
    place: &Place,
    known: Option<&Known>,
    given: &[&Given],
    has: &[&Field],
) -> Result<Vec<Parameter>> {
    use ParameterKind::{Choice, Date, Number, YesNo};
    let languages = culture::languages(tx).await?;
    let new = known.is_none();
    let now = known.map(|known| &known.field);
    let mut all = asked::names(&languages, new);
    if new && let Some(name) = all.first_mut() {
        // In a company that works in English, it already tells what the key comes from.
        name.help.get_or_insert_with(|| EXAMPLE.into());
    }
    all.push(asked::key(new));

    let is_group = now.is_some_and(|field| field.field_type == FieldType::Object);
    let types = ALL_TYPES.into_iter().filter(|one| match one {
        // Neither in a group nor in an event.
        FieldType::Link | FieldType::File => place.takes_links,
        FieldType::Object => !place.is_event && (new || is_group),
        _ => true,
    });
    let types = types.map(|one| {
        let choice = ParameterChoice::new(one.name(), type_names(one));
        match one {
            _ if place.is_event || is_group => choice,
            FieldType::Object => choice.help(GROUP_EXAMPLE),
            FieldType::File if new => choice.help(FILE_HELP),
            _ => choice.help(TYPE_HELP),
        }
    });
    let stuck = known.and_then(|known| match known.used {
        _ if is_group => Some(Error::conflict(Reason::GroupStays)),
        true => Some(Error::conflict(Reason::TypeInUse)),
        false => None,
    });
    all.push(
        Parameter::new(TYPE, TYPE_NAMES, GENERAL, Choice)
            .required()
            .choices(types.collect())
            .off(stuck.as_ref()),
    );
    let formats = FieldType::Text.formats().iter().copied();
    all.push(
        Parameter::new(FORMAT, FORMAT_NAMES, GENERAL, Choice)
            .required()
            .choices(formats.map(format_choice).collect())
            .when(TYPE, &["text"]),
    );
    let calculates = place.table.is_some() && !place.is_event && !is_group;
    if let Some(table) = place.table.filter(|_| calculates) {
        let now = now.map(|field| field.id);
        let sources = gathered_building::offered(tx, tables, table, now).await?;
        let related = gathered_building::parameters(&sources, given, GENERAL);
        all.extend(calculated(known, (!sources.is_empty()).then_some(related)));
        all.extend(numbered(tx, place, known).await?);
    }
    let reached = reachable(tx, place, given, has).await?;
    all.push(
        Parameter::new(LIST, LIST_NAMES, GENERAL, Choice)
            .required()
            .choices(reached.lists)
            .when(TYPE, &["list"]),
    );
    if place.takes_links {
        all.push(
            Parameter::new(TARGET, TO, GENERAL, Choice)
                .required()
                .choices(reached.objects)
                .when(TYPE, &["link"]),
        );
    }
    if now.is_none_or(|field| field.archived_at.is_none()) {
        let others = place.others(now.map(|field| field.id));
        let last = others.len().checked_sub(1);
        let places = others.iter().enumerate().map(|(at, one)| {
            // What is not there yet goes last.
            let names = match new && Some(at) == last {
                true => AT_END.into(),
                false => after(&one.labels),
            };
            ParameterChoice::new(one.key.clone(), names)
        });
        let first = ParameterChoice::new(FIRST, AT_FIRST);
        all.push(
            Parameter::new(AFTER, PLACE, GENERAL, Choice)
                .required()
                .choices([first].into_iter().chain(places).collect()),
        );
    }

    all.push(Parameter::new(REQUIRED, REQUIRED_NAMES, ENTRY, YesNo).required());
    if place.takes_links {
        // Those of a target that is said now, rather than those of the one that it has.
        let said = given.iter().filter_map(|given| text(given, TARGET));
        let mut targets: BTreeSet<&str> = said.collect();
        if targets.is_empty() || known.is_none() {
            targets.extend(has.iter().filter_map(|field| field.target.as_deref()));
        }
        let mut guards: Vec<ParameterChoice> = Vec::new();
        for target in targets {
            let all = match asked::guards(tx, target).await {
                // One that nobody knows is refused on its own.
                Err(Error::NotFound) => Vec::new(),
                guards => guards?.all,
            };
            for (key, names) in all {
                if !guards.iter().any(|one| one.value == key) {
                    guards.push(ParameterChoice::new(key, names));
                }
            }
        }
        for (key, names, help) in [
            (GUARD, CONSTRAINT, CONSTRAINT_HELP),
            (SEARCH_GUARD, SEARCH_FILTER, SEARCH_FILTER_HELP),
        ] {
            let guard = Parameter::new(key, names, ENTRY, Choice).help(help);
            all.push(guard.choices(guards.clone()).when(TYPE, &["link"]));
        }
        if sources::takes(place.table) {
            let tells = Parameter::new(TELLS_HISTORY, sources::TELLS, ENTRY, YesNo).required();
            let tells = tells.help(TELLS_HELP).when(TYPE, &["link"]);
            all.push(tells.unless(TARGET, &[named::USER, named::TEAM]));
        }
        all.extend(people(tx, place, known).await?);
    }
    let several = Parameter::new(MULTIPLE, ANSWERS, ENTRY, YesNo)
        .required()
        .help(SEVERAL);
    all.push(several.when(TYPE, &["text", "number", "date", "boolean", "list", "link"]));
    if place.takes_links {
        let of = |one: Parameter| one.required().when(TYPE, &["file"]);
        let accepts = Parameter::new(ACCEPTS, held::ACCEPTED, ENTRY, Choice);
        all.push(of(accepts.choices(accepted()).help(ACCEPTED_HELP)));
        let several = Parameter::new(MULTIPLE, SEVERAL_FILES, ENTRY, YesNo);
        all.push(of(several.help(SEVERAL_FILES_HELP)));
        let largest = Parameter::new(MAX_SIZE, held::LARGEST, ENTRY, Number);
        all.push(of(largest.help(LARGEST_HELP)));
    }
    if !place.is_event {
        let repeatable = Parameter::new(MULTIPLE, ANSWERS, ENTRY, YesNo)
            .required()
            .help(REPEATABLE);
        all.push(repeatable.when(TYPE, &["object"]));
    }
    if let Some(known) = known {
        let personal = Parameter::new(PERSONAL, personal::NAMES, ENTRY, YesNo).required();
        all.push(match known.personal_group {
            true => personal.read_only().help(PERSONAL_GROUP),
            false => personal.help(PERSONAL_HELP),
        });
        if !place.is_event {
            all.push(searchable());
        }
    }
    all.push(
        Parameter::new(NORM, NORM_NAMES, ENTRY, Choice)
            .choices(norms(tx, &languages).await?)
            .when(TYPE, &["text"])
            .when(FORMAT, &["single_line", "multiline"]),
    );
    let number = |key, names| Parameter::new(key, names, ENTRY, Number).when(TYPE, &["number"]);
    all.push(number("minimum", MINIMUM));
    all.push(number("maximum", MAXIMUM).help(EMPTY_LIMIT));
    for ((kind, day), (names, day_names)) in LIMITS.into_iter().zip(LIMIT_NAMES) {
        let choices = vec![
            ParameterChoice::new(NO_LIMIT, NOTHING),
            ParameterChoice::new(TODAY, DAY_OF_ENTRY),
            ParameterChoice::new(FIXED, FIXED_DAY),
        ];
        let limit = Parameter::new(kind, names, ENTRY, Choice).required();
        all.push(limit.choices(choices).when(TYPE, &["date"]));
        let day = Parameter::new(day, day_names, ENTRY, Date).required();
        all.push(day.when(TYPE, &["date"]).when(kind, &[FIXED]));
    }
    all.extend(one_row(tx, place, known).await?);
    if place.table.is_some() && !place.is_event {
        let roles: Vec<(Uuid, String)> = sqlx::query_as(
            "SELECT id, name FROM kernel.roles WHERE NOT is_admin ORDER BY lower(name), id",
        )
        .fetch_all(tx.conn())
        .await?;
        all.extend(privacy(&roles));
        let waiting = match now.filter(|field| field.needs_approval) {
            Some(field) => approvals::count(tx, field.id).await?,
            None => 0,
        };
        all.extend(approval(&roles, waiting));
    }
    if calculates {
        for one in all.iter_mut().filter(|one| is_for_typing(&one.key)) {
            one.when.push(When {
                key: FILLED_BY,
                values: &[BY_HAND],
                except: false,
            });
        }
        for one in all.iter_mut().filter(|one| is_not_of_number(&one.key)) {
            one.when.push(When {
                key: FILLED_BY,
                values: &[BY_NUMBER],
                except: true,
            });
        }
    }
    Ok(all)
}

/// Who gives its value: someone, or the CRM from others. `related`: what is asked when they are
/// other records, if some can lead there.
fn calculated(known: Option<&Known>, related: Option<Vec<Parameter>>) -> Vec<Parameter> {
    let of = |one: Parameter| {
        let one = one.required();
        one.when(TYPE, &["text", "number", "date", "boolean"])
    };
    let choices = vec![
        ParameterChoice::new(BY_HAND, BY_HAND_NAMES),
        ParameterChoice::new(BY_FORMULA, BY_FORMULA_NAMES).help(BY_FORMULA_HELP),
    ];
    let filled = || Parameter::new(FILLED_BY, FILLED, GENERAL, ParameterKind::Choice).required();
    let number = ParameterChoice::new(BY_NUMBER, BY_NUMBER_NAMES).help(BY_NUMBER_HELP);
    let of_text = choices.iter().cloned().chain([number]).collect();
    let with_related = ParameterChoice::new(BY_RELATED, BY_RELATED_NAMES).help(BY_FORMULA_HELP);
    let more = related.is_some().then_some(with_related);
    let with_more = choices.iter().cloned().chain(more).collect();
    let formula = Parameter::new(FORMULA, FORMULA_NAMES, GENERAL, ParameterKind::Formula);
    let mut all = vec![
        filled().choices(of_text).when(TYPE, &["text"]),
        filled().choices(with_more).when(TYPE, &["number", "date"]),
        // A yes or no does not come from several records.
        filled().choices(choices).when(TYPE, &["boolean"]),
        of(formula).when(FILLED_BY, &[BY_FORMULA]),
    ];
    let related = related.into_iter().flatten();
    all.extend(related.map(|one| {
        match one.when.iter().any(|when| when.key == TYPE) {
            true => one.when(FILLED_BY, &[BY_RELATED]),
            false => one
                .when(TYPE, &["number", "date"])
                .when(FILLED_BY, &[BY_RELATED]),
        }
    }));
    if known.is_some_and(|known| known.used && !known.field.is_calculated()) {
        let known = Parameter::new(FORMULA_KNOWN, REPLACE_VALUES, GENERAL, ParameterKind::Check);
        all.push(of(known).when(FILLED_BY, &[BY_FORMULA, BY_RELATED]));
    }
    all
}

/// What gives the numbers of a field.
async fn numbered(
    tx: &mut TenantTx,
    place: &Place,
    known: Option<&Known>,
) -> Result<Vec<Parameter>> {
    use ParameterKind::{Check, Number, Text};
    let of = |one: Parameter| one.when(TYPE, &["text"]).when(FILLED_BY, &[BY_NUMBER]);
    let counter = Parameter::new(COUNTER_KEY, numbers::COUNTER, COUNTER, Text).help(COUNTER_HELP);
    let is_numbered = known.is_some_and(|known| known.field.is_numbered());
    let counter = match is_numbered {
        true => counter.read_only(),
        false => counter,
    };
    let digits = Parameter::new(DIGITS, numbers::DIGITS_NAMES, COUNTER, Number).required();
    let start = Parameter::new(START, numbers::START, COUNTER, Number).required();
    let rule = Parameter::new(RULE, numbers::RULE, COUNTER, Text);
    let mut all = vec![
        of(counter),
        of(digits.help(DIGITS_HELP)),
        of(start.help(START_HELP)),
        of(rule.help(RULE_HELP)),
    ];
    if let (Some(known), Some(table)) = (known.filter(|_| !is_numbered), place.table)
        && known.field.field_type == FieldType::Text
    {
        let count = numbers::without(tx, table.name, &known.field).await?;
        if count > 0 {
            let names = filled(NUMBER_THESE, "{count}", &count.to_string());
            let known = Parameter::new(NUMBERED_KNOWN, names, COUNTER, Check).required();
            all.push(of(known));
        }
    }
    Ok(all)
}

/// What a number cannot be: of several lines, or masked.
fn is_not_of_number(key: &str) -> bool {
    [FORMAT, MASKED, VISIBLE].contains(&key) || key.starts_with(SEEN_BY)
}

/// What is only asked of a value that someone types.
fn is_for_typing(key: &str) -> bool {
    let limits = LIMITS
        .iter()
        .any(|(kind, day)| [*kind, *day].contains(&key));
    let others = [
        REQUIRED,
        MULTIPLE,
        NORM,
        NEEDS_APPROVAL,
        ONLY_ONE,
        ONLY_KNOWN,
        ALWAYS_ONE,
    ];
    limits || others.contains(&key) || key.starts_with(APPROVERS)
}

/// Which members a field can name, and whether it shows them the record.
async fn people(tx: &mut TenantTx, place: &Place, known: Option<&Known>) -> Result<Vec<Parameter>> {
    use ParameterKind::{Check, Choice, YesNo};
    let teams: Vec<(Uuid, String)> =
        sqlx::query_as("SELECT id, name FROM kernel.teams ORDER BY lower(name), id")
            .fetch_all(tx.conn())
            .await?;
    let teams = teams
        .into_iter()
        .map(|(id, name)| ParameterChoice::new(id.to_string(), Labels::in_each(|_| name.clone())));
    let among = Parameter::new(AMONG_TEAM, named::AMONG, ENTRY, Choice).help(AMONG_HELP);
    let opens = Parameter::new(OPENS_RECORD, named::OPENS, PRIVACY, YesNo).required();
    const BOTH: [&str; 2] = [named::USER, named::TEAM];
    let of = |one: Parameter| one.when(TYPE, &["link"]).when(TARGET, &BOTH);
    let mut all = vec![
        among
            .choices(teams.collect())
            .when(TYPE, &["link"])
            .when(TARGET, &[named::USER]),
        of(opens.help(OPENS_HELP)),
    ];
    if let Some(known) = known.filter(|one| one.field.names().is_some() && !one.field.opens_record)
    {
        let tables: Vec<&Table> = place.table.into_iter().collect();
        let count = named::count(tx, &tables, &known.field).await?;
        if count > 0 {
            let names = filled(OPENS_THESE, "{count}", &count.to_string());
            let known = Parameter::new(OPENS_KNOWN, names, PRIVACY, Check).required();
            all.push(of(known).when(OPENS_RECORD, &["true"]));
        }
    }
    Ok(all)
}

/// Whether a single row of each record has it, for a yes or no of a table with several.
async fn one_row(
    tx: &mut TenantTx,
    place: &Place,
    known: Option<&Known>,
) -> Result<Vec<Parameter>> {
    use ParameterKind::{Check, YesNo};
    if !one::has_rows(tx, place.table).await? {
        return Ok(Vec::new());
    }
    let of = |one: Parameter| one.when(TYPE, &["boolean"]).required();
    let only = Parameter::new(ONLY_ONE, one::ONLY, ROWS, YesNo).help(ONLY_HELP);
    let mut all = vec![of(only)];
    if let Some(known) =
        known.filter(|one| one.field.field_type == FieldType::Boolean && !one.field.only_one)
    {
        let count = one::several(tx, place.table, &known.field).await?;
        if count > 0 {
            let names = filled(ONLY_THESE, "{count}", &count.to_string());
            let known = Parameter::new(ONLY_KNOWN, names, ROWS, Check);
            all.push(of(known).when(ONLY_ONE, &["true"]));
        }
    }
    let always = Parameter::new(ALWAYS_ONE, one::ALWAYS, ROWS, YesNo).help(ALWAYS_HELP);
    all.push(of(always).when(ONLY_ONE, &["true"]));
    Ok(all)
}

/// Whether the search of the whole CRM looks in its values.
pub fn searchable() -> Parameter {
    Parameter::new(SEARCHABLE, searchable::NAMES, ENTRY, ParameterKind::YesNo)
        .required()
        .help(SEARCHABLE_HELP)
        .when(TYPE, &searchable::TYPES)
}

/// What is told of a text, and to whom. Nothing else is masked.
fn privacy(roles: &[(Uuid, String)]) -> Vec<Parameter> {
    use ParameterKind::{Check, Number, YesNo};
    let text = |one: Parameter| {
        one.when(TYPE, &["text"])
            .when(FORMAT, &["single_line", "multiline"])
    };
    let masked = Parameter::new(MASKED, masked::MASKED, PRIVACY, YesNo);
    let visible = Parameter::new(VISIBLE, masked::VISIBLE, PRIVACY, Number);
    let mut all = vec![
        text(masked.required().help(MASKED_HELP)),
        text(visible.required()).when(MASKED, &["true"]),
    ];
    all.extend(roles.iter().map(|(id, role)| {
        let names = filled(SEEN_BY_ROLE, "{role}", role);
        let one = Parameter::new(format!("{SEEN_BY}{id}"), names, PRIVACY, Check);
        text(one.help(ADMINISTRATORS)).when(MASKED, &["true"])
    }));
    all
}

fn filled(names: Names, what: &str, with: &str) -> Labels {
    Labels::in_each(|language| names.get(language).replace(what, with))
}

/// Whether someone else accepts what changes, and who. `waiting`: how many changes wait. A
/// group has none of its own.
fn approval(roles: &[(Uuid, String)], waiting: i64) -> Vec<Parameter> {
    use ParameterKind::{Check, Choice, YesNo};
    let of = |one: Parameter| {
        one.when(
            TYPE,
            &["text", "number", "date", "boolean", "list", "link", "file"],
        )
    };
    let needed = Parameter::new(NEEDS_APPROVAL, approvals::NEEDED, CHANGES, YesNo);
    let mut all = vec![of(needed.required().help(APPROVAL_HELP))];
    all.extend(roles.iter().map(|(id, role)| {
        let names = filled(APPROVED_BY_ROLE, "{role}", role);
        let one = Parameter::new(format!("{APPROVERS}{id}"), names, CHANGES, Check);
        of(one.help(NEVER_THEIR_OWN)).when(NEEDS_APPROVAL, &["true"])
    }));
    if waiting > 0 {
        let names = filled(WAITING, "{count}", &waiting.to_string());
        let settled = Parameter::new(approvals::SETTLED, names, CHANGES, Choice);
        let choices = vec![
            ParameterChoice::new("accept", ACCEPT_THEM),
            ParameterChoice::new("cancel", CANCEL_THEM),
        ];
        let settled = settled.required().help(WAITING_HELP).choices(choices);
        all.push(of(settled).when(NEEDS_APPROVAL, &["false"]));
    }
    all
}

/// The lists and the objects to choose from.
struct Reached {
    lists: Vec<ParameterChoice>,
    objects: Vec<ParameterChoice>,
}

/// One that is given is there even out of reach: its refusal tells which module it takes. So
/// is the one that the field has.
async fn reachable(
    tx: &mut TenantTx,
    place: &Place,
    given: &[&Given],
    has: &[&Field],
) -> Result<Reached> {
    let all = modules::find_all(tx).await?;
    let blocks = tx.blocks();
    let reach = place.reach(&all);
    let name_of = |key: &str| {
        let own = all.iter().find(|one| one.key == key);
        let block = blocks.iter().find(|block| block.key == key);
        own.map(|one| one.labels.clone())
            .or_else(|| block.map(|block| block.names.into()))
            .unwrap_or_default()
    };
    let is_known = |name: &str, key: &str| {
        let mut has = has.iter().filter_map(|field| match name {
            LIST => field.list.as_deref(),
            _ => field.target.as_deref(),
        });
        let mut said = given.iter().filter_map(|given| text(given, name));
        said.any(|one| one == key) || has.any(|one| one == key)
    };
    let lists: Vec<(String, Jsonb<Labels>, String)> = sqlx::query_as(
        "SELECT key, labels, coalesce(own_module, 'base') FROM schemas.lists
         WHERE own_module IS NULL OR NOT schemas.is_archived('m_' || own_module || '.')
         ORDER BY module, key",
    )
    .fetch_all(tx.conn())
    .await?;
    let lists = lists.into_iter();
    let lists = lists.filter(|(key, _, module)| reach.contains(module) || is_known(LIST, key));
    let lists = lists.map(|(key, labels, _)| ParameterChoice::new(key, labels.0));
    let lists = lists.collect();
    let structure = tx.structure().await?;
    let objects: Vec<_> = (structure.tables.iter())
        .filter(|table| table.kind == TableKind::Object)
        .filter_map(|table| Some((table.target?, table.one)))
        .collect();
    let mut from = reach.clone();
    let others = objects
        .iter()
        .filter(|(target, _)| is_known(TARGET, target));
    for (target, _) in others {
        let module = block_of(target).to_owned();
        if !from.contains(&module) {
            from.push(module);
        }
    }
    let people = [
        (named::USER, named::MEMBER_NAMES),
        (named::TEAM, named::TEAM_NAMES),
    ];
    let people = people.map(|(target, names)| ParameterChoice::new(target, names));
    let mut choices = Vec::new();
    for module in &from {
        let group = name_of(module);
        for (target, names) in &objects {
            let here = reach.contains(module) || is_known(TARGET, target);
            if here && block_of(target) == module {
                choices.push(ParameterChoice::new(*target, *names).group(group.clone()));
            }
        }
    }
    choices.extend(people);
    Ok(Reached {
        objects: choices,
        lists,
    })
}

/// Those of the CRM, then those of the tenant, by name.
async fn norms(tx: &mut TenantTx, languages: &[Language]) -> Result<Vec<ParameterChoice>> {
    let all: Vec<Norm> = sqlx::query_as("SELECT * FROM schemas.norms ORDER BY key")
        .fetch_all(tx.conn())
        .await?;
    let own = languages.first().copied().unwrap_or(Language::En);
    let mut all: Vec<_> = (all.into_iter())
        .map(|norm| {
            let name = norm.labels.get(own).unwrap_or(&norm.key).to_lowercase();
            (norm.module.is_none(), name, norm)
        })
        .collect();
    all.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    let choices = all.into_iter().map(|(is_own, _, norm)| {
        let group = match is_own {
            true => OF_COMPANY,
            false => OF_CRM,
        };
        ParameterChoice::new(norm.key, norm.labels).group(group)
    });
    Ok(choices.collect())
}

/// What it has until something else is said. Another type starts from nothing.
pub fn start(place: &Place, known: Option<&Known>, given: &Given) -> Given {
    let now = known.map(|known| &known.field);
    let was = now.map_or(FieldType::Text, |field| field.field_type);
    let field_type = read(given.get(TYPE)).unwrap_or(was);
    let mut all = Given::new();
    if let Some(known) = known {
        all.extend(labels_told(&known.field.labels));
        all.insert(KEY.to_owned(), json!(known.field.key));
        let personal = known.field.personal || known.personal_group;
        all.insert(PERSONAL.to_owned(), json!(personal));
        all.insert(SEARCHABLE.to_owned(), json!(known.field.searchable));
    }
    all.insert(TYPE.to_owned(), json!(was));
    let formula = now.and_then(|field| field.formula.as_ref());
    let related = gathered_building::start(now);
    let numbering = now.and_then(|field| field.numbering.as_ref());
    let filled_by = match (formula, &related, numbering) {
        (Some(_), Some(_), _) => BY_RELATED,
        (Some(_), None, _) => BY_FORMULA,
        (None, _, Some(_)) => BY_NUMBER,
        (None, _, None) => BY_HAND,
    };
    all.insert(DIGITS.to_owned(), json!(numbers::DIGITS));
    all.insert(START.to_owned(), json!(1));
    if let Some(numbering) = numbering {
        all.insert(COUNTER_KEY.to_owned(), json!(numbering.counter));
        all.insert(DIGITS.to_owned(), json!(numbering.digits));
        all.insert(START.to_owned(), json!(numbering.start));
        all.insert(RULE.to_owned(), json!(numbering.rule));
    }
    all.insert(FILLED_BY.to_owned(), json!(filled_by));
    if let Some(related) = related {
        let told = related.into_iter().filter(|(_, value)| !value.is_null());
        all.extend(told.map(|(key, value)| (key.to_owned(), value)));
    } else if let Some(formula) = formula {
        all.insert(FORMULA.to_owned(), json!(formula));
    }
    let before = place.before(now.map(|field| field.id));
    all.insert(AFTER.to_owned(), json!(before));
    let required = now.is_some_and(|field| field.required);
    all.insert(REQUIRED.to_owned(), json!(required));
    let same = now.filter(|field| field.field_type == field_type);
    let multiple = same.is_some_and(|field| field.multiple);
    all.insert(MULTIPLE.to_owned(), json!(multiple));
    let usual = field_type.formats().first().copied();
    let format = same.and_then(|field| field.format).or(usual);
    let mut more = vec![(FORMAT, json!(format))];
    for (kind, _) in LIMITS {
        more.push((kind, json!(NO_LIMIT)));
    }
    if field_type == FieldType::Text && same.is_none() {
        all.insert(MASKED.to_owned(), json!(false));
        all.insert(VISIBLE.to_owned(), json!(visible_characters()));
    }
    if field_type == FieldType::Link {
        let opens = same.is_some_and(|field| field.opens_record);
        all.insert(OPENS_RECORD.to_owned(), json!(opens));
        let tells = same.is_some_and(|field| field.tells_history);
        all.insert(TELLS_HISTORY.to_owned(), json!(tells));
    }
    if field_type == FieldType::Boolean {
        let (only, always) = same.map_or((false, false), |one| (one.only_one, one.always_one));
        all.insert(ONLY_ONE.to_owned(), json!(only));
        all.insert(ALWAYS_ONE.to_owned(), json!(always));
    }
    if field_type == FieldType::File {
        let (accepts, size) = same.map_or((None, None), |field| (field.accepts, field.max_size));
        let (accepts, size) = file_rules(field_type, accepts, size);
        all.insert(ACCEPTS.to_owned(), json!(accepts));
        all.insert(MAX_SIZE.to_owned(), json!(size));
    }
    let approved = now.is_some_and(|field| field.needs_approval);
    if field_type != FieldType::Object {
        all.insert(NEEDS_APPROVAL.to_owned(), json!(approved));
    }
    for role in now.iter().flat_map(|field| &field.approvers) {
        all.insert(format!("{APPROVERS}{role}"), json!(true));
    }
    if let Some(field) = same {
        for role in &field.seen_by {
            all.insert(format!("{SEEN_BY}{role}"), json!(true));
        }
        more.extend([
            (LIST, json!(field.list)),
            (TARGET, json!(field.target)),
            (AMONG_TEAM, json!(field.among_team)),
            (NORM, json!(field.norm)),
            (MASKED, json!(field.masked)),
            (VISIBLE, json!(field.visible_characters)),
        ]);
        // The guards are about the object that it leads to.
        if text(given, TARGET).is_none_or(|target| Some(target) == field.target.as_deref()) {
            more.push((GUARD, json!(field.guard)));
            more.push((SEARCH_GUARD, json!(field.search_guard)));
        }
        for ((kind, key), limit) in LIMITS.into_iter().zip([&field.minimum, &field.maximum]) {
            match limit {
                Some(limit) if *limit == json!(TODAY) => more.push((kind, json!(TODAY))),
                Some(limit) => {
                    more.push((kind, json!(FIXED)));
                    more.push((key, limit.clone()));
                }
                None => {}
            }
        }
    }
    for (key, value) in more {
        if !value.is_null() {
            all.insert(key.to_owned(), value);
        }
    }
    all
}

pub async fn form(
    tx: &mut TenantTx,
    known: &'static [Table],
    site: &Site,
    key: &str,
    given: &Given,
) -> Result<Option<Form>> {
    if let Some(field) = counting(tx, site, key).await? {
        let next = Parameter::new(NEXT, numbers::NEXT, GENERAL, ParameterKind::Number);
        let parameters = vec![next.required().help(NEXT_HELP)];
        let now = numbers::next_for(tx, &field).await?;
        return Ok(Some(Form {
            groups: asked::groups(&parameters),
            parameters,
            start: Given::from_iter([(NEXT.to_owned(), json!(now))]),
            ..Form::default()
        }));
    }
    let Some((place, of)) = at(tx, known, site, key).await? else {
        return Ok(None);
    };
    let mut start = start(&place, of.as_ref(), given);
    if of.is_none() {
        let key = text(given, "labels.en").map(|name| key_for(&place, name));
        start.insert(KEY.to_owned(), json!(key));
    }
    let mut now = start.clone();
    now.extend(given.clone());
    let mut parameters = parameters(tx, known, &place, of.as_ref(), given).await?;
    parameters.retain(|one| one.applies(&now));
    start.retain(|key, _| parameters.iter().any(|one| one.key == *key));
    for one in &mut parameters {
        one.help = match one.key.as_str() {
            TYPE => Some(HOW_TO.into()),
            LIST | TARGET => Some(WITHIN_REACH.into()),
            FORMULA => Some(FORMULA_HOW.into()),
            RULE => Some(RULE_HOW.into()),
            _ => one.help.take(),
        };
    }
    if place.is_event {
        parameters.push(event_building::agreed());
    }
    let version = match &of {
        Some(of) => {
            let dates = elements::dates(tx, &[(FIELDS, of.field.id)]).await?;
            Some(dates.version.to_string())
        }
        None => None,
    };
    Ok(Some(Form {
        groups: asked::groups(&parameters),
        parameters,
        start,
        version,
        ..Form::default()
    }))
}

pub fn key_for(place: &Place, name: &str) -> String {
    let taken: Vec<_> = place.beside.iter().map(|one| one.key.clone()).collect();
    keys::of_field(name, &taken)
}

/// The field whose counter goes further with this action.
async fn counting(tx: &mut TenantTx, site: &Site, key: &str) -> Result<Option<Field>> {
    let (ADVANCE, Site::Element(element)) = (key, site) else {
        return Ok(None);
    };
    let mut all = numbers::counters(tx).await?.into_iter();
    Ok(all.find(|field| field.id == element.id))
}

/// Where the action is done. None if it is another one.
async fn at(
    tx: &mut TenantTx,
    known: &'static [Table],
    site: &Site,
    key: &str,
) -> Result<Option<(Place, Option<Known>)>> {
    let Site::Element(element) = site else {
        return Ok(None);
    };
    Ok(match (key, element.kind) {
        (UPDATE, Kind::Field) => {
            let (place, field) = Place::of(tx, known, element.id).await?;
            Some((place, Some(field)))
        }
        (ADD_FIELD, Kind::Field) => Some((Place::at(tx, known, "", Some(element.id)).await?, None)),
        (ADD_FIELD, Kind::Event) if element.table.is_some() => {
            let target = business::find(tx, element.id).await?.target();
            Some((Place::at(tx, known, &target, None).await?, None))
        }
        (ADD_FIELD, Kind::Object | Kind::LinkedTable) => {
            let target = target_of(tx, known, element).await?;
            Some((Place::at(tx, known, &target, None).await?, None))
        }
        _ => None,
    })
}

/// What the schemas call a table.
pub async fn target_of(
    tx: &mut TenantTx,
    known: &'static [Table],
    element: &Element,
) -> Result<String> {
    let table = own_elements::table_of(tx, known, element).await?;
    let tables = own::tables(tx, known).await?;
    let mut tables = tables.iter();
    let found = tables.find(|one| Some(one.name) == table.as_deref());
    Ok(found.ok_or(Error::NotFound)?.target.to_owned())
}

/// The limit of a number, or of a date.
fn limit(values: &Given, kind: &str, key: &str) -> Result<Option<Value>> {
    let given = || values.get(key).filter(|value| !value.is_null()).cloned();
    match text(values, kind) {
        // It has one only for a date.
        None => Ok(given()),
        Some(TODAY) => Ok(Some(json!(TODAY))),
        Some(FIXED) => match given() {
            Some(day) => Ok(Some(day)),
            None => Err(Error::invalid(Common::Required).on(key.to_owned())),
        },
        Some(_) => Ok(None),
    }
}

/// What a field is worked out from.
fn pieces(given: Option<&Value>) -> Result<Vec<Piece>> {
    let given = given.cloned().unwrap_or_default();
    match serde_json::from_value::<Vec<Piece>>(given) {
        Ok(pieces) if !pieces.is_empty() => Ok(pieces),
        Ok(_) => Err(Error::invalid(Common::Required).on(FORMULA)),
        Err(_) => Err(Error::invalid(Reason::FormulaPieces).on(FORMULA)),
    }
}

/// What a field is numbered with. What is left out is as usual.
fn numbering(values: &Given) -> Result<NumberingInput> {
    let number = |key: &str| match values.get(key).filter(|value| !value.is_null()) {
        None => Ok(None),
        Some(value) => match value.as_i64() {
            Some(number) => Ok(Some(number)),
            None => Err(Error::invalid(Common::Required).on(key.to_owned())),
        },
    };
    Ok(NumberingInput {
        counter: text(values, COUNTER_KEY).map(str::to_owned),
        digits: number(DIGITS)?.map(|digits| i32::try_from(digits).unwrap_or(-1)),
        start: number(START)?,
        rule: text(values, RULE).map(str::to_owned),
    })
}

/// Changes a field, or adds it last, and returns its schema and its id.
pub async fn write(
    tx: &mut TenantTx,
    tables: &[&'static Table],
    languages: &[Language],
    place: &Place,
    of: Option<&Known>,
    values: &Given,
) -> Result<(Uuid, Uuid)> {
    let formula = match text(values, FILLED_BY) {
        Some(BY_FORMULA) => pieces(values.get(FORMULA))?,
        Some(BY_RELATED) => gathered_building::formula(values)?,
        _ => Vec::new(),
    };
    let is_numbered = text(values, FILLED_BY) == Some(BY_NUMBER);
    let numbering = match is_numbered {
        true => Some(numbering(values)?),
        false => None,
    };
    let waiting_changes = match formula.is_empty() && !is_numbered {
        true => read(values.get(approvals::SETTLED)),
        // They would be replaced at once.
        false => Some(Settled::Cancel),
    };
    let mut values = values.clone();
    if !formula.is_empty() || is_numbered {
        // What was said of a value that someone types no longer holds.
        values.retain(|key, _| !is_for_typing(key));
    }
    if is_numbered {
        values.retain(|key, _| !is_not_of_number(key));
    }
    let values = &values;
    let is = |name: &str| values.get(name) == Some(&json!(true));
    let said = |name: &str| text(values, name).map(str::to_owned);
    let [minimum, maximum] = LIMITS.map(|(kind, key)| limit(values, kind, key));
    let (minimum, maximum) = (minimum?, maximum?);
    let field_type = read(values.get(TYPE)).unwrap_or(FieldType::Text);
    let format = read(values.get(FORMAT));
    // Said in so many words: nothing else is asked.
    let masked = Some(field_type == FieldType::Text && is(MASKED));
    let visible = values.get(VISIBLE).filter(|value| !value.is_null());
    let visible = visible.map(|value| value.as_i64().and_then(|n| i32::try_from(n).ok()));
    let visible = visible.map(|n| n.unwrap_or(-1));
    let is_file = field_type == FieldType::File;
    let accepts = read(values.get(ACCEPTS)).filter(|_| is_file);
    let max_size = values
        .get(MAX_SIZE)
        .filter(|value| is_file && !value.is_null());
    let max_size = max_size.map(|value| value.as_i64().and_then(|n| i32::try_from(n).ok()));
    let max_size = max_size.map(|n| n.unwrap_or(-1));
    let roles = |of: &str| -> Option<Vec<Uuid>> {
        let ticked = values.iter().filter(|(_, is)| **is == json!(true));
        let ticked = ticked.filter_map(|(key, _)| key.strip_prefix(of)?.parse().ok());
        Some(ticked.collect())
    };
    let seen_by = roles(SEEN_BY);
    let needs_approval = Some(field_type != FieldType::Object && is(NEEDS_APPROVAL));
    let approvers = roles(APPROVERS);
    let names = text(values, TARGET).and_then(named::named);
    let names = names.filter(|_| field_type == FieldType::Link);
    let among_team = text(values, AMONG_TEAM).filter(|_| names == Some(Named::Member));
    let among_team = match among_team.map(str::parse) {
        None => None,
        Some(Ok(team)) => Some(team),
        Some(Err(_)) => return Err(Error::invalid(Common::UnknownTeam).on(AMONG_TEAM)),
    };
    let opens_record = Some(names.is_some() && is(OPENS_RECORD));
    let leads_to_records = field_type == FieldType::Link && names.is_none();
    let tells_history = Some(leads_to_records && is(TELLS_HISTORY));
    let only_one = Some(field_type == FieldType::Boolean && is(ONLY_ONE));
    let always_one = Some(only_one == Some(true) && is(ALWAYS_ONE));
    Ok(match of {
        Some(Known {
            field,
            personal_group,
            ..
        }) => {
            let input = FieldUpdate {
                labels: texts(values, LABELS, &Language::ALL),
                field_type: Some(field_type),
                format,
                personal: Some(match values.get(PERSONAL) {
                    Some(personal) if !personal_group => *personal == json!(true),
                    _ => field.personal,
                }),
                searchable: (values.get(SEARCHABLE))
                    .map(|one| *one == json!(true) && searchable::can_be(field_type)),
                list: said(LIST),
                new_list: None,
                target: said(TARGET),
                multiple: is(MULTIPLE),
                required: is(REQUIRED),
                norm: said(NORM),
                minimum,
                maximum,
                guard: said(GUARD),
                search_guard: said(SEARCH_GUARD),
                accepts,
                max_size,
                formula: Some(formula),
                numbered: Some(is_numbered),
                numbering,
                position: field.position,
                masked,
                visible_characters: visible,
                seen_by,
                needs_approval,
                approvers,
                among_team,
                opens_record,
                tells_history,
                only_one,
                always_one,
                waiting_changes,
                confirmed: [
                    OPENS_KNOWN,
                    ONLY_KNOWN,
                    FORMULA_KNOWN,
                    NUMBERED_KNOWN,
                    CONFIRMED,
                ]
                .into_iter()
                .any(is),
            };
            let done = store::update_field(tx, tables, field.schema_id, field.id, input).await;
            done.map_err(gathered_building::refused)?;
            (field.schema_id, field.id)
        }
        None => {
            let schema = match (place.schema, place.table) {
                (Some(schema), _) => schema,
                (None, Some(table)) => store::ensure(tx, table).await?.id,
                (None, None) => return Err(Error::NotFound),
            };
            let input = FieldInput {
                key: match text(values, KEY) {
                    Some(key) => key.to_owned(),
                    None => key_for(place, text(values, "labels.en").unwrap_or_default()),
                },
                labels: texts(values, LABELS, languages),
                field_type,
                format,
                personal: read(values.get(PERSONAL)),
                searchable: read(values.get(SEARCHABLE)),
                multiple: is(MULTIPLE),
                required: is(REQUIRED),
                list: said(LIST),
                new_list: None,
                target: said(TARGET),
                norm: said(NORM),
                minimum,
                maximum,
                guard: said(GUARD),
                search_guard: said(SEARCH_GUARD),
                accepts,
                max_size,
                formula,
                numbered: Some(is_numbered),
                numbering,
                nested_schema_id: None,
                position: None,
                masked,
                visible_characters: visible,
                seen_by,
                needs_approval,
                approvers,
                among_team,
                opens_record,
                tells_history,
                only_one,
                always_one,
                confirmed: is(CONFIRMED),
            };
            let field = store::add_field(tx, tables, schema, input).await;
            let field = field.map_err(gathered_building::refused)?;
            (schema, field.id)
        }
    })
}

pub async fn build(
    tx: &mut TenantTx,
    known: &'static [Table],
    site: &Site,
    key: &str,
    values: &Given,
) -> Result<Option<Built>> {
    if let Some(field) = counting(tx, site, key).await? {
        tx.context().require(crate::WRITE)?;
        let next = values.get(NEXT).and_then(Value::as_i64);
        let next = next.ok_or_else(|| Error::invalid(Common::Required).on(NEXT))?;
        numbers::advance(tx, &field, next).await?;
        return Ok(Some(field.id.into()));
    }
    let Some((place, of)) = at(tx, known, site, key).await? else {
        return Ok(None);
    };
    if place.is_event {
        modules::enter(tx).await?;
    }
    let tables = own::tables(tx, known).await?;
    let languages = culture::languages(tx).await?;
    let (schema, id) = write(tx, &tables, &languages, &place, of.as_ref(), values).await?;
    let now = of.as_ref().map(|of| of.field.id);
    if let Some(after) = text(values, AFTER)
        && after != place.before(now)
    {
        let mut order: Vec<Uuid> = place.others(now).iter().map(|one| one.id).collect();
        let others = place.others(now);
        let at = others.iter().position(|one| one.key == after);
        order.insert(at.map_or(0, |at| at + 1), id);
        store::reorder_fields(tx, schema, &order).await?;
    }
    Ok(Some(id.into()))
}
