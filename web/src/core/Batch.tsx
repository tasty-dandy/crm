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
import { useTenant } from "./tenant.ts";

const BATCH = "/environments/batch";

/** Starts changing the settings of this copy. */
export function useOpenBatch(onSuccess?: () => void) {
  const { tenant, perform } = useTenant();
  const refresh = useRefreshAccess();
  return useAction({
    mutationFn: async () => {
      // Without it, someone else has started meanwhile: the screen only has to know.
      if (tenant.change_settings) await perform(tenant.change_settings, "POST", BATCH);
    },
    ...(onSuccess && { onSuccess }),
    onSettled: refresh,
  });
}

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

/** In a copy: changes its settings, then tries them. */
export function Batch() {
  const { tenant } = useTenant();
  const [made, setMade] = useState<NewVersion | null>(null);
  return tenant.records_locked ? (
    <Opened onEnd={setMade} />
  ) : (
    <Closed made={made} onStart={() => setMade(null)} />
  );
}

function Closed({ made, onStart }: { made: NewVersion | null; onStart: () => void }) {
  const texts = t.environments;
  const { tenant } = useTenant();
  const open = useOpenBatch(onStart);
  return (
    <section className="card stack">
      <h2>{made ? texts.tryThem : texts.changeSettings}</h2>
      {made && (
        <output className="banner good">
          <span>
            <strong>
              {made.number === null ? texts.nothingChanged : texts.versionMade(made.number)}
            </strong>
          </span>
        </output>
      )}
      <p className="muted">{made ? texts.tryThemHelp : texts.changeSettingsHelp}</p>
      <ErrorNote error={open.error} />
      <div className="row">
        <Button primary={!made} writes busy={open.isPending} onClick={() => open.mutate()}>
          {made || !tenant.change_settings ? texts.changeMore : ownName(tenant.change_settings.names)}
        </Button>
      </div>
    </section>
  );
}

function Opened({ onEnd }: { onEnd: (made: NewVersion | null) => void }) {
  const texts = t.environments;
  const { tenant, api } = useTenant();
  const refresh = useRefreshAccess();
  const [ending, setEnding] = useState<"close" | "abandon" | null>(null);
  const changes = useSettingsChanges();
  const stop = useAction({
    mutationFn: () => api("DELETE", BATCH),
    onSuccess: () => onEnd(null),
    onSettled: refresh,
  });
  const found = changes.data?.changes;
  const opening = changes.data?.opening;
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
      {!ending && <ErrorNote error={stop.error} />}
      <div className="row">
        {found?.length === 0 ? (
          <Button busy={stop.isPending} onClick={() => stop.mutate()}>
            {texts.stopChanging}
          </Button>
        ) : (
          <>
            <Button primary writes idle={!found} onClick={() => setEnding("close")}>
              {texts.doneChanging}
            </Button>
            {/* They may be the changes of someone else. */}
            {tenant.is_admin && (
              <Button onClick={() => setEnding("abandon")}>{texts.abandon}</Button>
            )}
          </>
        )}
      </div>
      {ending === "close" && <Close onEnd={onEnd} onClose={() => setEnding(null)} />}
      {ending === "abandon" && (
        <Dialog title={texts.abandonTitle} onClose={() => setEnding(null)}>
          <p>{texts.abandonHelp}</p>
          <ErrorNote error={stop.error} />
          <div className="row">
            <Button onClick={() => setEnding(null)}>{t.common.cancel}</Button>
            <Button primary busy={stop.isPending} onClick={() => stop.mutate()}>
              {texts.abandonAll}
            </Button>
          </div>
        </Dialog>
      )}
    </section>
  );
}

/** What changed since someone started to change the settings of this copy. */
function useSettingsChanges() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "settings-changes"],
    queryFn: () => api<SettingsChanges | null>("GET", BATCH),
  });
}

/** Ends the changes from any page. `onEnd`: `null` when there was none. */
export function EndBatch({
  onEnd,
  onClose,
}: {
  onEnd: (made: NewVersion | null) => void;
  onClose: () => void;
}) {
  const texts = t.environments;
  const { api } = useTenant();
  const refresh = useRefreshAccess();
  const unsaved = useAnyUnsaved();
  const { data, error, refetch, isFetching } = useSettingsChanges();
  const [read, setRead] = useState(false);
  if (!read && data && !isFetching) setRead(true);
  const stop = useAction({
    mutationFn: () => api("DELETE", BATCH),
    onSuccess: () => onEnd(null),
    onSettled: refresh,
  });
  // They would be lost: the page can only be read once this is over.
  if (unsaved) {
    return (
      <Dialog title={texts.doneChanging} onClose={onClose}>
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
  if (!data || (isFetching && !read)) {
    return (
      <Dialog title={texts.doneChanging} onClose={onClose}>
        {error && !isFetching ? (
          <LoadFailure error={error} retry={() => void refetch()} />
        ) : (
          <Loading />
        )}
      </Dialog>
    );
  }
  if (data.changes.length > 0) return <Close onEnd={onEnd} onClose={onClose} />;
  return (
    <Dialog title={texts.doneChanging} onClose={onClose}>
      <p>{texts.noChangeYet}</p>
      <ErrorNote error={stop.error} />
      <div className="row">
        <Button onClick={onClose}>{t.common.cancel}</Button>
        <Button primary busy={stop.isPending} onClick={() => stop.mutate()}>
          {texts.stopChanging}
        </Button>
      </div>
    </Dialog>
  );
}

function Close({ onEnd, onClose }: { onEnd: (made: NewVersion) => void; onClose: () => void }) {
  const texts = t.environments;
  const { api } = useTenant();
  const refresh = useRefreshAccess();
  const [name, setName] = useState("");
  const close = useAction({
    mutationFn: (name: string) => api<NewVersion>("POST", `${BATCH}/close`, { name }),
    onSuccess: onEnd,
    onSettled: refresh,
  });
  const problem = problemOf(close.error, "name");
  return (
    <Dialog title={texts.doneChanging} onClose={onClose}>
      <form
        className="stack"
        onSubmit={(event) => {
          event.preventDefault();
          if (!close.isPending) close.mutate(name);
        }}
      >
        <TextInput
          label={texts.versionLabel}
          placeholder={texts.versionExample}
          help={texts.versionHelp}
          required
          autoComplete="off"
          value={name}
          onChange={setName}
          error={problem}
        />
        {!problem && <ErrorNote error={close.error} />}
        <div className="row">
          <Button onClick={onClose}>{t.common.cancel}</Button>
          <Button type="submit" primary busy={close.isPending}>
            {texts.makeVersion}
          </Button>
        </div>
      </form>
    </Dialog>
  );
}
