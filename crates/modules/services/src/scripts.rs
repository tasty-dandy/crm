//! The scripts of a service, in JSLT: what goes in the address, what is sent, and what is
//! kept of the answer.

use crm_kernel::services::{ScriptTrouble, ServiceFailure, ServiceScript};
use crm_kernel::{Context, Db, Error, Reason as Common, Result};
use crm_scripts::{Big, Failure, Place};

use crate::Reason;
use crate::model::{Definition, Effect, Trouble};
use crate::way::Way;

pub fn field(script: ServiceScript) -> &'static str {
    match script {
        ServiceScript::Parameters => "definition.parameters",
        ServiceScript::Body => "definition.body",
        ServiceScript::Keep => "definition.keep",
    }
}

/// Refuses scripts that are badly written, or not there when the method expects something,
/// and works out what they read and give. One that the method has no use for goes.
pub async fn check(
    db: &Db,
    ctx: &Context,
    mut definition: Definition,
    way: &Way,
) -> Result<Definition> {
    if way.parameters.is_empty() {
        definition.parameters.clear();
    }
    if way.body().is_none() {
        definition.body.clear();
    }
    let has_to = [
        (
            ServiceScript::Parameters,
            way.parameters.iter().any(|one| one.required),
        ),
        (
            ServiceScript::Body,
            way.body().is_some_and(|body| body.required),
        ),
        (ServiceScript::Keep, definition.effect == Effect::Reads),
    ];
    definition.reads.clear();
    definition.gives.clear();
    for (script, required) in has_to {
        let text = match script {
            ServiceScript::Parameters => &definition.parameters,
            ServiceScript::Body => &definition.body,
            ServiceScript::Keep => &definition.keep,
        };
        if text.is_empty() {
            if required {
                return Err(Error::invalid(Common::Required).on(field(script)));
            }
            continue;
        }
        let scripts = db.scripts();
        let reads = match script {
            ServiceScript::Keep => scripts.reads(ctx.tenant_id(), text).await,
            _ => scripts.reads_records(ctx.tenant_id(), text).await,
        };
        let reads = reads.map_err(|failure| refusal(failure).on(field(script)))?;
        for object in reads.records {
            if !definition.reads.contains(&object) {
                definition.reads.push(object);
            }
        }
        if script == ServiceScript::Keep {
            definition.gives = reads.gives.unwrap_or_default();
        }
    }
    Ok(definition)
}

fn refusal(failure: Failure) -> Error {
    let (at, detail) = match failure {
        Failure::Invalid { at, detail } => (Some(at), Some(detail)),
        Failure::Script { at, detail } => (at, Some(detail)),
        Failure::Busy | Failure::Stopped => return Error::Unavailable,
        _ => (None, None),
    };
    Error::invalid(Reason::ServiceScriptWrong {
        line: at.map(|at| at.line),
        column: at.map(|at| at.column),
        detail,
    })
}

/// Why a script gave nothing. `None` when the CRM is the one that fails.
pub fn trouble(script: ServiceScript, failure: Failure) -> Option<Trouble> {
    let (why, at, detail): (_, Option<Place>, _) = match failure {
        Failure::Invalid { at, detail } => (ScriptTrouble::Script, Some(at), Some(detail)),
        Failure::Script { at, detail } => (ScriptTrouble::Script, at, Some(detail)),
        Failure::TooBig(Big::Script) => (ScriptTrouble::Script, None, None),
        Failure::Data { detail } => (ScriptTrouble::Data, None, Some(detail)),
        // In the words of whoever wrote the script.
        Failure::Refused(written) => (ScriptTrouble::Data, None, written.message),
        Failure::TooBig(Big::Data | Big::Result)
        | Failure::TooLong
        | Failure::TooMuchMemory
        | Failure::TooManyRecords { .. } => (ScriptTrouble::TooHeavy, None, None),
        Failure::Busy | Failure::Stopped => return None,
    };
    Some(Trouble {
        failure: ServiceFailure::ServiceScript {
            script,
            why,
            line: at.map(|at| at.line),
            column: at.map(|at| at.column),
        },
        detail,
    })
}
