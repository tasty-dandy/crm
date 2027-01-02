import { useQuery } from "@tanstack/react-query";
import { type ReactNode, useState } from "react";
import { Link } from "react-router";
import type { NewVersion } from "../api/types/NewVersion.ts";
import type { SettingAction } from "../api/types/SettingAction.ts";
import type { SettingChange } from "../api/types/SettingChange.ts";
import type { SettingsChanges } from "../api/types/SettingsChanges.ts";
import { useAction } from "../api/useAction.ts";
import { t } from "../i18n/index.ts";
import { problemOf } from "../i18n/messages.ts";
import { ownName, titleText } from "../i18n/names.ts";
import { capital } from "../i18n/words.ts";
import { arrow } from "../modules/records/changes.ts";
import { valueText } from "../modules/schemas/values.ts";
import {
  Button,
  Dialog,
  ErrorNote,
  LoadFailure,
  Loading,
  TextInput,
  useAnyUnsaved,
} from "../ui/controls.tsx";
import { started } from "./environments.ts";
import { lookOf, placeOfSetting, titleIn, told } from "./events.ts";
import { type ScreenModule, useTellingModules } from "./module.ts";
import { useRefreshAccess } from "./queries.ts";
import { SettingsLockNote } from "./SettingsLock.tsx";
import { useTenant } from "./tenant.ts";
import { WayBack } from "./WayBack.tsx";

const BATCH = "/environments/batch";

const CHIPS: Record<SettingAction, string> = {
  added: "customer",
  changed: "prospect",
  removed: "stop",
  reordered: "inactive",
};

/** What the settings were, and what they are, in plain words. */
export function SettingChanges<Change extends SettingChange>({
  changes,
  opens = false,
  below,
}: {
  changes: Change[];
  /** They are those of the tenant on the screen: each one leads to what changed. */
  opens?: boolean;
  /** What to add to one of them. */
  below?: (change: Change) => ReactNode;
}) {
  const modules = useTellingModules(changes);
  return (
    <ul className="versions">
      {changes.map((change, index) => (
        // Two of them can look the same.
        // oxlint-disable-next-line react/no-array-index-key
        <Line key={index} change={change} modules={modules} opens={opens}>
          {below?.(change)}
        </Line>
      ))}
    </ul>
  );
}

function Line({
  change,
  modules,
  opens,
  children,
}: {
  change: SettingChange;
  modules: ScreenModule[];
  opens: boolean;
  children: ReactNode;
}) {
  const { path } = useTenant();
  const texts = t.environments;
  const { action, object, names, title, old_title, owner, fields } = change;
  const look = lookOf(object, modules);
  const name = title && titleIn(look, title);
  const details: string[] = [];
  if (owner && look.owner) details.push(look.owner(owner));
  if (old_title) details.push(texts.oldName(titleText(old_title)));
  for (const field of fields) {
    if (action === "changed") {
      // Its name is told above.
      if (old_title && ["name", "labels"].includes(field.key)) continue;
      const { label, before, after } = told(
        field,
        look,
        [],
        (one, value) => valueText(one, value, []),
        change,
      );
      const text = before === after ? t.journal.hidden : arrow(before, after);
      details.push(`${label}${t.common.colon}${text}`);
    } else {
      // Only what has words of its own: the type of a property, and its list.
      const value = action === "added" ? field.after : field.before;
      const text = value === null ? undefined : look.value?.(field.key, value, change);
      const list = action === "added" ? field.after_title : field.before_title;
      // Not what its name already tells.
      if (text === name) continue;
      if (text) details.push(text);
      // The one that a value or a property is chosen from, or that a preset is for.
      else if (["list", "profile_id"].includes(field.key) && list) details.push(titleText(list));
    }
  }
  const to = opens ? placeOfSetting(look, change) : undefined;
  const what = ownName(names) + (name ? t.common.colon + name : "");
  return (
    <li className="stack tight">
      <div className="row apart">
      <span className="lines grow">
        <strong>
          {to ? (
            <Link className="link" to={path(to)}>
              {what}
            </Link>
          ) : (
            what
          )}
        </strong>
        {details.length > 0 && <span className="muted">{details.join(" · ")}</span>}
      </span>
      <span className={`chip ${CHIPS[action]}`}>{texts.actions[action]}</span>
      </div>
      {children}
    </li>
  );
}

/** In a copy: what changed in its settings since its version, and what to do with it. */
export function Batch() {
  const { tenant } = useTenant();
  const [made, setMade] = useState<number | null>(null);
  const texts = t.environments;
  if (tenant.changing_settings) return <Changing onSave={setMade} />;
  return (
    <section className="card stack">
      <h2>{texts.ofCopy}</h2>
      {made !== null && (
        <output className="banner good">
          <span>
            <strong>{texts.versionMade(made)}</strong>
          </span>
        </output>
      )}
      {tenant.copy && <p>{capital(texts.changesSince(0, tenant.copy.version))}.</p>}
      {tenant.settings_locked ? (
        <SettingsLockNote />
      ) : (
        <p className="muted">{texts.changingHelp}</p>
      )}
    </section>
  );
}

function Changing({ onSave }: { onSave: (number: number | null) => void }) {
  const texts = t.environments;
  const { tenant, api } = useTenant();
  const refresh = useRefreshAccess();
  const [ending, setEnding] = useState<"save" | "back" | null>(null);
  const changes = useSettingsChanges();
  const stop = useAction({
    mutationFn: () => api("DELETE", BATCH),
    onSettled: refresh,
  });
  const found = changes.data?.changes;
  const opening = changes.data?.opening;
  const save = tenant.copy?.save;
  return (
    <section className="card stack">
      <h2>{texts.changing}</h2>
      <p className="muted">
        {opening && `${started(opening)} `}
        {texts.changingHelp}
      </p>
      {!found ? (
        changes.error ? (
          <LoadFailure error={changes.error} retry={() => void changes.refetch()} />
        ) : (
          <Loading />
        )
      ) : found.length === 0 ? (
        <p>{texts.noChangeYet}</p>
      ) : (
        <SettingChanges changes={found} opens />
      )}
      <ErrorNote error={stop.error} />
      <div className="row">
        {found?.length === 0 ? (
          // A program said that it starts, and nobody changed anything since.
          <Button busy={stop.isPending} onClick={() => stop.mutate()}>
            {texts.stopChanging}
          </Button>
        ) : (
          <>
            {save && (
              <Button primary writes idle={!found} onClick={() => setEnding("save")}>
                {ownName(save.names)}…
              </Button>
            )}
            {/* They may be the changes of someone else. */}
            {tenant.is_admin && changes.data && (
              <Button onClick={() => setEnding("back")}>
                {texts.backTo(changes.data.since.number)}
              </Button>
            )}
          </>
        )}
      </div>
      {ending === "save" && (
        <SaveVersion
          onSave={(number) => {
            onSave(number);
            setEnding(null);
          }}
          onClose={() => setEnding(null)}
        />
      )}
      {ending === "back" && changes.data && (
        <WayBack
          number={changes.data.since.number}
          onBack={() => onSave(null)}
          onClose={() => setEnding(null)}
        />
      )}
    </section>
  );
}

/** What changed since the version of this copy. `null` if nothing did. */
function useSettingsChanges() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "settings-changes"],
    queryFn: () => api<SettingsChanges | null>("GET", BATCH),
  });
}

/** Makes a version of what changed, from any page. `onSave`: its number, if there is one. */
export function SaveVersion({
  onSave,
  onClose,
}: {
  onSave: (number: number | null) => void;
  onClose: () => void;
}) {
  const texts = t.environments;
  const { tenant, perform } = useTenant();
  const refresh = useRefreshAccess();
  const unsaved = useAnyUnsaved();
  // Kept while the version is being made: nothing is left to save then.
  const [action] = useState(tenant.copy?.save);
  const title = action ? ownName(action.names) : texts.seeChanges;
  const { data, error, refetch, isFetching } = useSettingsChanges();
  const [read, setRead] = useState(false);
  if (!read && data !== undefined && !isFetching) setRead(true);
  const [name, setName] = useState("");
  const save = useAction({
    mutationFn: async (name: string) =>
      action ? perform<NewVersion>(action, "POST", `${BATCH}/close`, { name }) : null,
    onSuccess: (made) => onSave(made?.number ?? null),
    onSettled: refresh,
  });
  // They would be lost: the page can only be read once this is over.
  if (unsaved) {
    return (
      <Dialog title={title} onClose={onClose}>
        <p>{texts.saveBefore}</p>
        <div className="row">
          <Button primary onClick={onClose}>
            {t.common.keepTyping}
          </Button>
        </div>
      </Dialog>
    );
  }
  // What was known may be older than the last change. Once it is read, what someone types
  // and what the server refuses stay on the screen.
  if (data === undefined || (isFetching && !read)) {
    return (
      <Dialog title={title} onClose={onClose}>
        {error && !isFetching ? (
          <LoadFailure error={error} retry={() => void refetch()} />
        ) : (
          <Loading />
        )}
      </Dialog>
    );
  }
  // Someone else undid them, or made the version.
  if (!data || data.changes.length === 0) {
    return (
      <Dialog title={title} onClose={onClose}>
        <p>{texts.noChangeYet}</p>
        <div className="row">
          <Button onClick={onClose}>{t.common.close}</Button>
        </div>
      </Dialog>
    );
  }
  const problem = problemOf(save.error, "name");
  const next = data.since.number + 1;
  return (
    <Dialog title={title} onClose={onClose}>
      <SettingChanges changes={data.changes} />
      <form
        className="stack"
        onSubmit={(event) => {
          event.preventDefault();
          if (!save.isPending) save.mutate(name);
        }}
      >
        <TextInput
          label={texts.versionLabel}
          placeholder={texts.versionExample}
          help={texts.versionHelp(next)}
          required
          autoComplete="off"
          value={name}
          onChange={setName}
          error={problem}
        />
        {!problem && <ErrorNote error={save.error} />}
        <div className="row">
          <Button onClick={onClose}>{t.common.cancel}</Button>
          <Button type="submit" primary busy={save.isPending}>
            {texts.makeVersion(next)}
          </Button>
        </div>
      </form>
    </Dialog>
  );
}
