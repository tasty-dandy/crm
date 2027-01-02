//! What this module says in every language.

use crm_kernel::culture::Names;

use crate::asking::{CAMPAIGN, CONSENT, PAGE, VERSION};

/// What the program adds to the answers, in the event of a form.
pub const OWN_FIELDS: [(&str, Names); 6] = [
    (
        PAGE,
        Names::new(
            "Formulaire : page d'origine",
            "Form: page of origin",
            "Formulario: página de origen",
            "Formular: Ausgangsseite",
            "Modulo: pagina di origine",
        ),
    ),
    (
        VERSION,
        Names::new(
            "Formulaire : version",
            "Form: version",
            "Formulario: versión",
            "Formular: Version",
            "Modulo: versione",
        ),
    ),
    (
        CONSENT,
        Names::new(
            "Formulaire : accord donné",
            "Form: consent given",
            "Formulario: consentimiento dado",
            "Formular: erteilte Einwilligung",
            "Modulo: consenso dato",
        ),
    ),
    (
        CAMPAIGN[0],
        Names::new(
            "Campagne : source",
            "Campaign: source",
            "Campaña: fuente",
            "Kampagne: Quelle",
            "Campagna: fonte",
        ),
    ),
    (
        CAMPAIGN[1],
        Names::new(
            "Campagne : support",
            "Campaign: medium",
            "Campaña: medio",
            "Kampagne: Medium",
            "Campagna: mezzo",
        ),
    ),
    (
        CAMPAIGN[2],
        Names::new(
            "Campagne : nom",
            "Campaign: name",
            "Campaña: nombre",
            "Kampagne: Name",
            "Campagna: nome",
        ),
    ),
];

pub const ADD: Names = Names::new(
    "Créer un formulaire",
    "Create a form",
    "Crear un formulario",
    "Formular anlegen",
    "Creare un modulo",
);
pub const CHANGE: Names = Names::new(
    "Modifier le formulaire",
    "Change the form",
    "Modificar el formulario",
    "Formular ändern",
    "Modificare il modulo",
);
pub const DELETE: Names = Names::new(
    "Supprimer le formulaire",
    "Delete the form",
    "Eliminar el formulario",
    "Formular löschen",
    "Eliminare il modulo",
);
pub const OPEN: Names = Names::new(
    "Ouvrir au public",
    "Open to the public",
    "Abrir al público",
    "Für alle öffnen",
    "Aprire al pubblico",
);
pub const CLOSE: Names = Names::new(
    "Fermer le formulaire",
    "Close the form",
    "Cerrar el formulario",
    "Formular schließen",
    "Chiudere il modulo",
);
pub const SITES: Names = Names::new(
    "Choisir les sites",
    "Choose the sites",
    "Elegir los sitios",
    "Websites wählen",
    "Scegliere i siti",
);
