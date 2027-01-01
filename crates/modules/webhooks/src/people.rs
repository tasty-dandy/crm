//! Someone is anonymised: what the messages received say of them goes, as it would at the
//! date of these messages. What is about people is marked in each version of the contract of
//! a service. What the version that a message follows does not describe goes too: nobody can
//! tell what it is.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::sync::Arc;

use crm_kernel::events::{Personal, message_sent};
use crm_kernel::people::{self, Person};
use crm_kernel::{Error, Result, TenantTx};
use crm_openapi::reading;
use uuid::Uuid;

use crate::Contract;
use crate::retention::{look, own_of};
use crate::store::{self, Marks};

/// A service, as it describes today the messages of a version of its contract.
struct Described {
    contract: Arc<Contract>,
    marks: Marks,
    /// The fields of its messages that say which method and which version they are.
    own: Vec<String>,
}

pub async fn forget(tx: &mut TenantTx, person: &Person) -> Result<()> {
    let mut services: HashMap<(Uuid, Option<String>), Option<Described>> = HashMap::new();
    for message in people::messages(tx, person).await? {
        let version = message.contract_version.clone();
        let service = match services.entry((message.service_id, version)) {
            Entry::Occupied(known) => known.into_mut(),
            Entry::Vacant(new) => {
                let (service, version) = new.key();
                let found = described(tx, *service, version.as_deref()).await?;
                new.insert(found)
            }
        };
        let personal = match (service, message.method) {
            (Some(service), Some(method)) => {
                let text = message_sent(tx, message.id).await?;
                let (contract, marks) = (service.contract.clone(), service.marks.clone());
                let found = look(contract, method, marks, service.own.clone(), text).await?;
                found.unwrap_or_default()
            }
            _ => Personal::whole(),
        };
        people::empty_message(tx, person, message.id, personal).await?;
    }
    Ok(())
}

/// `None` if nobody can tell any more what its messages say.
async fn described(
    tx: &mut TenantTx,
    id: Uuid,
    version: Option<&str>,
) -> Result<Option<Described>> {
    let service = match store::service(tx, id).await {
        Err(Error::NotFound) => return Ok(None),
        found => found?,
    };
    // One that is no longer taken still tells what its messages say, as long as it is kept.
    let mut versions = service.versions.iter();
    let Some(version) = versions.find(|one| Some(one.name.as_str()) == version) else {
        return Ok(None);
    };
    let files = store::contract(tx, version.contract_id).await?.files.0;
    let Ok((_, contract)) = reading::again::<Contract>(files).await else {
        return Ok(None);
    };
    Ok(Some(Described {
        contract: Arc::new(contract),
        marks: version.personal.0.clone(),
        own: own_of(&service),
    }))
}
