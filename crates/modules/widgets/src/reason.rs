use crm_kernel::culture::Labels;
use crm_kernel::uses::Usage;
use serde::Serialize;
use ts_rs::TS;

/// Why this module refuses something, besides [`crm_kernel::Reason`] and
/// [`crm_guards::Reason`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "reason", rename_all = "snake_case")]
#[ts(export, rename = "WidgetsReason")]
pub enum Reason {
    /// Of a widget, a section, a tab or something placed.
    ElementKeyFormat,
    WidgetKeyTaken {
        key: String,
    },
    UnknownComponent {
        key: String,
    },
    UnknownWidget {
        key: String,
    },
    /// The component has no such place.
    UnknownPlace {
        key: String,
    },
    /// This place needs something.
    PlaceEmpty,
    TooManyInPlace {
        max: usize,
    },
    /// This kind of information does not go in this place.
    UnsuitedInformation,
    /// This calculation needs a number, or counts records.
    UnsuitedCalculation,
    /// Records cannot be put in this order.
    UnsuitedOrder,
    /// The component has no records in order, no steps, or opens nothing.
    UnsuitedSetting,
    StepsNeeded,
    /// A button has to say what it sends.
    ButtonNeeded,
    /// The field of the event cannot have this.
    ButtonValueUnsuited,
    /// What the settings of the button give to this field cannot be sent from this record.
    ButtonValueRefused {
        name: Labels,
    },
    /// The button is not for this record now, and what it says of it.
    ConditionUnmet {
        otherwise: Option<Labels>,
    },
    StepCount {
        min: usize,
        max: usize,
    },
    /// It is on a page: another type of record would mean nothing there.
    ObjectKept,
    /// It is on pages, that have to give it up first.
    WidgetPlaced {
        /// Says which ones.
        otherwise: Labels,
    },
    /// A program has to say that the person agrees with what this does besides.
    ConfirmationNeeded,

    /// Everything here is related to the record of the screen.
    PathNotFromCentral,
    /// There is no record on this screen: tell where the path starts from.
    PathStartNeeded,
    PathTooLong {
        max: usize,
    },
    /// The widget is about another type of record.
    PathLeadsElsewhere,
    /// The widget shows a single record, and this path leads to several.
    SingleRecordNeeded,
    /// Only tables go on the page of the reports.
    ReportIsTable,

    TooManySectionLevels {
        max: usize,
    },
    SectionInsideItself {
        key: String,
    },
    /// Two elements of the screen have the same key.
    ElementTwice {
        key: String,
    },
    TooManyElements {
        max: usize,
    },
    /// Either tabs, or something else.
    TabsOrContent,
    /// Neither a section nor a tab of this page.
    UnknownContainer {
        key: String,
    },
    /// Tabs go in a section in tabs, sections on the page, in a tab or in another section, and
    /// the rest in a section without tabs.
    UnsuitedContainer,
    /// The widget cannot go on this page.
    WidgetKeptAway {
        /// Says what keeps it away, and what to do.
        otherwise: Labels,
    },
    /// Another module supplies it to another screen, or nobody does.
    UnknownSupplied {
        key: String,
    },
    UnknownTab {
        key: String,
    },
    UnknownStep {
        key: String,
    },
    /// A guard is about the record of the screen, and there is none.
    NoCentralRecord,
    /// Another page of the module has this key.
    PageKeyTaken {
        key: String,
        name: Labels,
    },
    /// Another page of the module has this name.
    PageExists {
        name: String,
    },
    /// Nothing in the menu is like that.
    UnknownMenuEntry,
    /// What it would be under is under something itself, or it has others under it.
    MenuOneLevel,
    /// A link leads to a page that is not there.
    UnknownPage {
        key: String,
    },
    /// The type of record of this list is not there.
    PageLacksObject {
        name: Labels,
    },
    /// The module of the page does not need the one of this widget.
    WidgetOutOfReach {
        /// Its key.
        module: String,
    },
    /// A module does not need the one that it would have to, for a widget to have
    /// this form.
    FormOutOfReach {
        /// Key of the module that has to need the other one.
        by: String,
        /// Key of the one that it lacks.
        module: String,
    },
    /// This part of a page is not written as it has to be.
    LayoutFormat {
        detail: String,
    },
    /// Someone else saved it meanwhile: their name, when a person did.
    LayoutChanged {
        by: Option<String>,
    },
    /// The same for a widget of the screen.
    WidgetChanged {
        key: String,
        by: Option<String>,
    },

    /// This is not TypeScript, in the words of what reads it: in English.
    CodeSyntax {
        line: usize,
        message: String,
    },
    /// The code reads a place that the form does not have.
    CodeUnknownPlace {
        line: usize,
        place: String,
        places: Vec<String>,
    },
    /// Neither what the CRM supplies nor a file of the form.
    CodeImportUnknown {
        line: usize,
        name: String,
    },
    /// Only running the code would tell what it imports.
    CodeImportComputed {
        line: usize,
    },
    /// This file needs one that needs it.
    CodeCircle {
        line: usize,
        name: String,
    },
    /// Neither TypeScript nor JavaScript, or a name that a file cannot have.
    FileName {
        name: String,
    },
    TooManyFiles {
        max: usize,
    },
    /// All the files together, in bytes.
    CodeTooLong {
        max: usize,
    },
    FormKeyTaken {
        key: String,
        name: Labels,
    },
    /// Someone saved the form since it was read.
    FormChanged {
        by: Option<String>,
    },
    /// These widgets lose what they have in a place, or lack something in a new one.
    PlacesUsed {
        widgets: Vec<Usage>,
    },
    /// Nobody ticked this in what the form may do.
    ActionRefused {
        action: Labels,
    },
    /// The code gives no drawing to `widget`.
    CodeDrawsNothing,
}
