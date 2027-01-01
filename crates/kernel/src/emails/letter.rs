//! What an e-mail says. Tenants write plain text only: it is shown as it is typed, and the
//! rest, that protects whoever receives it, is always there.

use chrono::{DateTime, Datelike, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::standard;
use crate::culture::Language;
use crate::text::{MAX_LENGTH, required};
use crate::{Error, Reason, Result};

/// That of the screens.
pub(super) const COLOR: &str = "#2350c9";
const MAX_BODY: usize = 4000;
const MAX_BUTTON: usize = 60;

/// Why an e-mail is sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, TS)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[ts(export, rename = "EmailKind")]
pub(crate) enum Message {
    Invitation,
    ForgottenPassword,
    /// To administer a customer account.
    CustomerInvitation,
    /// Instead of the one before the last, to whoever only enters with a provider.
    NoPassword,
    /// The code asked besides the password was removed by whoever administers the CRM.
    CodeRemoved,
    Trial,
}

impl Message {
    /// Those that a tenant writes as it likes. The others are those of the CRM.
    pub(super) const OF_TENANTS: [Self; 2] = [Self::Invitation, Self::ForgottenPassword];

    /// What its text can name.
    pub(super) fn variables(self) -> &'static [Variable] {
        match self {
            Self::Invitation => &[Variable::Company, Variable::Inviter, Variable::LinkEnd],
            Self::CustomerInvitation => &[Variable::Company, Variable::Inviter],
            Self::ForgottenPassword | Self::NoPassword => &[Variable::Company],
            Self::CodeRemoved | Self::Trial => &[],
        }
    }
}

/// Written between braces in a text, such as `{company}`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "EmailVariable")]
pub(super) enum Variable {
    Company,
    Inviter,
    LinkEnd,
}

impl Variable {
    fn name(self) -> &'static str {
        match self {
            Self::Company => "company",
            Self::Inviter => "inviter",
            Self::LinkEnd => "link_end",
        }
    }
}

/// What a tenant may change.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, sqlx::FromRow, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "EmailDraft")]
pub(crate) struct Draft {
    pub subject: String,
    /// An empty line starts another paragraph.
    pub body: String,
    pub button: String,
}

impl Draft {
    pub fn validated(self) -> Result<Self> {
        let body = self.body.replace("\r\n", "\n").trim().to_owned();
        let refused = if body.is_empty() {
            Some(Reason::Required)
        } else if body.chars().count() > MAX_BODY {
            Some(Reason::TooLong { max: MAX_BODY })
        } else if body.chars().any(|c| c.is_control() && c != '\n') {
            Some(Reason::ForbiddenCharacter)
        } else {
            None
        };
        if let Some(reason) = refused {
            return Err(Error::invalid(reason).on("body"));
        }
        let button = required("button", self.button)?;
        if button.chars().count() > MAX_BUTTON {
            return Err(Error::invalid(Reason::TooLong { max: MAX_BUTTON }).on("button"));
        }
        Ok(Self {
            subject: required("subject", self.subject)?,
            body,
            button,
        })
    }
}

/// What the variables stand for.
#[derive(Clone, Debug, Default)]
pub(crate) struct Values {
    /// Nothing when the CRM writes for itself.
    pub company: Option<String>,
    pub inviter: String,
    pub link_end: String,
}

impl Values {
    fn of(&self, variable: Variable) -> &str {
        match variable {
            Variable::Company => self.company.as_deref().unwrap_or("CRM"),
            Variable::Inviter => &self.inviter,
            Variable::LinkEnd => &self.link_end,
        }
    }

    /// Once: what a variable stands for is not read again. A word between braces that is
    /// none of them stays as it is.
    fn fill(&self, text: &str, variables: &[Variable]) -> String {
        let mut filled = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(start) = rest.find('{') {
            filled.push_str(&rest[..start]);
            rest = &rest[start..];
            let found = variables.iter().find_map(|variable| {
                let left = rest.strip_prefix('{')?.strip_prefix(variable.name())?;
                Some((variable, left.strip_prefix('}')?))
            });
            match found {
                Some((variable, left)) => {
                    filled.push_str(self.of(*variable));
                    rest = left;
                }
                None => {
                    filled.push('{');
                    rest = &rest[1..];
                }
            }
        }
        filled + rest
    }
}

/// How the e-mails of a tenant look.
#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub color: String,
    /// Whole address of the picture.
    pub logo: Option<String>,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            color: COLOR.to_owned(),
            logo: None,
        }
    }
}

/// Each part of an e-mail, ready to be shown.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, rename = "EmailPreview")]
pub(crate) struct Letter {
    pub subject: String,
    /// Shown at the top when there is no logo.
    pub name: String,
    pub logo: Option<String>,
    /// Their lines.
    pub paragraphs: Vec<Vec<String>>,
    pub button: String,
    pub color: String,
    /// Of the text on that color.
    pub ink: &'static str,
    /// What the link is worth.
    pub note: Option<String>,
    pub footer: String,
}

/// `#1b7a43`, in lowercase.
pub(super) fn color(typed: &str) -> Result<String> {
    let color = typed.trim().to_ascii_lowercase();
    let digits = color.strip_prefix('#').unwrap_or_default();
    if digits.len() == 6 && digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        Ok(color)
    } else {
        Err(Error::invalid(Reason::InvalidColor).on("color"))
    }
}

/// White, or a dark ink on a light color: the text of the button is read on any of them.
fn ink_on(color: &str) -> &'static str {
    let part = |at: usize| {
        let digits = color.get(at..at + 2).unwrap_or("00");
        let value = f64::from(u8::from_str_radix(digits, 16).unwrap_or_default()) / 255.0;
        if value <= 0.040_45 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    let light = 0.2126 * part(1) + 0.7152 * part(3) + 0.0722 * part(5);
    // Where white and the dark ink are as easy to read as each other.
    if light > 0.2 { "#151b2e" } else { "#ffffff" }
}

/// On a single line: a name could hide others lines of the message.
fn on_a_line(text: &str) -> String {
    let text: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    text.trim().to_owned()
}

impl Letter {
    /// `own` is the text of the tenant, if it wrote one.
    pub fn new(
        message: Message,
        language: Language,
        own: Option<Draft>,
        values: &Values,
        look: &Look,
    ) -> Self {
        let draft = own.unwrap_or_else(|| standard::draft(message, language));
        let variables = message.variables();
        let fill = |text: &str| values.fill(text, variables);
        let paragraphs = draft
            .body
            .split("\n\n")
            .map(|paragraph| paragraph.trim_matches('\n'))
            .filter(|paragraph| !paragraph.is_empty())
            .map(|paragraph| paragraph.split('\n').map(fill).collect())
            .collect();
        let company = values.company.as_deref();
        Self {
            subject: on_a_line(&fill(&draft.subject)),
            name: company.unwrap_or("CRM").to_owned(),
            logo: look.logo.clone(),
            paragraphs,
            button: fill(&draft.button),
            color: look.color.clone(),
            ink: ink_on(&look.color),
            note: standard::note(message, language, &values.link_end),
            footer: standard::footer(message, language, company),
        }
    }

    /// As mail programs read it: tables and styles on each element. Everything is escaped.
    pub fn html(&self, language: Language, link: &str) -> String {
        const SMALL: &str = "margin:0;font-size:14px;line-height:21px;color:#565f78";
        let Self { color, ink, .. } = self;
        let name = escape(&self.name);
        let head = match &self.logo {
            Some(logo) => format!(
                "<img src=\"{}\" alt=\"{name}\" height=\"40\" \
                 style=\"height:40px;max-width:240px;border:0;display:block\">",
                escape(logo)
            ),
            None => format!(
                "<p style=\"margin:0;font-size:20px;line-height:28px;font-weight:700;\
                 color:{color}\">{name}</p>"
            ),
        };
        let paragraphs: String = self
            .paragraphs
            .iter()
            .map(|lines| {
                let lines: Vec<String> = lines.iter().map(|line| escape(line)).collect();
                format!(
                    "<p style=\"margin:0 0 16px;font-size:16px;line-height:24px\">{}</p>",
                    lines.join("<br>")
                )
            })
            .collect();
        let note = self.note.as_ref().map_or_else(String::new, |note| {
            format!(
                "<tr><td style=\"padding:0 28px 20px\"><p style=\"{SMALL}\">{}</p></td></tr>",
                escape(note)
            )
        });
        format!(
            "<!doctype html><html lang=\"{language}\"><head><meta charset=\"utf-8\">\
             <meta name=\"viewport\" content=\"width=device-width\"><title>{subject}</title></head>\
             <body style=\"margin:0;background:#eef3fd\">\
             <table role=\"presentation\" width=\"100%\" cellpadding=\"0\" cellspacing=\"0\" \
             style=\"background:#eef3fd;font-family:Arial,Helvetica,sans-serif;color:#151b2e\">\
             <tr><td align=\"center\" style=\"padding:24px 12px\">\
             <table role=\"presentation\" width=\"100%\" cellpadding=\"0\" cellspacing=\"0\" \
             style=\"max-width:560px;background:#ffffff;border-radius:14px;text-align:left\">\
             <tr><td style=\"padding:28px 28px 20px\">{head}</td></tr>\
             <tr><td style=\"padding:0 28px 4px\">{paragraphs}</td></tr>\
             <tr><td style=\"padding:0 28px 20px\"><a href=\"{link}\" \
             style=\"display:inline-block;background:{color};color:{ink};font-size:16px;\
             line-height:22px;font-weight:700;text-decoration:none;border-radius:20px;\
             padding:10px 20px\">{button}</a></td></tr>\
             {note}\
             <tr><td style=\"padding:16px 28px 24px;border-top:1px solid #dce2f0\">\
             <p style=\"{SMALL}\">{footer}</p></td></tr>\
             </table></td></tr></table></body></html>",
            language = language.code(),
            subject = escape(&self.subject),
            link = escape(link),
            button = escape(&self.button),
            footer = escape(&self.footer),
        )
    }
}

fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            c => escaped.push(c),
        }
    }
    escaped
}

/// `8 janvier 2027`, where the clocks are those of `zone`.
pub(crate) fn day(at: DateTime<Utc>, zone: Tz, language: Language) -> String {
    let at = at.with_timezone(&zone);
    let month = standard::month(language, at.month0() as usize);
    let (day, year) = (at.day(), at.year());
    match language {
        Language::Fr if day == 1 => format!("1er {month} {year}"),
        Language::Fr | Language::En | Language::It => format!("{day} {month} {year}"),
        Language::Es => format!("{day} de {month} de {year}"),
        Language::De => format!("{day}. {month} {year}"),
    }
}

const _: () = assert!(MAX_BUTTON < MAX_LENGTH);

#[cfg(test)]
mod tests {
    use chrono::TimeZone;

    use super::*;

    fn values() -> Values {
        Values {
            company: Some("Norélia <b>".to_owned()),
            inviter: "{company}\r\nBcc: x".to_owned(),
            link_end: "8 janvier 2027".to_owned(),
        }
    }

    fn letter(subject: &str, body: &str) -> Letter {
        let draft = Draft {
            subject: subject.to_owned(),
            body: body.to_owned(),
            button: "Go".to_owned(),
        };
        let look = Look::default();
        Letter::new(
            Message::Invitation,
            Language::Fr,
            Some(draft),
            &values(),
            &look,
        )
    }

    #[test]
    fn variables_are_replaced_once() {
        let letter = letter(
            "{inviter} : {company}",
            "{company}{other}{\n{link_end}\n\n\nfin",
        );
        assert_eq!(letter.subject, "{company}  Bcc: x : Norélia <b>");
        let lines = [vec!["Norélia <b>{other}{", "8 janvier 2027"], vec!["fin"]];
        assert_eq!(letter.paragraphs, lines);
    }

    #[test]
    fn nothing_that_is_typed_becomes_html() {
        let letter = letter("s", "<script>alert(1)</script> \"{company}\"");
        let html = letter.html(Language::Fr, "https://crm.example.com/invitation#a&b\"c");
        assert!(
            html.contains("&lt;script&gt;alert(1)&lt;/script&gt; &quot;Norélia &lt;b&gt;&quot;")
        );
        assert!(!html.contains("<script"));
        assert!(html.contains("href=\"https://crm.example.com/invitation#a&amp;b&quot;c\""));
        assert!(html.contains("8 janvier 2027"));
    }

    #[test]
    fn every_text_of_the_crm_is_one_that_a_tenant_could_write() {
        for language in Language::ALL {
            for message in [
                Message::Invitation,
                Message::ForgottenPassword,
                Message::CustomerInvitation,
                Message::NoPassword,
                Message::CodeRemoved,
                Message::Trial,
            ] {
                let draft = standard::draft(message, language);
                assert_eq!(draft.clone().validated().unwrap(), draft);
                let letter = Letter::new(message, language, None, &values(), &Look::default());
                let filled = letter.html(language, "https://a");
                assert!(!filled.contains("{link_end}"), "{filled}");
                assert!(!filled.contains("{inviter}"), "{filled}");
            }
        }
    }

    #[test]
    fn days_are_written_out_in_each_language() {
        let at = Utc.with_ymd_and_hms(2027, 1, 7, 23, 30, 0).unwrap();
        let paris = chrono_tz::Europe::Paris;
        for (language, expected) in [
            (Language::Fr, "8 janvier 2027"),
            (Language::En, "8 January 2027"),
            (Language::Es, "8 de enero de 2027"),
            (Language::De, "8. Januar 2027"),
            (Language::It, "8 gennaio 2027"),
        ] {
            assert_eq!(day(at, paris, language), expected);
        }
        let first = Utc.with_ymd_and_hms(2027, 2, 1, 12, 0, 0).unwrap();
        assert_eq!(day(first, paris, Language::Fr), "1er février 2027");
    }

    #[test]
    fn the_button_is_read_on_any_color() {
        assert_eq!(ink_on("#1b7a43"), "#ffffff");
        assert_eq!(ink_on(COLOR), "#ffffff");
        assert_eq!(ink_on("#ffe14d"), "#151b2e");
        assert_eq!(color(" #1B7A43 ").unwrap(), "#1b7a43");
        for wrong in ["", "red", "#fff", "#12345g", "#1b7a43;x"] {
            assert!(color(wrong).is_err(), "{wrong}");
        }
    }
}
