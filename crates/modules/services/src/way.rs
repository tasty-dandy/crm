//! What a service asks of its site, as its contract says it now. The address, the verb, the
//! place of the key and the way to write what is sent all come from there.

use std::sync::Arc;

use axum::http::HeaderName;
use crm_kernel::services::{Caller, Url};
use crm_kernel::{Error, Result};
use crm_openapi::reading::{self, File};
use crm_openapi::{Access, KeyPlace, Operation, ParameterPlace, Source, Writing, calls};
use serde::Serialize;
use uuid::Uuid;

use crate::Reason;

/// Headers that a service cannot have: the CRM writes them, or they would change where the
/// request goes or how long it is.
const RESERVED: [&str; 12] = [
    "accept-encoding",
    "authorization",
    "connection",
    "content-length",
    "content-type",
    "cookie",
    "expect",
    "host",
    "te",
    "trailer",
    "transfer-encoding",
    "upgrade",
];

/// Everything of a method that tells where a request goes. Its words for people are not
/// here: they change nothing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Way {
    /// `https://api.example.com/v2`
    pub site: String,
    pub verb: String,
    /// `/messages/{id}`
    pub path: String,
    pub parameters: Vec<Parameter>,
    pub body: Option<Body>,
    pub access: Option<Access>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Parameter {
    pub place: ParameterPlace,
    pub name: String,
    pub required: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Body {
    pub writing: Writing,
    pub media: String,
    pub required: bool,
}

/// The way of a service, with its contract ready to be compared.
pub struct Opening {
    pub way: Way,
    pub sources: Arc<Vec<Source>>,
    /// Its contract, if a program added it or changed where it leads: a person approves its
    /// sites first.
    pub by_program: Option<Uuid>,
}

/// `None` if the contract does not have this method any more.
pub async fn open(site: String, files: Vec<File>, method: String) -> Result<Option<Opening>> {
    let read = tokio::task::spawn_blocking(move || opened(&site, &files, &method)).await;
    read.map_err(|error| Error::Internal(error.to_string()))?
}

fn opened(site: &str, files: &[File], method: &str) -> Result<Option<Opening>> {
    let sources = reading::sources_of(files)?;
    let way = of(site, &sources, method)?;
    Ok(way.map(|way| Opening {
        way,
        sources: Arc::new(sources),
        by_program: None,
    }))
}

/// `site`: the one that was chosen for the contract.
pub fn of(site: &str, sources: &[Source], method: &str) -> Result<Option<Way>> {
    let told = calls::one(sources, method)
        .map_err(|stop| Error::Internal(format!("a contract that was read before: {stop:?}")))?;
    Ok(told.methods.first().map(|method| Way::new(site, method)))
}

impl Way {
    fn new(site: &str, method: &Operation) -> Self {
        let parameters = method.parameters.iter().map(|one| Parameter {
            place: one.place,
            name: one.name.clone(),
            required: one.required,
        });
        Self {
            site: method.site.clone().unwrap_or_else(|| site.to_owned()),
            verb: method.verb.clone(),
            path: method.path.clone(),
            parameters: parameters.filter(Parameter::is_ours).collect(),
            body: method.body.as_ref().map(|body| Body {
                writing: body.writing,
                media: body.media.clone(),
                required: body.required,
            }),
            access: method.access.clone(),
        }
    }

    /// What its key is given for: `https://api.example.com`.
    pub fn origin(&self) -> String {
        let url = Url::parse(&self.site);
        url.map(|url| url.origin().ascii_serialization())
            .unwrap_or_default()
    }

    /// The one that is written, if the CRM knows how.
    pub fn body(&self) -> Option<&Body> {
        let body = self.body.as_ref();
        body.filter(|body| body.writing != Writing::Other)
    }

    /// Where its key goes, if it takes one that the CRM knows how to give.
    pub fn key_place(&self) -> Option<&KeyPlace> {
        let place = self.access.as_ref().map(|access| &access.place);
        place.filter(|place| !matches!(place, KeyPlace::Unknown { .. }))
    }

    /// Nothing is answered without one.
    pub fn needs_key(&self) -> bool {
        self.access.as_ref().is_some_and(|access| !access.optional)
    }

    /// Refuses a method that the CRM cannot call. Its name is looked up: to call without
    /// any transaction open.
    pub async fn check(&self, caller: &Caller) -> Result<()> {
        let refused = |reason| Err(Error::invalid(reason).on("definition.method"));
        if let Some(body) = &self.body
            && body.required
            && self.body().is_none()
        {
            let media = body.media.clone();
            return refused(Reason::BodyNotWritten { media });
        }
        if let Some(Access {
            place: KeyPlace::Unknown { name },
            optional: false,
        }) = &self.access
        {
            return refused(Reason::AccessNotKnown { name: name.clone() });
        }
        let Ok(url) = Url::parse(&self.site) else {
            return refused(Reason::AddressNotPublic);
        };
        if !caller.allows(&url) || !caller.is_public(&url).await {
            return refused(Reason::AddressNotPublic);
        }
        Ok(())
    }
}

impl Parameter {
    /// Not one that the CRM writes itself.
    fn is_ours(&self) -> bool {
        if self.place != ParameterPlace::Header {
            return true;
        }
        HeaderName::from_bytes(self.name.as_bytes()).is_ok_and(|header| {
            let known = header.as_str();
            !RESERVED.contains(&known) && !known.starts_with("proxy-")
        })
    }
}
