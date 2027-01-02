//! Everything that is refused in some settings at once, for whoever sends them whole: a
//! screen only shows the first one.

use crm_kernel::{Error, Result};

#[derive(Debug, Default)]
pub struct Wrongs(Vec<Error>);

impl Wrongs {
    /// What is wrong somewhere is told once: the first reason is why there are others.
    pub fn add(&mut self, error: Error) {
        let known = error.field().is_some_and(|field| self.has(field));
        if !known {
            self.0.push(error);
        }
    }

    /// Keeps a refusal. A failure goes on.
    pub fn keep<T>(&mut self, checked: Result<T>) -> Result<Option<T>> {
        match checked {
            Ok(value) => Ok(Some(value)),
            Err(error) if error.reason().is_some() => {
                self.add(error);
                Ok(None)
            }
            Err(error) => Err(error),
        }
    }

    /// Whether something is wrong there.
    pub fn has(&self, field: &str) -> bool {
        self.0.iter().any(|one| one.field() == Some(field))
    }

    /// Whether something is wrong there, or in it.
    pub fn touches(&self, path: &str) -> bool {
        let mut fields = self.0.iter().filter_map(Error::field);
        fields.any(|field| {
            let rest = field.strip_prefix(path);
            rest.is_some_and(|rest| rest.is_empty() || rest.starts_with(['.', '[']))
        })
    }

    /// The same, told from what has it.
    pub fn within(self, parent: &str) -> Self {
        Self(self.0.into_iter().map(|one| one.within(parent)).collect())
    }

    pub fn extend(&mut self, others: Self) {
        for one in others.0 {
            self.add(one);
        }
    }

    pub fn first(self) -> Result<()> {
        self.0.into_iter().next().map_or(Ok(()), Err)
    }

    pub fn all(self) -> Vec<Error> {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use crm_kernel::Reason;

    use super::*;

    #[test]
    fn a_place_is_told_once() {
        let required = |field: &str| Error::invalid(Reason::Required).on(field);
        let mut all = Wrongs::default();
        for field in ["steps[1].to", "steps[1].to", "steps[10].key"] {
            all.add(required(field));
        }
        assert!(all.has("steps[1].to") && !all.has("steps[1]"));
        assert!(all.touches("steps[1]") && all.touches("steps[10]") && !all.touches("steps[11]"));
        let all = all.within("definition").all();
        let fields: Vec<_> = all.iter().filter_map(Error::field).collect();
        assert_eq!(fields, ["definition.steps[1].to", "definition.steps[10].key"]);
    }
}
