import type { Environment } from "../api/types/Environment.ts";
import type { Environments } from "../api/types/Environments.ts";
import { useAction } from "../api/useAction.ts";
import { t } from "../i18n/index.ts";
import { Button, ErrorNote, LinkButton } from "../ui/controls.tsx";
import { moment } from "../ui/format.ts";
import { GoBack } from "./Backups.tsx";
import { isAhead, numberOf, pageOf, versionName } from "./environments.ts";
import { useRefreshAccess } from "./queries.ts";
import { useTenant } from "./tenant.ts";

/** How long a success is told. */
const RECENT = 3_600_000;
const isRecent = (at: string) => Date.now() - Date.parse(at) < RECENT;

const updatePage = (copy: { id: string }) => `${pageOf(copy)}/production`;

/** Where the last update is, or how it ended: that of the production, or of the copy where one is. */
export function UpdateNote({ all }: { all: Environments }) {
  const texts = t.environments;
  const { tenant, path, production } = useTenant();
  const { update } = all;
  if (!update) return null;
  const words = production ? texts.inCopy : texts;
  const target = production
    ? all.environments.find(({ id }) => id === tenant.id)
    : all.environments[0];
  const { step, failure, author, ended_at, restored_id, restored_at } = update;
  // Only a backup may have none, and its date is told instead.
  const version = update.version ?? 0;
  const whileGoingBack = { waiting: null, backup: texts.savingBefore, apply: texts.restoring };
  const backup = restored_at && texts.backupOf(moment(restored_at));
  if (step) {
    return (
      <output className="choice">
        <span className="lines grow">
          <strong>{backup ? texts.goingBack : words.putting(version)}</strong>
          {backup && <span>{backup}</span>}
          <span className="muted">
            {(backup && whileGoingBack[step]) || texts.puttingSteps[step]}
          </span>
        </span>
        <span className="spinner" aria-hidden="true" />
      </output>
    );
  }
  if (failure) {
    const copy = all.environments.find(({ id }) => id === update.source_id);
    // Settled since.
    if (backup ? !ended_at || !isRecent(ended_at) : version <= numberOf(target)) return null;
    return (
      <div className="card stack tight failed">
        <div className="lines" role="alert">
          <strong>{backup ? texts.goBackFailed : words.putFailed(version)}</strong>
          {backup && <span>{backup}</span>}
          <span>{texts.putFailures[failure]}</span>
          <span>{texts.nothingLost}</span>
        </div>
        {restored_id && (
          <div className="row">
            <GoBack id={restored_id} label={t.common.retry} />
          </div>
        )}
        {!production && copy && isAhead(copy, all) && (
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
        <strong>{backup ? texts.wentBack : words.putDone(version)}</strong>{" "}
        {backup && `${backup} · `}
        {texts.putBy(author, moment(ended_at))}
      </span>
    </output>
  );
}

/** Whether other copies went further. */
export const isBehind = (copy: Environment, { versions }: Environments) =>
  !copy.batch && (versions[0]?.number ?? 0) > numberOf(copy);

/** In a copy that others left behind: takes what they made, to go on from there. */
export function CatchUp({ copy, all }: { copy: Environment; all: Environments }) {
  const texts = t.environments;
  const { api } = useTenant();
  const refresh = useRefreshAccess();
  const take = useAction({
    mutationFn: () => api<Environments>("POST", "/environments/version"),
    onSettled: refresh,
  });
  const [last] = all.versions;
  if (!last || all.update?.step) return null;
  return (
    <section className="card stack">
      <h2>{texts.behind}</h2>
      <p>{texts.behindBy({ from: numberOf(copy), to: last.number, name: versionName(last) })}</p>
      <p className="muted">{texts.behindHelp}</p>
      <ErrorNote error={take.error} />
      <div className="row">
        <Button primary writes busy={take.isPending} onClick={() => take.mutate()}>
          {texts.takeLast(last.number)}
        </Button>
      </div>
    </section>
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
