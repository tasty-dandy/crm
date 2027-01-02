//! Whether the key of the CRM is the one that encrypted what the system database holds, and
//! what has to be typed again if that one is lost.

use std::fmt;

use sqlx::FromRow;
use uuid::Uuid;

use crate::{Db, Result};

/// What a key opens. These texts are for whoever runs the command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Storage,
    Server,
    Mailer,
    Translation,
    Registry,
    Phone,
    Email,
    Provider,
    Repository,
    Service,
    Receiver,
    Snowflake,
}

/// Every encrypted value, with its column. Each query gives what it is bound to, the value,
/// the name of what it opens, and its company: `NULL` for the CRM itself.
const VALUES: [(Kind, &str, &str); 12] = [
    (
        Kind::Storage,
        "system.backup_storage.secret",
        "SELECT id, secret, NULL AS name, NULL AS company, true AS kept
         FROM system.backup_storage",
    ),
    (
        Kind::Server,
        "system.servers.password",
        "SELECT id, password AS secret, name, NULL AS company, true AS kept
         FROM system.servers WHERE password IS NOT NULL ORDER BY name",
    ),
    (
        Kind::Mailer,
        "system.mailer.access_key",
        "SELECT id, access_key AS secret, NULL AS name, NULL AS company, true AS kept
         FROM system.mailer",
    ),
    (
        Kind::Translation,
        "system.translation.access_key",
        "SELECT id, access_key AS secret, NULL AS name, NULL AS company, true AS kept
         FROM system.translation",
    ),
    (
        Kind::Registry,
        "system.registries.access_key",
        "SELECT id, access_key AS secret, name, NULL AS company, true AS kept
         FROM system.registries WHERE access_key IS NOT NULL ORDER BY name",
    ),
    (
        Kind::Phone,
        "system.second_factors.secret",
        "SELECT id, secret, NULL AS name, NULL AS company, true AS kept
         FROM system.second_factors",
    ),
    (
        Kind::Email,
        "system.emails.content",
        "SELECT id, content AS secret, NULL AS name, NULL AS company, state = 'waiting' AS kept
         FROM system.emails WHERE content IS NOT NULL",
    ),
    (
        Kind::Provider,
        "system.oidc_provider_secrets.client_secret",
        "SELECT p.id, s.client_secret AS secret, p.name, t.name AS company,
                t.state = 'open' AND t.production_id IS NULL AS kept
         FROM system.oidc_provider_secrets s
             JOIN system.oidc_providers p ON p.id = s.provider_id
             JOIN system.tenants t ON t.id = s.tenant_id
         ORDER BY t.name, p.name",
    ),
    (
        Kind::Repository,
        "system.git_repository_keys.access_key",
        "SELECT k.repository_id AS id, k.access_key AS secret, NULL AS name, t.name AS company,
                t.state = 'open' AND t.production_id IS NULL AS kept
         FROM system.git_repository_keys k JOIN system.tenants t ON t.id = k.tenant_id
         ORDER BY t.name",
    ),
    (
        Kind::Service,
        "system.service_keys.access_key",
        "SELECT a.id, k.access_key AS secret, t.name AS company,
                COALESCE(a.labels->>'fr', (SELECT min(value) FROM jsonb_each_text(a.labels)))
                    AS name,
                t.state = 'open' AND t.production_id IS NULL AS kept
         FROM system.service_keys k
             JOIN system.service_access a ON a.id = k.access_id
             JOIN system.tenants t ON t.id = k.tenant_id
         ORDER BY t.name, a.id",
    ),
    (
        Kind::Receiver,
        "system.receiver_keys.secret",
        "SELECT r.id, k.secret, r.name, t.name AS company,
                t.state = 'open' AND t.production_id IS NULL AS kept
         FROM system.receiver_keys k
             JOIN system.receivers r ON r.id = k.receiver_id
             JOIN system.tenants t ON t.id = k.tenant_id
         WHERE k.secret IS NOT NULL ORDER BY t.name, r.name",
    ),
    (
        Kind::Snowflake,
        "system.snowflake_keys.private_key",
        "SELECT k.link_id AS id, k.private_key AS secret, NULL AS name, t.name AS company,
                t.state = 'open' AND t.production_id IS NULL AS kept
         FROM system.snowflake_keys k JOIN system.tenants t ON t.id = k.tenant_id
         ORDER BY t.name",
    ),
];

#[derive(FromRow)]
struct Value {
    id: Uuid,
    secret: Vec<u8>,
    name: Option<String>,
    company: Option<String>,
    /// Not that of a copy, which does not come back.
    kept: bool,
}

/// Something that the key does not open. It says what to do about it, never what it was.
#[derive(Clone, Debug)]
pub struct Lost {
    kind: Kind,
    name: String,
    company: String,
    count: usize,
}

impl fmt::Display for Lost {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            kind,
            name,
            company,
            count,
        } = self;
        match kind {
            Kind::Storage => {
                f.write_str("le secret du second emplacement, dans Administration › Sauvegardes")
            }
            Kind::Server => write!(
                f,
                "le mot de passe du serveur de bases « {name} », dans Administration › Serveurs de bases"
            ),
            Kind::Mailer => {
                f.write_str("la clé de l'envoi des e-mails, dans Administration › E-mails")
            }
            Kind::Translation => {
                f.write_str("la clé de la traduction, dans Administration › Traduction")
            }
            Kind::Registry => write!(
                f,
                "la clé du registre « {name} », dans Administration › Registres"
            ),
            Kind::Phone => write!(
                f,
                "le code de connexion sur téléphone, à activer de nouveau (personnes : {count}). \
                 Chacun entre avec un code de secours, ou après « remove-code <e-mail> »"
            ),
            Kind::Email => write!(
                f,
                "les e-mails qui attendaient de partir, à envoyer de nouveau ({count})"
            ),
            Kind::Provider => write!(
                f,
                "{company} : le secret du service de connexion « {name} », dans Connexion"
            ),
            Kind::Repository => {
                write!(f, "{company} : la clé du dépôt git, dans Environnements")
            }
            Kind::Service => write!(f, "{company} : la clé du service « {name} », dans Services"),
            Kind::Receiver => write!(
                f,
                "{company} : le secret du service webhook « {name} », dans Services webhook"
            ),
            Kind::Snowflake => write!(
                f,
                "{company} : le compte Snowflake, à relier de nouveau dans Données pour les rapports"
            ),
        }
    }
}

/// What the key opens, in the whole system database.
pub(super) struct Check {
    /// At least one value. Without any, nothing tells whether it is the right key.
    pub opened: bool,
    /// The servers among those that stay closed.
    pub servers: Vec<Uuid>,
    pub lost: Vec<Lost>,
    closed: bool,
}

impl Check {
    /// It opens nothing of what there is. One that opens something is the right one: the rest
    /// was already lost before.
    pub fn is_wrong(&self) -> bool {
        self.closed && !self.opened
    }

    pub async fn of(db: &Db) -> Result<Self> {
        let mut check = Self {
            opened: false,
            servers: Vec::new(),
            lost: Vec::new(),
            closed: false,
        };
        let mut tx = db.system().begin().await?;
        // The rows of all the tenants, as for a backup.
        sqlx::query("SELECT set_config('app.whole_backup', 'on', true)")
            .execute(&mut *tx)
            .await?;
        for (kind, _, query) in VALUES {
            let values: Vec<Value> = sqlx::query_as(query).fetch_all(&mut *tx).await?;
            for value in values {
                let key = db.secret_key();
                if key.is_ok_and(|key| key.decrypt(value.id, &value.secret).is_ok()) {
                    check.opened = true;
                } else {
                    check.closed = true;
                    check.add(kind, value);
                }
            }
        }
        tx.rollback().await?;
        Ok(check)
    }

    fn add(&mut self, kind: Kind, value: Value) {
        if kind == Kind::Server {
            self.servers.push(value.id);
        }
        if !value.kept {
            return;
        }
        // Those of people are counted, not named.
        if let Some(last) = self.lost.last_mut()
            && last.kind == kind
            && matches!(kind, Kind::Phone | Kind::Email)
        {
            last.count += 1;
            return;
        }
        self.lost.push(Lost {
            kind,
            name: value.name.unwrap_or_default(),
            company: value.company.unwrap_or_default(),
            count: 1,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Not encrypted, or good for a few minutes only.
    const OTHERS: [&str; 3] = [
        "system.email_logos.content",
        "system.second_factors_to_prove.secret",
        "system.service_files.content",
    ];

    #[test]
    fn every_encrypted_value_is_checked() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/migrations/system");
        let mut found = Vec::new();
        for file in std::fs::read_dir(folder).unwrap() {
            let text = std::fs::read_to_string(file.unwrap().path()).unwrap();
            let mut table = "";
            for line in text.lines() {
                let words: Vec<&str> = line.split_whitespace().collect();
                if let ["CREATE" | "ALTER", "TABLE", name, ..] = words[..] {
                    table = name;
                }
                let kind = |word: &&str| word.trim_end_matches([',', ';']) == "bytea";
                if let Some(at) = words.iter().position(kind).filter(|_| !line.contains("--")) {
                    found.push(format!("{table}.{}", words[at - 1]));
                }
            }
        }
        found.sort();
        let mut known: Vec<&str> = VALUES.iter().map(|(_, column, _)| *column).collect();
        known.extend(OTHERS);
        known.sort_unstable();
        assert_eq!(found, known, "what has to be typed again without the key?");
    }

    #[test]
    fn people_are_counted() {
        let value = || Value {
            id: Uuid::now_v7(),
            secret: Vec::new(),
            name: None,
            company: None,
            kept: true,
        };
        let mut check = Check {
            opened: false,
            servers: Vec::new(),
            lost: Vec::new(),
            closed: true,
        };
        check.add(Kind::Phone, value());
        check.add(Kind::Phone, value());
        check.add(Kind::Email, value());
        assert_eq!(check.lost.len(), 2);
        assert!(check.lost[0].to_string().contains("personnes : 2"));
        assert!(check.is_wrong());
        check.opened = true;
        assert!(!check.is_wrong());
    }
}
