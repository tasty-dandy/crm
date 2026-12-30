//! What a module lets go into a copy of a tenant.

/// Records copied from one table. Those of the other tables stay out.
///
/// A row whose parents stay out does too, without having to say so, as long as
/// a foreign key leads to them.
#[derive(Debug)]
pub struct CopiedTable {
    /// The full one.
    pub(super) name: String,
    pub(super) condition: Option<String>,
    pub(super) masks: Vec<Mask>,
}

impl CopiedTable {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            condition: None,
            masks: Vec::new(),
        }
    }

    /// Only the rows for which this SQL condition holds. It names columns with
    /// their table, and its schema.
    pub fn only(mut self, condition: String) -> Self {
        self.condition = Some(condition);
        self
    }

    pub fn mask(mut self, mask: Mask) -> Self {
        self.masks.push(mask);
        self
    }
}

/// Makes a column say nothing of a real person.
#[derive(Debug)]
pub enum Mask {
    /// Left without a value.
    Empty(String),
    /// A text made up, for a column that must have one.
    Text(&'static str),
    /// Names made up. No first name stays so.
    Person {
        first_name: &'static str,
        last_name: &'static str,
    },
    /// Addresses that cannot receive anything.
    Email(&'static str),
    Phone(&'static str),
}
