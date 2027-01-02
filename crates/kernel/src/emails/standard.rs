//! The texts of the CRM, in every language of the screens. Tenants may replace some of them:
//! see [`super::company`]. The sentences on the link and at the bottom stay.

use super::letter::{Draft, Message};
use crate::culture::Language;

pub(super) fn draft(message: Message, language: Language) -> Draft {
    let (subject, body, button) = match message {
        Message::Invitation => invitation(language),
        Message::ForgottenPassword => forgotten_password(language),
        Message::CustomerInvitation => customer_invitation(language),
        Message::NoPassword => no_password(language),
        Message::CodeRemoved => code_removed(language),
        Message::Trial => trial(language),
    };
    Draft {
        subject: subject.to_owned(),
        body: body.to_owned(),
        button: button.to_owned(),
    }
}

type Text = (&'static str, &'static str, &'static str);

fn invitation(language: Language) -> Text {
    match language {
        Language::Fr => (
            "{inviter} vous invite chez {company}",
            "Bonjour,\n\n{inviter} vous invite à rejoindre {company} dans le CRM. Créez votre \
             accès pour commencer.",
            "Créer mon accès",
        ),
        Language::En => (
            "{inviter} invites you to {company}",
            "Hello,\n\n{inviter} invites you to join {company} in the CRM. Create your access to \
             get started.",
            "Create my access",
        ),
        Language::Es => (
            "{inviter} le invita a {company}",
            "Hola:\n\n{inviter} le invita a unirse a {company} en el CRM. Cree su acceso para \
             empezar.",
            "Crear mi acceso",
        ),
        Language::De => (
            "{inviter} lädt Sie zu {company} ein",
            "Guten Tag,\n\n{inviter} lädt Sie ein, {company} im CRM beizutreten. Erstellen Sie \
             Ihren Zugang, um loszulegen.",
            "Meinen Zugang erstellen",
        ),
        Language::It => (
            "{inviter} La invita in {company}",
            "Buongiorno,\n\n{inviter} La invita a entrare in {company} nel CRM. Crei il Suo \
             accesso per iniziare.",
            "Creare il mio accesso",
        ),
    }
}

fn forgotten_password(language: Language) -> Text {
    match language {
        Language::Fr => (
            "Choisissez un nouveau mot de passe",
            "Bonjour,\n\nVous avez demandé un nouveau mot de passe pour le CRM. Choisissez-le avec \
             ce bouton.",
            "Choisir mon mot de passe",
        ),
        Language::En => (
            "Choose a new password",
            "Hello,\n\nYou asked for a new password for the CRM. Choose it with this button.",
            "Choose my password",
        ),
        Language::Es => (
            "Elija una nueva contraseña",
            "Hola:\n\nHa pedido una nueva contraseña para el CRM. Elíjala con este botón.",
            "Elegir mi contraseña",
        ),
        Language::De => (
            "Wählen Sie ein neues Passwort",
            "Guten Tag,\n\nSie haben ein neues Passwort für das CRM angefordert. Wählen Sie es mit \
             dieser Schaltfläche.",
            "Mein Passwort wählen",
        ),
        Language::It => (
            "Scelga una nuova password",
            "Buongiorno,\n\nHa chiesto una nuova password per il CRM. La scelga con questo \
             pulsante.",
            "Scegliere la mia password",
        ),
    }
}

/// Here, the company is the customer account.
fn customer_invitation(language: Language) -> Text {
    match language {
        Language::Fr => (
            "{inviter} vous invite à administrer {company}",
            "Bonjour,\n\n{inviter} vous invite à administrer le compte client {company} dans le \
             CRM : ses entreprises, leur espace et leurs administrateurs.",
            "Accepter",
        ),
        Language::En => (
            "{inviter} invites you to administer {company}",
            "Hello,\n\n{inviter} invites you to administer the customer account {company} in the \
             CRM: its companies, their space and their administrators.",
            "Accept",
        ),
        Language::Es => (
            "{inviter} le invita a administrar {company}",
            "Hola:\n\n{inviter} le invita a administrar la cuenta de cliente {company} en el CRM: \
             sus empresas, su espacio y sus administradores.",
            "Aceptar",
        ),
        Language::De => (
            "{inviter} lädt Sie ein, {company} zu verwalten",
            "Guten Tag,\n\n{inviter} lädt Sie ein, das Kundenkonto {company} im CRM zu verwalten: \
             seine Unternehmen, ihren Speicherplatz und ihre Administratoren.",
            "Annehmen",
        ),
        Language::It => (
            "{inviter} La invita ad amministrare {company}",
            "Buongiorno,\n\n{inviter} La invita ad amministrare l'account cliente {company} nel \
             CRM: le sue aziende, il loro spazio e i loro amministratori.",
            "Accettare",
        ),
    }
}

fn no_password(language: Language) -> Text {
    match language {
        Language::Fr => (
            "Vous n'avez pas de mot de passe",
            "Bonjour,\n\nVous avez demandé un nouveau mot de passe pour le CRM, mais vous n'en avez \
             pas : vous entrez avec un service de connexion, comme Microsoft ou Google.\n\nSur la \
             page de connexion de votre entreprise, choisissez le bouton de ce service.",
            "Aller au CRM",
        ),
        Language::En => (
            "You have no password",
            "Hello,\n\nYou asked for a new password for the CRM, but you do not have one: you sign \
             in with a service, such as Microsoft or Google.\n\nOn the sign-in page of your \
             company, choose the button of that service.",
            "Go to the CRM",
        ),
        Language::Es => (
            "No tiene contraseña",
            "Hola:\n\nHa pedido una nueva contraseña para el CRM, pero no tiene ninguna: entra con \
             un servicio de conexión, como Microsoft o Google.\n\nEn la página de conexión de su \
             empresa, elija el botón de ese servicio.",
            "Ir al CRM",
        ),
        Language::De => (
            "Sie haben kein Passwort",
            "Guten Tag,\n\nSie haben ein neues Passwort für das CRM angefordert, haben aber keines: \
             Sie melden sich mit einem Dienst an, zum Beispiel Microsoft oder Google.\n\nWählen Sie \
             auf der Anmeldeseite Ihres Unternehmens die Schaltfläche dieses Dienstes.",
            "Zum CRM",
        ),
        Language::It => (
            "Non ha una password",
            "Buongiorno,\n\nHa chiesto una nuova password per il CRM, ma non ne ha una: entra con un \
             servizio di accesso, come Microsoft o Google.\n\nNella pagina di accesso della Sua \
             azienda, scelga il pulsante di quel servizio.",
            "Andare al CRM",
        ),
    }
}

fn code_removed(language: Language) -> Text {
    match language {
        Language::Fr => (
            "Votre code de connexion a été retiré",
            "Bonjour,\n\nL'administrateur du CRM a retiré le code demandé après votre mot de \
             passe. Toutes vos connexions ouvertes ont été fermées.\n\nEntrez avec votre mot de \
             passe, puis créez un nouveau code.",
            "Aller au CRM",
        ),
        Language::En => (
            "Your sign-in code was removed",
            "Hello,\n\nThe administrator of the CRM removed the code asked after your password. \
             You were signed out everywhere.\n\nSign in with your password, then create a new \
             code.",
            "Go to the CRM",
        ),
        Language::Es => (
            "Se ha retirado su código de conexión",
            "Hola:\n\nEl administrador del CRM ha retirado el código que se pide después de su \
             contraseña. Se han cerrado todas sus sesiones.\n\nEntre con su contraseña y cree un \
             código nuevo.",
            "Ir al CRM",
        ),
        Language::De => (
            "Ihr Anmeldecode wurde entfernt",
            "Guten Tag,\n\nder Administrator des CRM hat den Code entfernt, der nach Ihrem \
             Passwort abgefragt wird. Sie wurden überall abgemeldet.\n\nMelden Sie sich mit Ihrem \
             Passwort an und erstellen Sie einen neuen Code.",
            "Zum CRM",
        ),
        Language::It => (
            "Il Suo codice di accesso è stato rimosso",
            "Buongiorno,\n\nL'amministratore del CRM ha rimosso il codice richiesto dopo la Sua \
             password. Tutte le Sue sessioni sono state chiuse.\n\nEntri con la Sua password, poi \
             crei un nuovo codice.",
            "Andare al CRM",
        ),
    }
}

fn trial(language: Language) -> Text {
    match language {
        Language::Fr => (
            "E-mail d'essai du CRM",
            "Bonjour,\n\nCet e-mail est arrivé : le CRM peut envoyer les siens.",
            "Aller au CRM",
        ),
        Language::En => (
            "Test email from the CRM",
            "Hello,\n\nThis email has arrived: the CRM can send its own.",
            "Go to the CRM",
        ),
        Language::Es => (
            "Correo de prueba del CRM",
            "Hola:\n\nEste correo ha llegado: el CRM puede enviar los suyos.",
            "Ir al CRM",
        ),
        Language::De => (
            "Test-E-Mail des CRM",
            "Guten Tag,\n\ndiese E-Mail ist angekommen: Das CRM kann seine eigenen senden.",
            "Zum CRM",
        ),
        Language::It => (
            "E-mail di prova del CRM",
            "Buongiorno,\n\nQuesta e-mail è arrivata: il CRM può inviare le sue.",
            "Andare al CRM",
        ),
    }
}

/// What the link is worth. `end` is its last day, for those that have one.
pub(super) fn note(message: Message, language: Language, end: &str) -> Option<String> {
    Some(match message {
        Message::Invitation | Message::CustomerInvitation => match language {
            Language::Fr => format!("Ce lien sert une fois, jusqu'au {end}."),
            Language::En => format!("This link works once, until {end}."),
            Language::Es => format!("Este enlace sirve una vez, hasta el {end}."),
            Language::De => format!("Dieser Link funktioniert einmal, bis zum {end}."),
            Language::It => format!("Questo link serve una volta, fino al {end}."),
        },
        Message::ForgottenPassword => match language {
            Language::Fr => "Ce lien sert une fois, pendant 1 heure.",
            Language::En => "This link works once, for 1 hour.",
            Language::Es => "Este enlace sirve una vez, durante 1 hora.",
            Language::De => "Dieser Link funktioniert einmal, 1 Stunde lang.",
            Language::It => "Questo link serve una volta, per 1 ora.",
        }
        .to_owned(),
        Message::NoPassword | Message::CodeRemoved | Message::Trial => return None,
    })
}

/// Who sends it, and what to do with it when it makes no sense.
pub(super) fn footer(message: Message, language: Language, company: Option<&str>) -> String {
    let sent = match (language, company) {
        (Language::Fr, Some(company)) => format!("Envoyé par le CRM pour {company}."),
        (Language::En, Some(company)) => format!("Sent by the CRM for {company}."),
        (Language::Es, Some(company)) => format!("Enviado por el CRM para {company}."),
        (Language::De, Some(company)) => format!("Vom CRM für {company} gesendet."),
        (Language::It, Some(company)) => format!("Inviato dal CRM per {company}."),
        (Language::Fr, None) => "Envoyé par le CRM.".to_owned(),
        (Language::En, None) => "Sent by the CRM.".to_owned(),
        (Language::Es, None) => "Enviado por el CRM.".to_owned(),
        (Language::De, None) => "Vom CRM gesendet.".to_owned(),
        (Language::It, None) => "Inviato dal CRM.".to_owned(),
    };
    let company = company.unwrap_or("CRM");
    let otherwise = match message {
        Message::Invitation | Message::CustomerInvitation => match language {
            Language::Fr => format!("Vous ne connaissez pas {company} ? Ne faites rien."),
            Language::En => format!("You do not know {company}? Do nothing."),
            Language::Es => format!("¿No conoce {company}? No haga nada."),
            Language::De => format!("Sie kennen {company} nicht? Dann ist nichts zu tun."),
            Language::It => format!("Non conosce {company}? Non faccia nulla."),
        },
        Message::ForgottenPassword | Message::NoPassword => match language {
            Language::Fr => "Vous n'avez rien demandé ? Ne faites rien : rien ne change.",
            Language::En => "You did not ask for anything? Do nothing: nothing changes.",
            Language::Es => "¿No ha pedido nada? No haga nada: nada cambia.",
            Language::De => {
                "Sie haben nichts angefordert? Dann ist nichts zu tun: Alles bleibt, \
                             wie es ist."
            }
            Language::It => "Non ha chiesto nulla? Non faccia nulla: nulla cambia.",
        }
        .to_owned(),
        Message::CodeRemoved => match language {
            Language::Fr => "Vous n'avez rien demandé ? Prévenez l'administrateur du CRM.",
            Language::En => "You did not ask for anything? Tell the administrator of the CRM.",
            Language::Es => "¿No ha pedido nada? Avise al administrador del CRM.",
            Language::De => {
                "Sie haben nichts angefordert? Informieren Sie den Administrator des CRM."
            }
            Language::It => "Non ha chiesto nulla? Avvisi l'amministratore del CRM.",
        }
        .to_owned(),
        Message::Trial => return sent,
    };
    format!("{sent} {otherwise}")
}

const MONTHS: [[&str; 12]; 5] = [
    [
        "janvier",
        "février",
        "mars",
        "avril",
        "mai",
        "juin",
        "juillet",
        "août",
        "septembre",
        "octobre",
        "novembre",
        "décembre",
    ],
    [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ],
    [
        "enero",
        "febrero",
        "marzo",
        "abril",
        "mayo",
        "junio",
        "julio",
        "agosto",
        "septiembre",
        "octubre",
        "noviembre",
        "diciembre",
    ],
    [
        "Januar",
        "Februar",
        "März",
        "April",
        "Mai",
        "Juni",
        "Juli",
        "August",
        "September",
        "Oktober",
        "November",
        "Dezember",
    ],
    [
        "gennaio",
        "febbraio",
        "marzo",
        "aprile",
        "maggio",
        "giugno",
        "luglio",
        "agosto",
        "settembre",
        "ottobre",
        "novembre",
        "dicembre",
    ],
];

pub(super) fn month(language: Language, rank: usize) -> &'static str {
    let months = match language {
        Language::Fr => &MONTHS[0],
        Language::En => &MONTHS[1],
        Language::Es => &MONTHS[2],
        Language::De => &MONTHS[3],
        Language::It => &MONTHS[4],
    };
    months[rank]
}
