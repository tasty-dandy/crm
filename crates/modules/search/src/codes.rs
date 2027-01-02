//! What a value is called when it leads to something else: a step of a list, a country, someone,
//! a team. These names are read when someone searches, in their language: they can change
//! without anything being indexed again.

use std::collections::HashMap;

use crm_kernel::views::Kind;
use crm_kernel::{Result, TenantTx, countries};
use crm_schemas::listed;
use crm_views::Words;

use crate::typed::{Word, plain};

struct Called {
    code: String,
    name: String,
    plain: String,
}

impl Called {
    fn new(code: String, name: String) -> Self {
        Self {
            plain: plain(&name),
            code,
            name,
        }
    }
}

/// The names of what some fields lead to, by field where they come from.
#[derive(Default)]
pub struct Codes(HashMap<String, Vec<Called>>);

/// What the values of these fields are. None for those that lead to records: see
/// [`crate::finding`].
pub fn family(kind: &Kind, field: &str) -> Option<String> {
    match kind {
        Kind::List(list) => Some(format!("list {list}")),
        Kind::Choice(_) => Some(format!("choice {field}")),
        Kind::Country => Some("country".to_owned()),
        Kind::Person => Some("person".to_owned()),
        Kind::Team => Some("team".to_owned()),
        _ => None,
    }
}

impl Codes {
    /// Those of these fields, each with its key.
    pub async fn read(
        tx: &mut TenantTx,
        words: &Words,
        fields: impl Iterator<Item = (&str, &Kind)>,
    ) -> Result<Self> {
        let mut all = Self::default();
        for (key, kind) in fields {
            let Some(family) = family(kind, key) else {
                continue;
            };
            if all.0.contains_key(&family) {
                continue;
            }
            let named: Vec<(String, String)> = match kind {
                Kind::List(list) => {
                    let values = listed(tx, list).await?.into_iter();
                    let named = values.map(|one| (words.text(&one.labels), one.key));
                    named.map(|(name, key)| (key, name)).collect()
                }
                Kind::Choice(choices) => {
                    let values = choices.iter();
                    values
                        .map(|(key, labels)| (key.to_owned(), words.text(&labels)))
                        .collect()
                }
                Kind::Country => {
                    let values = countries::all_names(tx).await?.into_iter();
                    values
                        .map(|(code, labels)| (code, words.text(&labels)))
                        .collect()
                }
                Kind::Person => {
                    sqlx::query_as("SELECT user_id::text, name FROM kernel.members")
                        .fetch_all(tx.conn())
                        .await?
                }
                Kind::Team => {
                    sqlx::query_as("SELECT id::text, name FROM kernel.teams")
                        .fetch_all(tx.conn())
                        .await?
                }
                _ => continue,
            };
            let named = named.into_iter();
            let named = named.map(|(code, name)| Called::new(code, name));
            all.0.insert(family, named.collect());
        }
        Ok(all)
    }

    /// Those whose name has this part of a word.
    pub fn with(&self, family: &str, part: &str) -> Vec<String> {
        let all = self.0.get(family).into_iter().flatten();
        let found = all.filter(|one| one.plain.contains(part));
        found.map(|one| one.code.clone()).collect()
    }

    pub fn name(&self, family: &str, code: &str) -> Option<&str> {
        let mut all = self.0.get(family).into_iter().flatten();
        all.find(|one| one.code == code)
            .map(|one| one.name.as_str())
    }
}

/// Whether what something is called has this word.
pub fn is_called(name: &str, word: &Word) -> bool {
    word.is_in(&plain(name))
}
