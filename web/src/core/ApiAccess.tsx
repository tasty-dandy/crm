import { type ReactNode, useRef, useState } from "react";
import { Navigate, Outlet, useParams, useSearchParams } from "react-router";
import type { AccessProfile } from "../api/types/AccessProfile.ts";
import type { AccessProfileInput } from "../api/types/AccessProfileInput.ts";
import type { Grant } from "../api/types/Grant.ts";
import { useAction } from "../api/useAction.ts";
import { t } from "../i18n/index.ts";
import { problemOf } from "../i18n/messages.ts";
import { READ_FOR_REPORTS } from "../modules/feed/exposure.ts";
import {
  Button,
  Checkbox,
  Dialog,
  ErrorNote,
  LinkButton,
  LoadFailure,
  Loading,
  LockNote,
  Opener,
  Select,
  TextInput,
  usePageTitle,
  useUnsavedChanges,
} from "../ui/controls.tsx";
import { list } from "../ui/format.ts";
import { Icon } from "../ui/Icon.tsx";
import { IconTile } from "../ui/tiles.tsx";
import { API_ACCESS_PAGE, NEW_KEY_PAGE, opensApiAccess } from "./apiAccess.ts";
import { Connections } from "./Connections.tsx";
import { useAccessProfiles, useGrants, useRefresh } from "./queries.ts";
import { RightsTable } from "./RightsTable.tsx";
import { labelsOf, rightsAmong, summaryOf, useRights, withPermission } from "./roles.ts";
import { useTenant } from "./tenant.ts";

/**
 * What a person lets applications and agents do for them, in this tenant. Nobody else
 * sees it, and it does not depend on the settings: it changes even while they are locked.
 */
export function ApiAccess() {
  usePageTitle(t.access.title);
  const { tenant, can } = useTenant();
  return (
    <div className="stack">
      <div className="page-title">
        <IconTile icon="key" color="purple" size="large" />
        <h1>{t.access.title}</h1>
      </div>
      {opensApiAccess(can) ? (
        <Outlet />
      ) : tenant.has_connections ? (
        // They still see what works for them, and can cut it off.
        <Connections />
      ) : (
        <LockNote title={t.failures.forbidden}>
          {t.common.askAccess(t.access.toOpen, tenant.name)}
        </LockNote>
      )}
    </div>
  );
}

interface Data {
  profiles: AccessProfile[];
  /** What the person may do now. */
  available: string[];
  grants: Grant[];
}

export function AccessProfiles() {
  return (
    <>
      <Loaded>{(data) => <List {...data} />}</Loaded>
      <Connections />
    </>
  );
}

export function NewAccessProfile() {
  const [search] = useSearchParams();
  return (
    <Loaded>
      {({ available, grants }) => (
        // It is easier to take away than to add.
        <Form
          available={available}
          grants={grants}
          initial={{ name: "", permissions: available }}
          then={search.has("cle") ? NEW_KEY_PAGE : API_ACCESS_PAGE}
        />
      )}
    </Loaded>
  );
}

export function AccessProfilePage() {
  const { id } = useParams();
  const { path } = useTenant();
  return (
    <Loaded>
      {({ profiles, ...rights }) => {
        const profile = profiles.find((one) => one.id === id);
        // Deleted elsewhere, or that of someone else.
        if (!profile) return <Navigate to={path(API_ACCESS_PAGE)} replace />;
        return <Form key={profile.id} {...rights} initial={profile} profile={profile} then={API_ACCESS_PAGE} />;
      }}
    </Loaded>
  );
}

/** Once what makes them is known. */
export function Loaded({ children }: { children: (data: Data) => ReactNode }) {
  const access = useAccessProfiles();
  const grants = useGrants();
  if (access.data && grants.data) return children({ ...access.data, grants: grants.data });
  const failed = [access, grants].filter(({ error }) => error);
  if (!failed.length) return <Loading />;
  return (
    <LoadFailure
      error={failed[0]!.error}
      retry={() => {
        for (const query of failed) void query.refetch();
      }}
    />
  );
}

/** What a profile has that the person may no longer do. */
const lostFrom = (permissions: string[], available: string[]) =>
  permissions.filter((name) => !available.includes(name));

function List({ profiles, available, grants }: Data) {
  const texts = t.access;
  const { tenant, path } = useTenant();
  const rights = useRights(grants);
  const create = (
    <LinkButton primary writes to={path(`${API_ACCESS_PAGE}/nouveau`)}>
      <Icon name="plus" /> {texts.create}
    </LinkButton>
  );
  if (!profiles.length) {
    return (
      <div className="card centered">
        <h2>{texts.empty}</h2>
        <p className="muted">{texts.emptyHelp}</p>
        {create}
      </div>
    );
  }
  return (
    <>
      <p className="muted">{texts.intro(tenant.name)}</p>
      <h2>{texts.mine}</h2>
      <ul className="stack tight">
        {profiles.map(({ id, name, permissions, used_by }) => {
          const lost = labelsOf(lostFrom(permissions, available), rights);
          const left = permissions.filter((one) => available.includes(one));
          return (
            <li key={id} className="card row apart opens">
              <span className="identity">
                <span className="lines grow">
                  <strong>
                    <Opener to={path(`${API_ACCESS_PAGE}/${id}`)}>{name}</Opener>
                  </strong>
                  <span className="muted">{summaryOf({ permissions: left, scopes: {} }, rights)}</span>
                  <span className="muted">
                    {used_by.length ? texts.usedBy(quotedList(used_by)) : texts.notUsed}
                  </span>
                  {lost.length > 0 && <span>{texts.lost(lost.length, quotedList(lost))}</span>}
                </span>
              </span>
              <Icon name="right" />
            </li>
          );
        })}
      </ul>
      <div className="row">{create}</div>
    </>
  );
}

const quotedList = (labels: string[]) => list(labels.map(t.arrange.quoted));

const same = (one: AccessProfileInput, other: AccessProfileInput) =>
  one.name === other.name &&
  one.permissions.toSorted().join() === other.permissions.toSorted().join();

function Form({
  available,
  grants,
  initial,
  profile,
  then,
}: Omit<Data, "profiles"> & {
  initial: AccessProfileInput;
  profile?: AccessProfile;
  /** Where to go once it is saved. */
  then: string;
}) {
  const texts = t.access;
  const { api, path } = useTenant();
  const refresh = useRefresh();
  // What it was when the form opened.
  const [before] = useState<AccessProfileInput>({
    name: initial.name,
    permissions: initial.permissions,
  });
  const [{ name, permissions }, setDraft] = useState(before);
  const [deleting, setDeleting] = useState(false);
  const toSave = useRef<HTMLFormElement>(null);
  const unsaved = useUnsavedChanges(!same({ name, permissions }, before), toSave);
  const back = () => unsaved.leave(path(then), { replace: true });
  const save = useAction({
    mutationFn: (body: AccessProfileInput) =>
      profile
        ? api<AccessProfile>("PUT", `/access-profiles/${profile.id}`, body)
        : api<AccessProfile>("POST", "/access-profiles", body),
    onSuccess: () => {
      unsaved.release();
      return refresh();
    },
    onError: refresh,
    onDone: back,
  });
  return (
    <section className="card stack edit">
      <h2>{profile ? t.common.editing(profile.name) : texts.create}</h2>
      <form
        ref={toSave}
        className="stack tight"
        onSubmit={(event) => {
          event.preventDefault();
          if (!save.isPending) save.mutate({ name, permissions });
        }}
      >
        {profile && profile.used_by.length > 0 && (
          <p className="banner warm">
            {texts.inUse(profile.used_by.length, list(profile.used_by))}
          </p>
        )}
        <ProfileFields
          available={available}
          grants={grants}
          before={before.permissions}
          gained={profile?.gained ?? []}
          draft={{ name, permissions }}
          onChange={setDraft}
          error={save.error}
        />
        {profile &&
          profile.too_long.length > 0 &&
          permissions.includes(READ_FOR_REPORTS) &&
          !before.permissions.includes(READ_FOR_REPORTS) && (
            <output className="banner warm"><span>
              {t.feed.longKeys(profile.too_long.length, list(profile.too_long))}
            </span></output>
          )}
        <div className="row apart">
          <div className="row">
            <Button type="submit" primary writes busy={save.isPending}>
              {profile ? t.common.save : texts.submit}
            </Button>
            <LinkButton to={path(then)}>{t.common.cancel}</LinkButton>
          </div>
          {profile && <Button onClick={() => setDeleting(true)}>{texts.askDeletion}</Button>}
        </div>
      </form>
      {deleting && profile && (
        <Deletion
          profile={profile}
          onClose={() => setDeleting(false)}
          onDeleted={unsaved.release}
          onDone={back}
        />
      )}
      {unsaved.dialog}
    </section>
  );
}

/** Its name and what it allows, out of the rights of the person. */
export function ProfileFields({
  available,
  grants,
  before = [],
  gained: added = [],
  draft: { name, permissions },
  onChange,
  error,
}: Omit<Data, "profiles"> & {
  /** What it allowed when the form opened. */
  before?: string[];
  gained?: string[];
  draft: AccessProfileInput;
  onChange: (draft: AccessProfileInput) => void;
  error: unknown;
}) {
  const texts = t.access;
  const problem = problemOf(error, "name");
  // What was lost can be taken out, and put back as long as nothing is saved.
  const choices = [...new Set([...available, ...before, ...permissions])];
  const all = useRights(grants);
  const rights = rightsAmong(all, choices);
  const lost = labelsOf(lostFrom(permissions, available), all);
  const gained = labelsOf(added, all);
  const box = (permission: string) => ({
    checked: permissions.includes(permission),
    onChange: (given: boolean) =>
      onChange({
        name,
        permissions: withPermission(permissions, { name: permission, given }, grants),
      }),
  });
  const isMissing = rights.records.some((record) =>
    Object.values(record.grants).some((one) => !choices.includes(one)),
  );
  return (
    <>
      <TextInput
        label={t.common.name}
        required
        autoComplete="off"
        placeholder={texts.example}
        value={name}
        onChange={(value) => onChange({ name: value, permissions })}
        error={problem}
      />
      <p className="muted">{choices.length ? texts.choose : texts.noRight}</p>
      {rights.records.length > 0 && (
        <RightsTable
          heading={t.roles.allows}
          records={rights.records}
          box={(permission) => (choices.includes(permission) ? box(permission) : null)}
          missing={texts.notYours}
        />
      )}
      {isMissing && <p className="muted">{texts.missing}</p>}
      {rights.others.map((other) => (
        <Checkbox key={other.name} label={other.label} {...box(other.name)} />
      ))}
      {lost.length > 0 && (
        <p className="banner warm">{texts.lost(lost.length, quotedList(lost))}</p>
      )}
      {gained.length > 0 && (
        <p className="banner plain">{texts.gained(gained.length, quotedList(gained))}</p>
      )}
      {!problem && <ErrorNote error={error} />}
    </>
  );
}

function Deletion({
  profile,
  onClose,
  onDeleted,
  onDone,
}: {
  profile: AccessProfile;
  onClose: () => void;
  onDeleted: () => void;
  onDone: () => void;
}) {
  const texts = t.access;
  const { api } = useTenant();
  const refresh = useRefresh();
  const known = useAccessProfiles().data?.profiles ?? [];
  // It may be used since the page opened.
  const used = (known.find(({ id }) => id === profile.id) ?? profile).used_by.length;
  const others = known.filter(({ id }) => id !== profile.id);
  const [chosen, setChosen] = useState("");
  const successor = others.find(({ id }) => id === chosen)?.id ?? others[0]?.id ?? "";
  const stuck = used > 0 && !others.length;
  const remove = useAction({
    mutationFn: () => {
      const query = used ? `?successor=${successor}` : "";
      return api<void>("DELETE", `/access-profiles/${profile.id}${query}`);
    },
    onSuccess: () => {
      onDeleted();
      return refresh();
    },
    onError: refresh,
    onDone,
  });
  return (
    <Dialog title={t.common.deleting(profile.name)} onClose={onClose}>
      {stuck ? (
        <p>{t.reasons.last_access_profile}</p>
      ) : used ? (
        <Select
          label={texts.successor(used)}
          value={successor}
          onChange={setChosen}
          options={others.map(({ id, name }) => ({ value: id, label: name }))}
        />
      ) : (
        <p>{texts.unused}</p>
      )}
      {!stuck && <ErrorNote error={remove.error} />}
      <div className="row">
        <Button onClick={onClose}>{stuck ? t.common.close : t.common.cancel}</Button>
        {!stuck && (
          <Button danger primary busy={remove.isPending} onClick={() => remove.mutate()}>
            {texts.delete}
          </Button>
        )}
      </div>
    </Dialog>
  );
}
