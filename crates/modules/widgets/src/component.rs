//! What a component tells of itself. How it is drawn is in the screens, under the
//! same key. The rest of the module only reads this.

use std::sync::LazyLock;

use crm_guards::Kind;
use crm_kernel::culture::{Labels, Names};
use serde::Serialize;
use ts_rs::TS;
use uuid::Uuid;

use crate::offer::Offer;

#[derive(Clone, Debug, Serialize, TS)]
#[ts(export, rename = "WidgetComponent")]
pub struct Component {
    /// Never changes: widgets have it.
    pub key: String,
    pub names: Labels,
    pub reading: Reading,
    pub places: Vec<Place>,
    /// A click can open the record.
    pub opens: bool,
    /// Order of the records when the widget does not choose one: the name
    /// otherwise.
    pub sorted: Option<Sorted>,
    /// For one that a tenant wrote in a module. None for those of the program.
    pub form: Option<FormOf>,
}

/// The form that a component is.
#[derive(Clone, Debug, Serialize, TS)]
#[ts(export, rename = "WidgetForm")]
pub struct FormOf {
    pub id: Uuid,
    /// Key of its module.
    pub module: String,
}

/// What it needs to be drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "WidgetReading")]
pub enum Reading {
    /// A single record, or totals of several.
    One,
    /// Several records, in order.
    Many,
    /// The records by value of the first place, with the total of the second one.
    Groups,
    /// Where a single record is among steps. Processes will come here too.
    Steps,
    /// The steps of a workflow, each with the time that the records spent there.
    Times,
    /// Nothing to show of the record: a click sends an event from it.
    Button,
}

#[derive(Clone, Copy, Debug, Serialize, TS)]
#[ts(export, rename = "WidgetOrder")]
pub struct Sorted {
    /// Key of a place.
    pub place: &'static str,
    pub descending: bool,
}

/// Where information goes.
#[derive(Clone, Debug, Serialize, TS)]
#[ts(export, rename = "WidgetPlace")]
pub struct Place {
    pub key: String,
    pub names: Labels,
    /// 0 if nothing has to be there.
    pub least: usize,
    pub most: usize,
    pub accepts: &'static [Accepted],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case", tag = "type", content = "kind")]
#[ts(export, rename = "WidgetAccepted")]
pub enum Accepted {
    /// An information of the record, of this kind.
    Information(Kind),
    /// At which step of a workflow the record is.
    Step,
    /// How many records, or the sum or the average of a number.
    Calculation,
    /// A few words, the same for all the records.
    Text,
}

impl Accepted {
    /// Whether an information goes where these do.
    pub fn suits(accepts: &[Self], offer: &Offer) -> bool {
        accepts.contains(&Self::Information(offer.kind))
            || (offer.is_step() && accepts.contains(&Self::Step))
    }
}

use Accepted::{Calculation, Information, Step, Text};

const ANY: &[Accepted] = &[
    Information(Kind::Text),
    Information(Kind::Number),
    Information(Kind::Duration),
    Information(Kind::Date),
    Information(Kind::Boolean),
    Information(Kind::Choice),
    Information(Kind::Country),
    Information(Kind::List),
    Information(Kind::Tree),
    Information(Kind::Person),
];
/// What names something.
pub const NAMING: &[Accepted] = &[
    Information(Kind::Text),
    Information(Kind::Choice),
    Information(Kind::Country),
    Information(Kind::List),
    Information(Kind::Tree),
    Information(Kind::Person),
];

const TITLE: Names = Names::new("Titre", "Title", "Título", "Titel", "Titolo");
const DETAIL: Names = Names::new("Détail", "Detail", "Detalle", "Detail", "Dettaglio");
const VALUE: Names = Names::new("Valeur", "Value", "Valor", "Wert", "Valore");

/// The components of the program.
pub static STANDARD: LazyLock<Vec<Component>> = LazyLock::new(|| {
    vec![
        Component {
            key: "number".into(),
            names: Names::new("Chiffre", "Number", "Cifra", "Zahl", "Numero").into(),
            reading: Reading::One,
            places: vec![
                Place {
                    key: "value".into(),
                    names: VALUE.into(),
                    least: 1,
                    most: 1,
                    accepts: &[
                        Information(Kind::Number),
                        Information(Kind::Duration),
                        Information(Kind::Date),
                        Calculation,
                    ],
                },
                Place {
                    key: "detail".into(),
                    names: Names::new("Précision", "Detail", "Precisión", "Zusatz", "Precisazione")
                        .into(),
                    least: 0,
                    most: 1,
                    accepts: &[
                        Information(Kind::Text),
                        Information(Kind::Number),
                        Information(Kind::Duration),
                        Information(Kind::Date),
                        Information(Kind::Choice),
                        Information(Kind::Country),
                        Information(Kind::List),
                        Information(Kind::Tree),
                        Information(Kind::Person),
                        Text,
                    ],
                },
            ],
            opens: false,
            sorted: None,
            form: None,
        },
        Component {
            key: "details".into(),
            names: Names::new(
                "Informations",
                "Information",
                "Información",
                "Informationen",
                "Informazioni",
            )
            .into(),
            reading: Reading::One,
            places: vec![Place {
                key: "information".into(),
                names: Names::new(
                    "Informations",
                    "Information",
                    "Información",
                    "Informationen",
                    "Informazioni",
                )
                .into(),
                least: 1,
                most: 12,
                accepts: ANY,
            }],
            opens: false,
            sorted: None,
            form: None,
        },
        Component {
            key: "list".into(),
            names: Names::new("Liste", "List", "Lista", "Liste", "Elenco").into(),
            reading: Reading::Many,
            places: vec![
                Place {
                    key: "title".into(),
                    names: TITLE.into(),
                    least: 1,
                    most: 1,
                    accepts: NAMING,
                },
                Place {
                    key: "subtitle".into(),
                    names: Names::new(
                        "Sous-titre",
                        "Subtitle",
                        "Subtítulo",
                        "Untertitel",
                        "Sottotitolo",
                    )
                    .into(),
                    least: 0,
                    most: 1,
                    accepts: ANY,
                },
                Place {
                    key: "right".into(),
                    names: Names::new(
                        "À droite",
                        "On the right",
                        "A la derecha",
                        "Rechts",
                        "A destra",
                    )
                    .into(),
                    least: 0,
                    most: 1,
                    accepts: ANY,
                },
                Place {
                    key: "tag".into(),
                    names: Names::new("Étiquette", "Tag", "Etiqueta", "Etikett", "Etichetta")
                        .into(),
                    least: 0,
                    most: 1,
                    accepts: &[
                        Information(Kind::Text),
                        Information(Kind::Choice),
                        Information(Kind::List),
                        Information(Kind::Tree),
                        Information(Kind::Country),
                    ],
                },
            ],
            opens: true,
            sorted: None,
            form: None,
        },
        Component {
            key: "table".into(),
            names: Names::new("Tableau", "Table", "Tabla", "Tabelle", "Tabella").into(),
            reading: Reading::Many,
            places: vec![Place {
                key: "columns".into(),
                names: Names::new("Colonnes", "Columns", "Columnas", "Spalten", "Colonne").into(),
                least: 1,
                most: 8,
                accepts: ANY,
            }],
            opens: true,
            sorted: None,
            form: None,
        },
        Component {
            key: "bars".into(),
            names: Names::new("Barres", "Bars", "Barras", "Balken", "Barre").into(),
            reading: Reading::Groups,
            places: vec![
                Place {
                    key: "group".into(),
                    names: Names::new("Groupe", "Group", "Grupo", "Gruppe", "Gruppo").into(),
                    least: 1,
                    most: 1,
                    accepts: &[
                        Information(Kind::Choice),
                        Information(Kind::List),
                        Information(Kind::Tree),
                        Information(Kind::Text),
                    ],
                },
                Place {
                    key: "value".into(),
                    names: VALUE.into(),
                    least: 1,
                    most: 1,
                    accepts: &[Calculation],
                },
            ],
            opens: false,
            sorted: None,
            form: None,
        },
        Component {
            key: "timeline".into(),
            names: Names::new(
                "Chronologie",
                "Timeline",
                "Cronología",
                "Zeitleiste",
                "Cronologia",
            )
            .into(),
            reading: Reading::Many,
            places: vec![
                Place {
                    key: "date".into(),
                    names: Names::new("Date", "Date", "Fecha", "Datum", "Data").into(),
                    least: 1,
                    most: 1,
                    accepts: &[Information(Kind::Date)],
                },
                Place {
                    key: "title".into(),
                    names: TITLE.into(),
                    least: 1,
                    most: 1,
                    accepts: NAMING,
                },
                Place {
                    key: "detail".into(),
                    names: DETAIL.into(),
                    least: 0,
                    most: 1,
                    accepts: ANY,
                },
            ],
            opens: false,
            sorted: Some(Sorted {
                place: "date",
                descending: true,
            }),
            form: None,
        },
        Component {
            key: "rail".into(),
            names: Names::new("Étapes", "Steps", "Pasos", "Schritte", "Passaggi").into(),
            reading: Reading::Steps,
            places: vec![],
            opens: false,
            sorted: None,
            form: None,
        },
        Component {
            key: "step_times".into(),
            names: Names::new(
                "Temps par étape",
                "Time by step",
                "Tiempo por etapa",
                "Zeit je Schritt",
                "Tempo per fase",
            )
            .into(),
            reading: Reading::Times,
            places: vec![Place {
                key: "step".into(),
                names: Names::new("Étape", "Step", "Etapa", "Schritt", "Fase").into(),
                least: 1,
                most: 1,
                accepts: &[Step],
            }],
            opens: false,
            sorted: None,
            form: None,
        },
        Component {
            key: "button".into(),
            names: Names::new("Bouton", "Button", "Botón", "Schaltfläche", "Pulsante").into(),
            reading: Reading::Button,
            places: vec![],
            opens: false,
            sorted: None,
            form: None,
        },
    ]
});
