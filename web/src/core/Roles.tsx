import { useQuery } from "@tanstack/react-query";
import { type ReactNode, useRef, useState } from "react";
import { Navigate, useParams } from "react-router";
import { ApiError } from "../api/error.ts";
import type { Grant } from "../api/types/Grant.ts";
import type { Member } from "../api/types/Member.ts";
import type { MemberProfile } from "../api/types/MemberProfile.ts";
import type { Scope } from "../api/types/Scope.ts";
import type { Role } from "../api/types/Role.ts";
import { useAction } from "../api/useAction.ts";
import { t } from "../i18n/index.ts";
import { named } from "../i18n/names.ts";
import { problemOf } from "../i18n/messages.ts";
import { capital } from "../i18n/words.ts";
import {
  Button,
  Checkbox,
  Dialog,
  ErrorNote,
  LinkButton,
  LoadFailure,
  Loading,
  Opener,
  Select,
  TextInput,
  usePageTitle,
  useUnsavedChanges,
} from "../ui/controls.tsx";
import { Icon } from "../ui/Icon.tsx";
import { useMembers, useProfiles, useRefresh, useRoles } from "./queries.ts";
import { ACTIONS, summaryOf, usefulScopes, useRights, withPermission, withScope } from "./roles.ts";
import { SettingsLockNote, useSettingsLock } from "./SettingsLock.tsx";
import { roleName, useTenant } from "./tenant.ts";

interface Data {
  roles: Role[];
  grants: Grant[];
  members: Member[];
  profiles: MemberProfile[];
}

/** What people may do in the tenant. */
export function Roles() {
  return <WithRoles>{(data) => <List {...data} />}</WithRoles>;
}

export function NewRole() {
  return (
    <WithRoles>
      {({ roles, grants }) => (
        <Form
          grants={grants}
          // Easier than from nothing: most roles only take a few things away.
          initial={{
            name: "",
            permissions: roles.find((role) => role.is_default)!.permissions,
            scopes: {},
          }}
        />
      )}
    </WithRoles>
  );
}

export function RolePage() {
  const { id } = useParams();
  const { path } = useTenant();
  return (
    <WithRoles>
      {(data) => {
        const role = data.roles.find((one) => one.id === id);
        // Those of the CRM cannot be changed. Another may have been deleted.
        if (!role || role.is_admin || role.is_default) {
          return <Navigate to={path("reglages/roles")} replace />;
        }
        return <Form key={role.id} grants={data.grants} initial={role} existing={{ role, data }} />;
      }}
    </WithRoles>
  );
}

function WithRoles({ children }: { children: (data: Data) => ReactNode }) {
  usePageTitle(t.roles.title);
  const { tenant } = useTenant();
  // The frame of the settings says whom they are for.
  return tenant.is_admin ? <Loaded>{children}</Loaded> : null;
}

function Loaded({ children }: { children: (data: Data) => ReactNode }) {
  const { tenant, api } = useTenant();
  const roles = useRoles();
  const members = useMembers();
  const profiles = useProfiles();
  const grants = useQuery({
    queryKey: [tenant.id, "permissions"],
    queryFn: () => api<Grant[]>("GET", "/permissions"),
  });
  if (roles.data && members.data && profiles.data && grants.data) {
    return children({
      roles: roles.data,
      members: members.data,
      profiles: profiles.data,
      grants: grants.data,
    });
  }
  const failed = [roles, members, profiles, grants].filter(({ error }) => error);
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

const profilesWith = (role: Role, profiles: MemberProfile[]) =>
  profiles.filter((profile) => profile.role_id === role.id);

/** Through their profile. */
const peopleWith = (role: Role, { members, profiles }: Pick<Data, "members" | "profiles">) => {
  const given = profilesWith(role, profiles).map(({ id }) => id);
  return members.filter((member) => member.active && given.includes(member.profile_id)).length;
};

function List({ roles, members, profiles, grants }: Data) {
  const texts = t.roles;
  const { tenant, path } = useTenant();
  const rights = useRights(grants);
  const locked = useSettingsLock();
  return (
    <>
      <SettingsLockNote />
      <p className="muted">{texts.intro(tenant.name)}</p>
      <ul className="stack tight">
        {roles.map((role) => {
          const usual = role.is_admin
            ? t.members.administratorHelp
            : role.is_default && t.members.memberHelp;
          return (
            <li key={role.id} className="card row apart opens">
              <span className="identity">
                <span className="lines grow">
                  <strong>
                    {usual ? (
                      roleName(role)
                    ) : (
                      <Opener locked={locked} to={path(`reglages/roles/${role.id}`)}>
                        {roleName(role)}
                      </Opener>
                    )}
                  </strong>
                  <span className="muted">
                    {usual || summaryOf(role, rights)} · {texts.people(peopleWith(role, { members, profiles }))}
                  </span>
                </span>
              </span>
              {usual ? (
                <span className="muted">{texts.always}</span>
              ) : (
                <Icon name="right" />
              )}
            </li>
          );
        })}
      </ul>
      <div className="row">
        <LinkButton primary writes locked={locked} to={path("reglages/roles/nouveau")}>
          <Icon name="plus" /> {texts.create}
        </LinkButton>
      </div>
    </>
  );
}

type Draft = Pick<Role, "name" | "permissions" | "scopes">;

const written = ({ permissions, scopes }: Draft) =>
  Object.entries(usefulScopes(scopes, permissions))
    .map((entry) => entry.join())
    .toSorted()
    .join();

const same = (one: Draft, other: Draft) =>
  one.name === other.name &&
  one.permissions.toSorted().join() === other.permissions.toSorted().join() &&
  written(one) === written(other);

function Form({
  grants,
  initial,
  existing,
}: {
  grants: Grant[];
  initial: Draft;
  existing?: { role: Role; data: Data };
}) {
  const texts = t.roles;
  const { api, path } = useTenant();
  const refresh = useRefresh();
  const rights = useRights(grants);
  const [{ name, permissions, scopes }, setDraft] = useState<Draft>({
    name: initial.name,
    permissions: initial.permissions,
    scopes: initial.scopes,
  });
  const [deleting, setDeleting] = useState(false);
  const draft = { name, permissions, scopes: usefulScopes(scopes, permissions) };
  const toSave = useRef<HTMLFormElement>(null);
  const unsaved = useUnsavedChanges(!same(draft, initial), toSave);
  const locked = useSettingsLock();
  const role = existing?.role;
  const back = () => unsaved.leave(path("reglages/roles"), { replace: true });
  const save = useAction({
    mutationFn: (body: Draft) =>
      role ? api<Role>("PUT", `/roles/${role.id}`, body) : api<Role>("POST", "/roles", body),
    onSuccess: () => {
      unsaved.release();
      return refresh();
    },
    onError: refresh,
    onDone: back,
  });
  const problem = problemOf(save.error, "name");
  const people = role ? peopleWith(role, existing.data) : 0;
  const box = (permission: string) => ({
    checked: permissions.includes(permission),
    onChange: (given: boolean) =>
      setDraft({
        name,
        permissions: withPermission(permissions, { name: permission, given }, grants),
        scopes,
      }),
  });
  return (
    <section className="card stack edit">
      <h2>{role ? t.common.editing(role.name) : texts.create}</h2>
      <SettingsLockNote />
      <form
        ref={toSave}
        className="stack tight"
        onSubmit={(event) => {
          event.preventDefault();
          if (!locked && !save.isPending) save.mutate(draft);
        }}
      >
        <TextInput
          label={t.common.name}
          required
          autoComplete="off"
          placeholder={texts.example}
          value={name}
          onChange={(value) => setDraft({ name: value, permissions, scopes })}
          error={problem}
        />
        {people > 0 && <p className="muted">{texts.appliesTo(people)}</p>}
        <table className="rights">
          <thead>
            <tr>
              <th scope="col">{texts.allows}</th>
              {ACTIONS.map((action) => (
                <th key={action} scope="col">
                  {capital(texts[action])}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {rights.records.map((record) => (
              <tr key={record.grants.read}>
                <th scope="row">{record.name}</th>
                {ACTIONS.map((action) => {
                  const permission = record.grants[action];
                  return (
                    <td key={action}>
                      {permission && (
                        <Checkbox
                          {...box(permission)}
                          label={
                            <span className="visually-hidden">
                              {record.name + t.common.colon + texts[action]}
                            </span>
                          }
                        />
                      )}
                    </td>
                  );
                })}
              </tr>
            ))}
          </tbody>
        </table>
        {rights.records.some(({ grants }) => grants.read?.startsWith("m_")) && (
          <p className="muted">{texts.newObjects}</p>
        )}
        {rights.records.map(({ name: record, grants: { read }, scoped }) =>
          scoped && read && permissions.includes(read) ? (
            <Select
              key={read}
              label={record + t.common.colon + texts.seen}
              value={scopes[read] ?? ""}
              onChange={(scope) =>
                setDraft({
                  name,
                  permissions,
                  scopes: withScope(scopes, read, (scope || null) as Scope | null),
                })
              }
              options={[
                { value: "", label: texts.scopes.all },
                { value: "team", label: texts.scopes.team },
                { value: "own", label: texts.scopes.own },
              ]}
            />
          ) : null,
        )}
        {Object.keys(draft.scopes).length > 0 && <p className="muted">{texts.scopeHelp}</p>}
        {rights.others.map((other) => (
          <Checkbox
            key={other.name}
            label={other.label}
            help={other.help}
            {...box(other.name)}
          />
        ))}
        {!problem && <ErrorNote error={save.error} />}
        <div className="row apart">
          <div className="row">
            <Button type="submit" primary locked={locked} busy={save.isPending}>
              {role ? t.common.save : texts.submit}
            </Button>
            <LinkButton to={path("reglages/roles")}>{t.common.cancel}</LinkButton>
          </div>
          {role && (
            <Button locked={locked} onClick={() => setDeleting(true)}>
              {texts.askDeletion}
            </Button>
          )}
        </div>
      </form>
      {deleting && existing && (
        <Deletion
          {...existing}
          onClose={() => setDeleting(false)}
          onDeleted={unsaved.release}
          onDone={back}
        />
      )}
      {unsaved.dialog}
    </section>
  );
}

function Deletion({
  role,
  data: { roles, profiles },
  onClose,
  onDeleted,
  onDone,
}: {
  role: Role;
  data: Data;
  onClose: () => void;
  onDeleted: () => void;
  onDone: () => void;
}) {
  const texts = t.roles;
  const { api } = useTenant();
  const refresh = useRefresh();
  const others = roles.filter(({ id }) => id !== role.id);
  const [successor, setSuccessor] = useState(others.find((one) => one.is_default)?.id ?? "");
  const given = profilesWith(role, profiles).length;
  const remove = useAction({
    mutationFn: () => {
      const query = given ? `?successor=${successor}` : "";
      return api<void>("DELETE", `/roles/${role.id}${query}`);
    },
    onSuccess: () => {
      onDeleted();
      return refresh();
    },
    // A profile may have been given the role meanwhile: the question shows up.
    onError: refresh,
    onDone,
  });
  const { error } = remove;
  const reason = error instanceof ApiError ? error.reason : null;
  return (
    <Dialog title={t.common.deleting(role.name)} onClose={onClose}>
      {given ? (
        <Select
          label={texts.successor(given)}
          help={texts.changesAtOnce}
          value={successor}
          onChange={setSuccessor}
          options={others
            .toSorted((a, b) => Number(b.is_default) - Number(a.is_default))
            .map((one) => ({ value: one.id, label: roleName(one) }))}
        />
      ) : (
        <p>{texts.unused}</p>
      )}
      {reason?.reason === "setting_used" ? (
        <p role="alert" className="banner alert">
          {texts.used(reason.used_by.map(({ labels }) => t.arrange.quoted(named(labels))))}
        </p>
      ) : (
        <ErrorNote error={error} />
      )}
      <div className="row">
        <Button onClick={onClose}>{t.common.cancel}</Button>
        <Button danger primary busy={remove.isPending} onClick={() => remove.mutate()}>
          {texts.delete}
        </Button>
      </div>
    </Dialog>
  );
}
