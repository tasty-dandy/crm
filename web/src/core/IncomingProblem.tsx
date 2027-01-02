/** Why a message is in error, or would be: in the journal, and where someone tries one. */
import { useContext } from "react";
import { Link } from "react-router";
import type { IncomingError } from "../api/types/IncomingError.ts";
import type { IncomingFault } from "../api/types/IncomingFault.ts";
import type { StepWarnings } from "../api/types/StepWarnings.ts";
import type { Title } from "../api/types/Title.ts";
import { t } from "../i18n/index.ts";
import { named, ownName, titleText } from "../i18n/names.ts";
import { useStructure } from "../modules/schemas/objects/queries.ts";
import { useSchemas } from "../modules/schemas/queries.ts";
import { faultsOf } from "../modules/webhooks/reception.ts";
import { list } from "../ui/format.ts";
import { lookOf } from "./events.ts";
import { identifierProblem, type StepError, stepProblem, warningText } from "./incoming.ts";
import { Modules } from "./module.ts";
import { useTenant } from "./tenant.ts";

/** In a list: some errors say several things. `stuckOn`: the archived record, when its name is known. */
export function IncomingProblem({ error, stuckOn = null }: { error: IncomingError; stuckOn?: Title | null }) {
  const { path } = useTenant();
  const { errors } = t.journal;
  const unidentified = identifierProblem(error);
  return (
    <>
      {error.reason === "method_missing" && <li>{errors.method_missing}</li>}
      {error.reason === "method_unknown" && <li>{errors.method_unknown(error.method)}</li>}
      {error.reason === "not_exposed" && <li>{errors.not_exposed(error.method)}</li>}
      {error.reason === "service_gone" && <li>{errors.service_gone}</li>}
      {error.reason === "expired" && <li>{errors.expired}</li>}
      {error.reason === "unchecked" && <li>{errors.unchecked}</li>}
      {unidentified && <li>{unidentified}</li>}
      {error.reason === "step" && <StepProblem error={error} stuckOn={stuckOn} />}
      {error.reason === "identifier_taken" && (
        <li>
          <Link to={path(`reglages/evenements/${error.event_id}`)}>{t.journal.identifiedFirst}</Link>
        </li>
      )}
      {error.reason === "off_contract" && <Faults faults={error.faults} />}
      {error.reason === "version_unknown" && <li>{errors.version_unknown(error.version)}</li>}
      {error.reason === "version_removed" && <li>{errors.version_removed(error.version)}</li>}
      {error.reason === "version_unsure" && <li>{errors.version_unsure}</li>}
      {error.reason === "off_versions" &&
        error.versions.map(({ version, has_method, faults }) => (
          <li key={version}>
            {errors.off_version(version)}
            <ul>
              {has_method ? <Faults faults={faults} /> : <li>{errors.method_unknown(error.method)}</li>}
            </ul>
          </li>
        ))}
    </>
  );
}

/** What is not as a contract says. */
function Faults({ faults }: { faults: IncomingFault[] }) {
  const { errors } = t.journal;
  const { missing, type, unknown, value } = faultsOf(faults);
  return (
    <>
      {missing.length > 0 && <li>{errors.missing(list(missing))}</li>}
      {type.length > 0 && <li>{errors.type(list(type))}</li>}
      {unknown.length > 0 && <li>{errors.unknown(list(unknown))}</li>}
      {value.length > 0 && <li>{errors.value(list(value))}</li>}
    </>
  );
}

/** What its scripts say of a message without stopping it, in a list too. */
export function IncomingWarnings({ warnings: { told, more, similar } }: { warnings: StepWarnings }) {
  const { path } = useTenant();
  const modules = useContext(Modules);
  const tables = useStructure().data?.tables;
  const nameOf = (target: string) => {
    const table = tables?.find((one) => one.target === target);
    return table ? ownName(table.names) : null;
  };
  return (
    <>
      {told.map((warning, index) => (
        <li key={index}>{warningText(warning, nameOf(warning.table))}</li>
      ))}
      {more > 0 && <li>{t.journal.moreWarnings(more)}</li>}
      {similar?.map(({ step, table, row, object, records }) => (
        <li key={records.join()}>
          {t.journal.stepAt(step, nameOf(table), row) + t.journal.alike}
          {records.map((id) => {
            const to = lookOf(object, modules).path?.(id);
            return (
              to && (
                <div key={id}>
                  <Link to={path(to)}>{t.journal.seeAlike}</Link>
                </div>
              )
            );
          })}
        </li>
      ))}
    </>
  );
}

/** The step of its transaction that failed, with the names of today. */
function StepProblem({ error, stuckOn }: { error: StepError; stuckOn: Title | null }) {
  const { path } = useTenant();
  const modules = useContext(Modules);
  const structure = useStructure().data;
  const schema = (useSchemas().data ?? []).find(({ target }) => target === error.table);
  const table = structure?.tables.find(({ target }) => target === error.table);
  const { failure } = error;
  const names = {
    table: table ? ownName(table.names) : null,
    field: (key: string) => {
      const own = schema?.fields.find((one) => one.key === key);
      return own ? named(own.labels) : key === "name" ? t.common.name : key;
    },
    record: stuckOn && titleText(stuckOn),
  };
  const to = failure.why === "archived" && lookOf(failure.object, modules).path?.(failure.id);
  return (
    <>
      <li>{stepProblem(error, names)}</li>
      {to && (
        <li>
          <Link to={path(to)}>{t.journal.stuckOn}</Link>
        </li>
      )}
    </>
  );
}
