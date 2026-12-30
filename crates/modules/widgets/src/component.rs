//! What a component tells of itself. How it is drawn is in the screens, under the
//! same key. The rest of the module only reads this.

use crm_guards::Kind;
use crm_kernel::culture::Names;
use serde::Serialize;
use ts_rs::TS;

#[derive(Clone, Copy, Debug, Serialize, TS)]
#[ts(export, rename = "WidgetComponent")]
pub struct Component {
    /// Never changes: widgets have it.
    pub key: &'static str,
    pub names: Names,
    pub reading: Reading,
    pub places: &'static [Place],
    /// A click can open the record.
    pub opens: bool,
    /// Order of the records when the widget does not choose one: the name
    /// otherwise.
    pub sorted: Option<Sorted>,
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
}

#[derive(Clone, Copy, Debug, Serialize, TS)]
#[ts(export, rename = "WidgetOrder")]
pub struct Sorted {
    /// Key of a place.
    pub place: &'static str,
    pub descending: bool,
}

/// Where information goes.
#[derive(Clone, Copy, Debug, Serialize, TS)]
#[ts(export, rename = "WidgetPlace")]
pub struct Place {
    pub key: &'static str,
    pub names: Names,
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
    /// How many records, or the sum or the average of a number.
    Calculation,
    /// A few words, the same for all the records.
    Text,
}

use Accepted::{Calculation, Information, Text};

const ANY: &[Accepted] = &[
    Information(Kind::Text),
    Information(Kind::Number),
    Information(Kind::Date),
    Information(Kind::Boolean),
    Information(Kind::Choice),
    Information(Kind::Country),
    Information(Kind::List),
    Information(Kind::Tree),
    Information(Kind::Person),
];
/// What names something.
const NAMING: &[Accepted] = &[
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
pub const STANDARD: &[Component] = &[
    Component {
        key: "number",
        names: Names::new("Chiffre", "Number", "Cifra", "Zahl", "Numero"),
        reading: Reading::One,
        places: &[
            Place {
                key: "value",
                names: VALUE,
                least: 1,
                most: 1,
                accepts: &[
                    Information(Kind::Number),
                    Information(Kind::Date),
                    Calculation,
                ],
            },
            Place {
                key: "detail",
                names: Names::new("Précision", "Detail", "Precisión", "Zusatz", "Precisazione"),
                least: 0,
                most: 1,
                accepts: &[
                    Information(Kind::Text),
                    Information(Kind::Number),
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
    },
    Component {
        key: "details",
        names: Names::new(
            "Informations",
            "Information",
            "Información",
            "Informationen",
            "Informazioni",
        ),
        reading: Reading::One,
        places: &[Place {
            key: "information",
            names: Names::new(
                "Informations",
                "Information",
                "Información",
                "Informationen",
                "Informazioni",
            ),
            least: 1,
            most: 12,
            accepts: ANY,
        }],
        opens: false,
        sorted: None,
    },
    Component {
        key: "list",
        names: Names::new("Liste", "List", "Lista", "Liste", "Elenco"),
        reading: Reading::Many,
        places: &[
            Place {
                key: "title",
                names: TITLE,
                least: 1,
                most: 1,
                accepts: NAMING,
            },
            Place {
                key: "subtitle",
                names: Names::new(
                    "Sous-titre",
                    "Subtitle",
                    "Subtítulo",
                    "Untertitel",
                    "Sottotitolo",
                ),
                least: 0,
                most: 1,
                accepts: ANY,
            },
            Place {
                key: "right",
                names: Names::new(
                    "À droite",
                    "On the right",
                    "A la derecha",
                    "Rechts",
                    "A destra",
                ),
                least: 0,
                most: 1,
                accepts: ANY,
            },
            Place {
                key: "tag",
                names: Names::new("Étiquette", "Tag", "Etiqueta", "Etikett", "Etichetta"),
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
    },
    Component {
        key: "table",
        names: Names::new("Tableau", "Table", "Tabla", "Tabelle", "Tabella"),
        reading: Reading::Many,
        places: &[Place {
            key: "columns",
            names: Names::new("Colonnes", "Columns", "Columnas", "Spalten", "Colonne"),
            least: 1,
            most: 8,
            accepts: ANY,
        }],
        opens: true,
        sorted: None,
    },
    Component {
        key: "bars",
        names: Names::new("Barres", "Bars", "Barras", "Balken", "Barre"),
        reading: Reading::Groups,
        places: &[
            Place {
                key: "group",
                names: Names::new("Groupe", "Group", "Grupo", "Gruppe", "Gruppo"),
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
                key: "value",
                names: VALUE,
                least: 1,
                most: 1,
                accepts: &[Calculation],
            },
        ],
        opens: false,
        sorted: None,
    },
    Component {
        key: "timeline",
        names: Names::new(
            "Chronologie",
            "Timeline",
            "Cronología",
            "Zeitleiste",
            "Cronologia",
        ),
        reading: Reading::Many,
        places: &[
            Place {
                key: "date",
                names: Names::new("Date", "Date", "Fecha", "Datum", "Data"),
                least: 1,
                most: 1,
                accepts: &[Information(Kind::Date)],
            },
            Place {
                key: "title",
                names: TITLE,
                least: 1,
                most: 1,
                accepts: NAMING,
            },
            Place {
                key: "detail",
                names: DETAIL,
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
    },
    Component {
        key: "rail",
        names: Names::new("Étapes", "Steps", "Pasos", "Schritte", "Passaggi"),
        reading: Reading::Steps,
        places: &[],
        opens: false,
        sorted: None,
    },
];
