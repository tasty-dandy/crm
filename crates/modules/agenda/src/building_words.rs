//! What programs read of the dates: the same words as on the screen, see
//! `web/src/i18n/fr/dates.ts`.

use crm_kernel::culture::{Labels, Language, Names};

use crate::rule::{Side, Unit};

pub const ADD: Names = Names::new(
    "Ajouter une date",
    "Add a date",
    "Añadir una fecha",
    "Datum hinzufügen",
    "Aggiungere una data",
);
pub const CHANGE: Names = Names::new(
    "Modifier la date",
    "Change the date",
    "Modificar la fecha",
    "Datum ändern",
    "Modificare la data",
);
pub const DELETE: Names = Names::new(
    "Supprimer cette date",
    "Delete this date",
    "Eliminar esta fecha",
    "Dieses Datum löschen",
    "Eliminare questa data",
);
pub const CANCELLED: Names = Names::new(
    "Tous ses prochains départs sont annulés.",
    "All its next departures are cancelled.",
    "Se cancelan todas sus próximas salidas.",
    "Alle nächsten Auslösungen werden abgesagt.",
    "Tutte le sue prossime partenze vengono annullate.",
);
pub const ADDED: Names = Names::new(
    "La date est ajoutée. Elle vaut aussi pour les fiches qui existent déjà.",
    "The date is added. It also applies to the records that already exist.",
    "La fecha se ha añadido. También vale para las fichas que ya existen.",
    "Das Datum ist hinzugefügt. Es gilt auch für die vorhandenen Datensätze.",
    "La data è stata aggiunta. Vale anche per le schede già esistenti.",
);
pub const SAVED: Names = Names::new(
    "Les prochains départs sont recalculés.",
    "The next departures are being worked out again.",
    "Se están recalculando las próximas salidas.",
    "Die nächsten Auslösungen werden neu berechnet.",
    "Le prossime partenze vengono ricalcolate.",
);

pub const EVENT: Names = Names::new("Évènement", "Event", "Evento", "Ereignis", "Evento");
pub const OBJECT: Names = Names::new("Objet", "Object", "Objeto", "Objekt", "Oggetto");
pub const OBJECT_HELP: Names = Names::new(
    "Les fiches dont une date déclenche l'évènement. Seulement de ce module et de ceux dont il a besoin. Pour un autre, faites d'abord « Modifier le module », dans « A besoin de ». En changer vide le champ date, le fuseau horaire, le guard et les valeurs copiées.",
    "The records that have a date that triggers the event. Only of this module and of those that it needs. For another one, first use “Change the module”, in “Needs”. Changing it empties the date field, the time zone, the guard and the copied values.",
    "Las fichas cuya fecha activa el evento. Solo de este módulo y de los que necesita. Para otro, use primero «Modificar el módulo», en «Necesita». Cambiarlo vacía el campo de fecha, la zona horaria, el guard y los valores copiados.",
    "Die Datensätze, deren Datum das Ereignis auslöst. Nur aus diesem Modul und aus denen, die es benötigt. Für ein anderes zuerst „Modul ändern“ verwenden, unter „Benötigt“. Ein Wechsel leert das Datumsfeld, die Zeitzone, den Guard und die kopierten Werte.",
    "Le schede la cui data attiva l'evento. Solo di questo modulo e di quelli di cui ha bisogno. Per un altro, usi prima «Modifica il modulo», in «Ha bisogno di». Cambiarlo svuota il campo data, il fuso orario, il guard e i valori copiati.",
);
pub const FIELD: Names = Names::new(
    "Champ date",
    "Date field",
    "Campo de fecha",
    "Datumsfeld",
    "Campo data",
);
pub const FIELD_HELP: Names = Names::new(
    "Décrivez de nouveau l'action avec l'objet pour avoir ses dates, ses fuseaux horaires, ses guards et ce qu'il peut donner à l'évènement.",
    "Describe the action again with the object to have its dates, its time zones, its guards and what it can give to the event.",
    "Describa de nuevo la acción con el objeto para tener sus fechas, sus zonas horarias, sus guards y lo que puede dar al evento.",
    "Beschreiben Sie die Aktion erneut mit dem Objekt, um seine Daten, Zeitzonen und Guards zu erhalten und was es dem Ereignis geben kann.",
    "Descriva di nuovo l'azione con l'oggetto per avere le sue date, i suoi fusi orari, i suoi guard e ciò che può dare all'evento.",
);
pub const AMOUNT: Names = Names::new("Délai", "Delay", "Plazo", "Frist", "Scarto");
pub const AMOUNT_HELP: Names = Names::new(
    "Un nombre entier, jusqu'à 3650. 0 : le jour même.",
    "A whole number, up to 3650. 0: on the day.",
    "Un número entero, hasta 3650. 0: el mismo día.",
    "Eine ganze Zahl, bis 3650. 0: am selben Tag.",
    "Un numero intero, fino a 3650. 0: il giorno stesso.",
);
pub const UNIT: Names = Names::new("Unité", "Unit", "Unidad", "Einheit", "Unità");
pub const UNITS: [Names; 3] = [
    Names::new("jours", "days", "días", "Tage", "giorni"),
    Names::new("semaines", "weeks", "semanas", "Wochen", "settimane"),
    Names::new("mois", "months", "meses", "Monate", "mesi"),
];
const ONE_UNIT: [Names; 3] = [
    Names::new("jour", "day", "día", "Tag", "giorno"),
    Names::new("semaine", "week", "semana", "Woche", "settimana"),
    Names::new("mois", "month", "mes", "Monat", "mese"),
];
pub const SIDE: Names = Names::new(
    "Avant ou après",
    "Before or after",
    "Antes o después",
    "Vorher oder nachher",
    "Prima o dopo",
);
pub const SIDES: [Names; 2] = [
    Names::new("avant", "before", "antes", "vor", "prima"),
    Names::new("après", "after", "después", "nach", "dopo"),
];
pub const AT: Names = Names::new("Heure", "Time", "Hora", "Uhrzeit", "Ora");
pub const AT_HELP: Names = Names::new(
    "Comme 08:00.",
    "Such as 08:00.",
    "Como 08:00.",
    "Zum Beispiel 08:00.",
    "Come 08:00.",
);
pub const TIMEZONE: Names = Names::new(
    "Fuseau horaire",
    "Time zone",
    "Zona horaria",
    "Zeitzone",
    "Fuso orario",
);
pub const TIMEZONE_HELP: Names = Names::new(
    "Vide : celui de l'entreprise. Sinon, trouvé grâce à l'adresse principale ; sans adresse, ou hors de France, on prend celui de l'entreprise.",
    "Empty: that of the company. Otherwise, found from the main address; without an address, or outside France, that of the company is used.",
    "Vacío: la de la empresa. Si no, se obtiene de la dirección principal; sin dirección, o fuera de Francia, se usa la de la empresa.",
    "Leer: die des Unternehmens. Sonst aus der Hauptadresse ermittelt; ohne Adresse oder außerhalb Frankreichs gilt die des Unternehmens.",
    "Vuoto: quello dell'impresa. Altrimenti ricavato dall'indirizzo principale; senza indirizzo, o fuori dalla Francia, si usa quello dell'impresa.",
);
pub const OF_RECORD: Names = Names::new(
    "Celui de la fiche : {one}",
    "That of the record: {one}",
    "La de la ficha: {one}",
    "Die des Datensatzes: {one}",
    "Quello della scheda: {one}",
);
pub const OF_LINK: Names = Names::new(
    "Celui de : {one} ({link})",
    "That of: {one} ({link})",
    "La de: {one} ({link})",
    "Die von: {one} ({link})",
    "Quello di: {one} ({link})",
);
pub const GUARD: Names = Names::new("Seulement si", "Only if", "Solo si", "Nur wenn", "Solo se");
pub const GUARD_HELP: Names = Names::new(
    "Vérifié au moment du départ. Vide : toujours.",
    "Checked at the time of departure. Empty: always.",
    "Se comprueba en el momento de salida. Vacío: siempre.",
    "Wird zum Zeitpunkt der Auslösung geprüft. Leer: immer.",
    "Verificato al momento della partenza. Vuoto: sempre.",
);
pub const WHEN_PAST: Names = Names::new(
    "Déjà passée",
    "Already past",
    "Ya pasada",
    "Schon vorbei",
    "Già passata",
);
pub const WHEN_PAST_HELP: Names = Names::new(
    "Pour une date saisie trop tard. « send » vaut pour les dates saisies à partir de maintenant, jamais pour celles des fiches qui existent déjà.",
    "For a date entered too late. “send” applies to the dates entered from now on, never to those of the records that already exist.",
    "Para una fecha introducida demasiado tarde. «send» vale para las fechas introducidas a partir de ahora, nunca para las de las fichas que ya existen.",
    "Für ein zu spät eingegebenes Datum. „send“ gilt für Daten, die ab jetzt eingegeben werden, nie für die der schon vorhandenen Datensätze.",
    "Per una data inserita troppo tardi. «send» vale per le date inserite da ora in poi, mai per quelle delle schede già esistenti.",
);
pub const PASTS: [Names; 2] = [
    Names::new(
        "Ne rien faire",
        "Do nothing",
        "No hacer nada",
        "Nichts tun",
        "Non fare nulla",
    ),
    Names::new(
        "Déclencher tout de suite",
        "Trigger at once",
        "Activar de inmediato",
        "Sofort auslösen",
        "Attivare subito",
    ),
];
pub const VALUES: Names = Names::new(
    "Champs de l'évènement",
    "Fields of the event",
    "Campos del evento",
    "Felder des Ereignisses",
    "Campi dell'evento",
);
pub const VALUES_HELP: Names = Names::new(
    "Ce que l'évènement dira de la fiche, lu au moment du départ. Une ligne par champ rempli : « source », copié de là, ou « value », toujours cette valeur. Un champ absent reste comme il est ; une ligne avec le champ seul le vide.",
    "What the event will say of the record, read at the time of departure. One line for each field filled in: “source”, copied from there, or “value”, always this value. A field that is left out stays as it is; a line with the field alone empties it.",
    "Lo que el evento dirá de la ficha, leído en el momento de salida. Una línea por campo rellenado: «source», copiado de ahí, o «value», siempre ese valor. Un campo ausente queda como está; una línea con solo el campo lo vacía.",
    "Was das Ereignis über den Datensatz sagt, zum Zeitpunkt der Auslösung gelesen. Eine Zeile pro ausgefülltem Feld: „source“, von dort kopiert, oder „value“, immer dieser Wert. Ein fehlendes Feld bleibt, wie es ist; eine Zeile nur mit dem Feld leert es.",
    "Ciò che l'evento dirà della scheda, letto al momento della partenza. Una riga per campo compilato: «source», copiato da lì, o «value», sempre questo valore. Un campo assente resta com'è; una riga con il solo campo lo svuota.",
);
pub const ONE_FIELD: Names = Names::new("Champ", "Field", "Campo", "Feld", "Campo");
pub const REQUIRED: Names = Names::new(
    "obligatoire",
    "required",
    "obligatorio",
    "Pflichtfeld",
    "obbligatorio",
);
pub const VALUE: Names = Names::new(
    "Toujours la même valeur",
    "Always the same value",
    "Siempre el mismo valor",
    "Immer derselbe Wert",
    "Sempre lo stesso valore",
);
pub const VALUE_HELP: Names = Names::new(
    "2026-12-31 pour une date, true ou false, la clé d'une valeur d'une liste, plusieurs séparées par des virgules.",
    "2026-12-31 for a date, true or false, the key of a value of a list, several separated by commas.",
    "2026-12-31 para una fecha, true o false, la clave de un valor de una lista, varios separados por comas.",
    "2026-12-31 für ein Datum, true oder false, der Schlüssel eines Listenwerts, mehrere durch Kommas getrennt.",
    "2026-12-31 per una data, true o false, la chiave di un valore di un elenco, più valori separati da virgole.",
);
pub const SOURCE: Names = Names::new(
    "Copiée de",
    "Copied from",
    "Copiado de",
    "Kopiert von",
    "Copiato da",
);

/// Any of its names rather than none.
pub fn said(labels: &Labels, language: Language) -> &str {
    let own = labels.get(language).filter(|name| !name.is_empty());
    let any = || labels.iter().map(|(_, name)| name);
    own.or_else(|| any().find(|name| !name.is_empty()))
        .unwrap_or_default()
}

/// « 30 jours avant Date de fin ».
pub fn rule_name(amount: i32, unit: Unit, side: Side, date: &Labels) -> Labels {
    Labels::in_each(|language| {
        let date = said(date, language);
        if amount == 0 {
            return match language {
                Language::Fr => format!("Le jour de « {date} »"),
                Language::En => format!("On the day of “{date}”"),
                Language::Es => format!("El día de «{date}»"),
                Language::De => format!("Am Tag von „{date}“"),
                Language::It => format!("Il giorno di «{date}»"),
            };
        }
        let units = if amount == 1 { ONE_UNIT } else { UNITS };
        let unit = units[unit as usize].get(language);
        let side = SIDES[side as usize].get(language);
        let date = match language {
            Language::Fr | Language::En => date.to_owned(),
            Language::Es => format!("de {date}"),
            Language::It => format!("di {date}"),
            Language::De => format!("„{date}“"),
        };
        format!("{amount} {unit} {side} {date}")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_date_is_told_as_on_the_screen() {
        let date = Labels::in_every_language("Fin");
        let told = |amount, language| {
            let name = rule_name(amount, Unit::Day, Side::Before, &date);
            name.get(language).unwrap().to_owned()
        };
        assert_eq!(told(30, Language::Fr), "30 jours avant Fin");
        assert_eq!(told(1, Language::En), "1 day before Fin");
        assert_eq!(told(2, Language::Es), "2 días antes de Fin");
        assert_eq!(told(2, Language::It), "2 giorni prima di Fin");
        assert_eq!(told(2, Language::De), "2 Tage vor „Fin“");
        assert_eq!(told(0, Language::Fr), "Le jour de « Fin »");
    }
}
