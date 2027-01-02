use chrono::{DateTime, Utc};
use crm_kernel::text::{optional, required};
use crm_kernel::{Error, Reason as Common, Result};
use crm_schemas::Specialization;
use crm_schemas::formats::{Kind, Written};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, TS)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
#[ts(export)]
pub enum Status {
    Prospect,
    Customer,
    Inactive,
}

#[derive(Debug, Serialize, Deserialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct Account {
    pub id: Uuid,
    pub name: String,
    pub status: Status,
    /// Tells how the two numbers below are written. Two-letter ISO 3166 code.
    pub country: Option<String>,
    /// Official company number (SIREN in France).
    pub registration_number: Option<String>,
    pub vat_number: Option<String>,
    pub website: Option<String>,
    /// Key of its industry.
    pub industry: Option<String>,
    /// Group this company belongs to.
    pub parent_id: Option<Uuid>,
    /// Member in charge of this account.
    pub assigned_user_id: Option<Uuid>,
    /// Incremented by each change, to detect concurrent edits.
    pub version: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub archived_at: Option<DateTime<Utc>>,
}

/// An account with the values of its custom properties.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ExtendedAccount {
    #[serde(flatten)]
    pub account: Account,
    pub extended: Map<String, Value>,
    /// Its values that are not as its country writes them. They can stay.
    pub off_format: Vec<Kind>,
}

impl ExtendedAccount {
    pub fn new(account: Account, extended: Map<String, Value>) -> Self {
        let off = account.numbers().into_iter();
        let off = off.filter(|(kind, number)| number.is_off(*kind));
        Self {
            off_format: off.map(|(kind, _)| kind).collect(),
            account,
            extended,
        }
    }
}

impl Account {
    /// Its two numbers, with the country that tells how to write them.
    pub fn numbers(&self) -> [(Kind, Written<'_>); 2] {
        let country = self.country.as_deref();
        [
            (Kind::RegistrationNumber, &self.registration_number),
            (Kind::VatNumber, &self.vat_number),
        ]
        .map(|(kind, value)| {
            let value = value.as_deref();
            (kind, Written { value, country })
        })
    }
}

/// Editable fields, as sent by the client.
#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct AccountInput {
    pub name: String,
    pub status: Status,
    /// Two-letter ISO 3166 code, among those of the reference.
    pub country: Option<String>,
    pub registration_number: Option<String>,
    pub vat_number: Option<String>,
    pub website: Option<String>,
    /// Key of its industry.
    pub industry: Option<String>,
    pub parent_id: Option<Uuid>,
    pub assigned_user_id: Option<Uuid>,
    /// Values of the custom properties, by property key.
    #[serde(default)]
    pub extended: Map<String, Value>,
    /// Values of the specializations, by key then by property. Those that are not there stay
    /// as they are.
    #[serde(default)]
    pub specializations: Map<String, Value>,
}

impl AccountInput {
    /// Whether saving this input would leave the account's own fields as is.
    pub fn matches(&self, account: &Account) -> bool {
        self.name == account.name
            && self.status == account.status
            && self.country == account.country
            && self.registration_number == account.registration_number
            && self.vat_number == account.vat_number
            && self.website == account.website
            && self.industry == account.industry
            && self.parent_id == account.parent_id
            && self.assigned_user_id == account.assigned_user_id
    }

    pub fn validated(self) -> Result<Self> {
        Ok(Self {
            name: required("name", self.name)?,
            status: self.status,
            country: optional("country", self.country)?.map(|iso2| iso2.to_ascii_uppercase()),
            registration_number: optional("registration_number", self.registration_number)?,
            vat_number: optional("vat_number", self.vat_number)?,
            website: optional("website", self.website)?,
            industry: self.industry,
            parent_id: self.parent_id,
            assigned_user_id: self.assigned_user_id,
            extended: self.extended,
            specializations: self.specializations,
        })
    }
}

#[derive(Debug, Serialize, Deserialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct Address {
    pub id: Uuid,
    /// Key of an address type.
    pub kind: String,
    pub line1: String,
    pub line2: Option<String>,
    pub postal_code: Option<String>,
    pub city: String,
    pub country: String,
    /// The main one of the account, which has one at most.
    // The past ones from before this column do not have it.
    #[serde(default)]
    pub is_primary: bool,
    /// It is as a service found it.
    #[serde(default)]
    pub is_verified: bool,
    /// Where it is, if a service or someone said it.
    #[serde(default)]
    pub latitude: Option<f64>,
    #[serde(default)]
    pub longitude: Option<f64>,
    /// It was written otherwise since someone said where it is.
    #[serde(default)]
    pub is_position_outdated: bool,
}

/// An address with the values of its custom properties.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ExtendedAddress {
    #[serde(flatten)]
    pub address: Address,
    pub extended: Map<String, Value>,
    /// Its values that are not as its country writes them. They can stay.
    pub off_format: Vec<Kind>,
    /// What only some addresses have.
    pub specializations: Vec<Specialization>,
}

impl ExtendedAddress {
    pub fn new(
        address: Address,
        extended: Map<String, Value>,
        specializations: Vec<Specialization>,
    ) -> Self {
        let mut off_format = vec![Kind::PostalCode];
        off_format.retain(|kind| address.postal().is_off(*kind));
        Self {
            address,
            extended,
            off_format,
            specializations,
        }
    }
}

/// What a service or someone said of an address: whether it is as the service found it, and
/// where it is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Checked {
    pub is_verified: bool,
    /// The latitude, then the longitude.
    pub place: Option<(f64, f64)>,
    /// The place is that of what was written before.
    pub is_outdated: bool,
}

impl Address {
    fn checked(&self) -> Checked {
        Checked {
            is_verified: self.is_verified,
            place: self.latitude.zip(self.longitude),
            is_outdated: self.is_position_outdated,
        }
    }

    /// Whether it is written the same way: what it is for and its second line do not tell
    /// where it is.
    fn is_written_as(&self, input: &AddressInput, postal_code: Option<&str>) -> bool {
        self.line1 == input.line1
            && self.postal_code.as_deref() == postal_code
            && self.city == input.city
            && self.country == input.country
    }

    /// Its postal code, with the country that tells how to write it.
    pub fn postal(&self) -> Written<'_> {
        Written {
            value: self.postal_code.as_deref(),
            country: Some(&self.country),
        }
    }
}

#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct AddressInput {
    /// Key of an address type.
    pub kind: String,
    pub line1: String,
    pub line2: Option<String>,
    pub postal_code: Option<String>,
    pub city: String,
    /// Two-letter ISO 3166 code, among those of the reference.
    pub country: String,
    /// The one that was the main one no longer is.
    #[serde(default)]
    pub is_primary: bool,
    /// It is as a service found it. Without it, the address stays as it was, and is no longer
    /// verified once it is written otherwise.
    #[serde(default)]
    #[ts(optional)]
    pub is_verified: Option<bool>,
    /// Where it is, with `longitude`. Without them, it stays where it was. To take its place
    /// back, send `is_verified` or `is_position_outdated` too. Once it is written otherwise, it
    /// loses the place that a service found, and that someone gave is outdated.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub latitude: Option<f64>,
    #[serde(default)]
    #[ts(optional = nullable)]
    pub longitude: Option<f64>,
    /// Whether the place is still to be looked at. `false`: someone did.
    #[serde(default)]
    #[ts(optional)]
    pub is_position_outdated: Option<bool>,
    /// Values of the custom properties, by property key.
    #[serde(default)]
    pub extended: Map<String, Value>,
    /// Values of the specializations of its rows, by key then by property. Those that are not
    /// there stay as they are.
    #[serde(default)]
    pub specializations: Map<String, Value>,
}

impl AddressInput {
    /// What is known of it. `postal_code`: as it is written in the end. `before`: what it was.
    pub fn checked(&self, postal_code: Option<&str>, before: Option<&Address>) -> Checked {
        let same = before.is_none_or(|before| before.is_written_as(self, postal_code));
        let before = before.map(Address::checked).unwrap_or_default();
        let given = self.latitude.zip(self.longitude);
        // Whoever says nothing of it may know nothing of it.
        let is_told =
            given.is_some() || self.is_verified.is_some() || self.is_position_outdated.is_some();
        let place = if is_told { given } else { before.place };
        let moved = place != before.place;
        let is_verified = self.is_verified.unwrap_or(same && before.is_verified);
        if same || moved || place.is_none() {
            let was = !moved && before.is_outdated;
            return Checked {
                is_verified,
                place,
                is_outdated: place.is_some() && self.is_position_outdated.unwrap_or(was),
            };
        }
        // Written otherwise, where it was: whoever read it and sends it back with another street
        // has not checked it. What a service found can be found again, not what someone gave.
        match before.is_verified {
            true => Checked::default(),
            false => Checked {
                is_verified,
                place,
                is_outdated: !is_verified,
            },
        }
    }

    pub fn validated(self) -> Result<Self> {
        for (field, value, most) in [
            ("latitude", self.latitude, 90),
            ("longitude", self.longitude, 180),
        ] {
            if value.is_some_and(|value| value.abs() > f64::from(most)) {
                let (min, max) = (-i64::from(most), i64::from(most));
                return Err(Error::invalid(Common::OutOfRange { min, max }).on(field));
            }
        }
        match (self.latitude, self.longitude) {
            (Some(_), None) => return Err(Error::invalid(Common::Required).on("longitude")),
            (None, Some(_)) => return Err(Error::invalid(Common::Required).on("latitude")),
            _ => {}
        }
        Ok(Self {
            kind: self.kind,
            line1: required("line1", self.line1)?,
            line2: optional("line2", self.line2)?,
            postal_code: optional("postal_code", self.postal_code)?,
            city: required("city", self.city)?,
            country: required("country", self.country)?.to_ascii_uppercase(),
            is_primary: self.is_primary,
            is_verified: self.is_verified,
            latitude: self.latitude,
            longitude: self.longitude,
            is_position_outdated: self.is_position_outdated,
            extended: self.extended,
            specializations: self.specializations,
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_past_address_can_be_from_before_there_were_main_ones() {
        let past = json!({ "id": Uuid::nil(), "kind": "billing", "line1": "1 rue X", "line2": null,
                           "postal_code": null, "city": "Lyon", "country": "FR" });
        let address: Address = serde_json::from_value(past).unwrap();
        assert!(!address.is_primary);
        assert_eq!(address.checked(), Checked::default());
    }

    #[test]
    fn an_address_stays_verified_as_long_as_it_is_written_the_same_way() {
        let there = json!({ "kind": "billing", "line1": "12 Rue X", "line2": null,
                            "postal_code": "75001", "city": "Paris", "country": "FR" });
        let with = |changes: Value| {
            let mut all = there.clone();
            all.as_object_mut()
                .unwrap()
                .extend(changes.as_object().unwrap().clone());
            all
        };
        let found = json!({ "is_verified": true, "latitude": 48.86, "longitude": 2.33 });
        let mut before = with(found.clone());
        before["id"] = json!(Uuid::nil());
        let before: Address = serde_json::from_value(before).unwrap();
        let after = |changes: Value| {
            let input: AddressInput = serde_json::from_value(with(changes)).unwrap();
            input.checked(input.postal_code.as_deref(), Some(&before))
        };
        let there = Checked {
            is_verified: true,
            place: Some((48.86, 2.33)),
            is_outdated: false,
        };
        let none = Checked::default();
        // Whoever says nothing of it.
        assert_eq!(
            after(json!({ "line2": "Bât. B", "kind": "delivery" })),
            there
        );
        assert_eq!(after(json!({ "line1": "13 Rue X" })), none);
        assert_eq!(after(json!({ "city": "Lyon" })), none);
        // Whoever sends back what they read.
        let again = |key: &str, value: &str| {
            let mut all = found.clone();
            all[key] = json!(value);
            after(all)
        };
        assert_eq!(after(found.clone()), there);
        assert_eq!(again("line1", "13 Rue X"), none);
        // Another result of a service, and someone who withdraws it.
        let other = json!({ "line1": "13 Rue X", "is_verified": true, "latitude": 48.9,
                            "longitude": 2.33 });
        assert_eq!(after(other).place, Some((48.9, 2.33)));
        let without = json!({ "line1": "13 Rue X", "is_verified": true });
        assert!(after(without).is_verified);
        assert_eq!(
            after(json!({ "is_verified": false, "latitude": 1.0 })),
            none
        );
    }

    #[test]
    fn a_place_that_someone_gave_is_outdated_once_the_address_is_written_otherwise() {
        let whole = |changes: Value| {
            let mut all = json!({ "id": Uuid::nil(), "kind": "billing", "line1": "12 Rue X",
                                  "line2": null, "postal_code": null, "city": "Nantes",
                                  "country": "FR", "latitude": 47.2, "longitude": -1.5 });
            all.as_object_mut()
                .unwrap()
                .extend(changes.as_object().unwrap().clone());
            all
        };
        let after = |before: Value, changes: Value| {
            let before: Address = serde_json::from_value(whole(before)).unwrap();
            let mut input = whole(changes);
            input.as_object_mut().unwrap().remove("id");
            let input: AddressInput = serde_json::from_value(input).unwrap();
            let checked = input.checked(None, Some(&before));
            (checked.place, checked.is_outdated)
        };
        let (here, there) = (Some((47.2, -1.5)), Some((48.0, 2.0)));
        let unsaid = json!({ "latitude": null, "longitude": null });
        assert_eq!(after(json!({}), json!({})), (here, false));
        assert_eq!(after(json!({}), unsaid.clone()), (here, false));
        let moved = json!({ "city": "Rezé" });
        assert_eq!(after(json!({}), moved.clone()), (here, true));
        let mut silent = unsaid.clone();
        silent["city"] = json!("Rezé");
        assert_eq!(after(json!({}), silent), (here, true));
        // It stays so until someone says where it is, or that it is right.
        let outdated = json!({ "is_position_outdated": true });
        assert_eq!(after(outdated.clone(), json!({})), (here, true));
        let right = json!({ "is_position_outdated": false });
        assert_eq!(after(outdated.clone(), right), (here, false));
        let elsewhere = json!({ "city": "Rezé", "latitude": 48.0, "longitude": 2.0 });
        assert_eq!(after(outdated.clone(), elsewhere), (there, false));
        // Or takes it back.
        let mut none = unsaid;
        none["is_position_outdated"] = json!(false);
        assert_eq!(after(outdated, none), (None, false));
    }
}
