import type { Environment } from "../api/types/Environment.ts";
import type { Environments } from "../api/types/Environments.ts";
import { t } from "../i18n/index.ts";
import { LinkButton } from "../ui/controls.tsx";
import { moment } from "../ui/format.ts";
import { isAhead, numberOf, pageOf, versionName } from "./environments.ts";
import { useTenant } from "./tenant.ts";

/** How long a success is told. */
const RECENT = 3_600_000;
const isRecent = (at: string) => Date.now() - Date.parse(at) < RECENT;

const updatePage = (copy: { id: string }) => `${pageOf(copy)}/production`;

/** Where the last update of the production is, or how it ended. */
export function UpdateNote({ all }: { all: Environments }) {
  const texts = t.environments;
  const { path, production } = useTenant();
  const { update } = all;
  if (production || !update) return null;
  const { step, failure, version, author, ended_at } = update;
  if (step) {
    return (
      <output className="choice">
        <span className="lines grow">
          <strong>{texts.putting(version)}</strong>
          <span className="muted">{texts.puttingSteps[step]}</span>
        </span>
        <span className="spinner" aria-hidden="true" />
      </output>
    );
  }
  if (failure) {
    const copy = all.environments.find(({ id }) => id === update.source_id);
    // Settled since.
    if (version <= numberOf(all.environments[0])) return null;
    return (
      <div className="card stack tight failed">
        <div className="lines" role="alert">
          <strong>{texts.putFailed(version)}</strong>
          <span>{texts.putFailures[failure]}</span>
          <span>{texts.nothingLost}</span>
        </div>
        {copy && isAhead(copy, all) && (
          <div className="row">
            <LinkButton writes to={path(updatePage(copy))}>
              {t.common.retry}
            </LinkButton>
          </div>
        )}
      </div>
    );
  }
  if (!ended_at || !isRecent(ended_at)) return null;
  return (
    <output className="banner good">
      <span>
        <strong>{texts.putDone(version)}</strong> {texts.putBy(author, moment(ended_at))}
      </span>
    </output>
  );
}

/** On the page of a copy: sends its settings to the production. */
export function ToProduction({ copy, all }: { copy: Environment; all: Environments }) {
  const texts = t.environments;
  const { path, production } = useTenant();
  const main = all.environments[0];
  if (production || !copy.version || !main?.version || !isAhead(copy, all)) return null;
  const { version } = copy;
  // Several versions may be missing: only the next one can be told in a word.
  const next = version.number === main.version.number + 1;
  return (
    <section className="card stack">
      <h2>{texts.toProduction}</h2>
      <p>
        {texts.willPass({
          from: main.version.number,
          to: version.number,
          name: versionName(version),
          changes: next ? version.changes : null,
        })}
      </p>
      <div className="row">
        <LinkButton
          primary
          writes
          locked={Boolean(all.update?.step)}
          to={path(updatePage(copy))}
        >
          {texts.passTo(version.number)}
        </LinkButton>
      </div>
    </section>
  );
}
