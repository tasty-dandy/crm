import type { GuardDetail } from "../../api/types/GuardDetail.ts";
import { SettingsLockNote, useSettingsLock } from "../../core/SettingsLock.tsx";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { textOf } from "../../i18n/messages.ts";
import {
  LinkButton,
  LoadFailure,
  Loading,
  LockNote,
  Opener,
  usePageTitle,
} from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { IconTile } from "../../ui/tiles.tsx";
import { type Known, sentence } from "./definition.ts";
import { useGuards, useKnown } from "./queries.ts";

/** Whether the guards can only be read, by this person or for now. */
export function useGuardLock() {
  const { tenant } = useTenant();
  const locked = useSettingsLock();
  return !tenant.is_admin || locked;
}

/** Tells why. */
export function GuardLockNote() {
  const { tenant } = useTenant();
  if (tenant.is_admin) return <SettingsLockNote />;
  return (
    <LockNote title={t.common.readOnly}>
      {t.common.askAccess(t.guards.toEdit, tenant.name)}
    </LockNote>
  );
}

/** Those of the company, by type of record. */
export function GuardList() {
  const texts = t.guards;
  usePageTitle(texts.title);
  const { path } = useTenant();
  const guards = useGuards();
  const known = useKnown();
  const locked = useGuardLock();
  const title = (
    <div className="row apart">
      <div className="page-title">
        <IconTile icon="check" color="teal" size="large" />
        <h1>{texts.title}</h1>
      </div>
      <LinkButton primary writes locked={locked} to={path("guards/nouveau")}>
        <Icon name="plus" /> {texts.create}
      </LinkButton>
    </div>
  );
  const failed = guards.error ?? known.error;
  if (!guards.data || !known.data) {
    return (
      <div className="stack">
        {title}
        {failed ? (
          <LoadFailure
            error={failed}
            retry={() => {
              void guards.refetch();
              known.refetch();
            }}
          />
        ) : (
          <Loading />
        )}
      </div>
    );
  }
  const all = guards.data;
  const shown = known.data;
  return (
    <div className="stack">
      <GuardLockNote />
      {title}
      <p className="muted">{texts.intro}</p>
      {all.length === 0 && (
        <div className="card centered">
          <h2>{texts.none}</h2>
          <p className="muted">{texts.noneHelp}</p>
        </div>
      )}
      {shown.types.map((type) => {
        const ours = all
          .filter(({ object }) => object === type.object)
          .toSorted((a, b) => named(a.labels).localeCompare(named(b.labels)));
        if (ours.length === 0) return null;
        return (
          <section key={type.object} className="stack tight">
            <h2>{named(type.many)}</h2>
            <ul className="stack tight">
              {ours.map((guard) => (
                <Line key={guard.id} guard={guard} known={shown} />
              ))}
            </ul>
          </section>
        );
      })}
    </div>
  );
}

function Line({ guard, known }: { guard: GuardDetail; known: Known }) {
  const { path } = useTenant();
  const { id, labels, object, definition, used_by, problem } = guard;
  return (
    <li className="card row apart opens">
      <span className="lines grow">
        <strong>
          <Opener to={path(`guards/${id}`)}>{named(labels)}</Opener>
        </strong>
        <span className="muted">{sentence(known, object, definition)}</span>
        {problem && <span className="error">{textOf(problem) ?? t.common.unexpected}</span>}
      </span>
      <span className="muted">{t.guards.uses(used_by.length)}</span>
      <Icon name="right" />
    </li>
  );
}
