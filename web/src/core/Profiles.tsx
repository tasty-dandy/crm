import { type ReactNode, useState } from "react";
import { Navigate, useParams } from "react-router";
import type { Member } from "../api/types/Member.ts";
import type { MemberProfile } from "../api/types/MemberProfile.ts";
import type { PendingInvitation } from "../api/types/PendingInvitation.ts";
import type { ProfileInput } from "../api/types/ProfileInput.ts";
import type { Role } from "../api/types/Role.ts";
import type { Team } from "../api/types/Team.ts";
import { useAction } from "../api/useAction.ts";
import { t } from "../i18n/index.ts";
import { problemOf } from "../i18n/messages.ts";
import {
  Button,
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
import {
  useInvitations,
  useMembers,
  useProfiles,
  useRefresh,
  useRoles,
  useTeams,
} from "./queries.ts";
import { SettingsLockNote, useSettingsLock } from "./SettingsLock.tsx";
import { profileName, roleName, useTenant } from "./tenant.ts";

interface Data {
  profiles: MemberProfile[];
  roles: Role[];
  teams: Team[];
  members: Member[];
  invitations: PendingInvitation[];
}

/** What members get in one go: a role, and maybe a team. */
export function Profiles() {
  return <WithProfiles>{(data) => <List {...data} />}</WithProfiles>;
}

export function NewProfile() {
  return (
    <WithProfiles>
      {({ roles, teams }) => (
        <Form
          roles={roles}
          teams={teams}
          initial={{
            name: "",
            role_id: roles.find((role) => role.is_default)?.id ?? "",
            team_id: null,
          }}
        />
      )}
    </WithProfiles>
  );
}

export function ProfilePage() {
  const { id } = useParams();
  const { path } = useTenant();
  return (
    <WithProfiles>
      {(data) => {
        const profile = data.profiles.find((one) => one.id === id);
        // Those of the CRM cannot be changed. Another may have been deleted.
        if (!profile || profile.builtin) return <Navigate to={path("reglages/profils")} replace />;
        return (
          <Form
            key={profile.id}
            roles={data.roles}
            teams={data.teams}
            initial={{ name: profile.name, role_id: profile.role_id, team_id: profile.team_id }}
            existing={{ profile, data }}
          />
        );
      }}
    </WithProfiles>
  );
}

function WithProfiles({ children }: { children: (data: Data) => ReactNode }) {
  usePageTitle(t.profiles.title);
  const { tenant } = useTenant();
  // The frame of the settings says whom they are for.
  return tenant.is_admin ? <Loaded>{children}</Loaded> : null;
}

function Loaded({ children }: { children: (data: Data) => ReactNode }) {
  const profiles = useProfiles();
  const roles = useRoles();
  const teams = useTeams();
  const members = useMembers();
  const invitations = useInvitations();
  if (profiles.data && roles.data && teams.data && members.data && invitations.data) {
    return children({
      profiles: profiles.data,
      roles: roles.data,
      teams: teams.data,
      members: members.data,
      invitations: invitations.data,
    });
  }
  const failed = [profiles, roles, teams, members, invitations].filter(({ error }) => error);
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

const peopleWith = (profile: MemberProfile, members: Member[]) =>
  members.filter((member) => member.active && member.profile_id === profile.id).length;

function List({ profiles, roles, teams, members }: Data) {
  const texts = t.profiles;
  const { tenant, path } = useTenant();
  const locked = useSettingsLock();
  const given = (profile: MemberProfile) => {
    if (profile.builtin === "admin") return t.members.administratorHelp;
    if (profile.builtin === "default") return t.members.memberHelp;
    const role = roles.find(({ id }) => id === profile.role_id);
    const team = teams.find(({ id }) => id === profile.team_id);
    return [
      role && texts.role + t.common.colon + roleName(role),
      team && texts.team + t.common.colon + team.name,
    ]
      .filter(Boolean)
      .join(" · ");
  };
  return (
    <>
      <SettingsLockNote />
      <p className="muted">{texts.intro(tenant.name)}</p>
      <ul className="stack tight">
        {profiles.map((profile) => (
          <li key={profile.id} className="card row apart opens">
            <span className="identity">
              <span className="lines grow">
                <strong>
                  {profile.builtin ? (
                    profileName(profile)
                  ) : (
                    <Opener locked={locked} to={path(`reglages/profils/${profile.id}`)}>
                      {profile.name}
                    </Opener>
                  )}
                </strong>
                <span className="muted">
                  {given(profile)} · {t.roles.people(peopleWith(profile, members))}
                </span>
              </span>
            </span>
            {profile.builtin ? (
              <span className="muted">{t.roles.always}</span>
            ) : (
              <Icon name="right" />
            )}
          </li>
        ))}
      </ul>
      <div className="row">
        <LinkButton primary writes locked={locked} to={path("reglages/profils/nouveau")}>
          <Icon name="plus" /> {texts.create}
        </LinkButton>
      </div>
    </>
  );
}

function Form({
  roles,
  teams,
  initial,
  existing,
}: {
  roles: Role[];
  teams: Team[];
  initial: ProfileInput;
  existing?: { profile: MemberProfile; data: Data };
}) {
  const texts = t.profiles;
  const { api, path } = useTenant();
  const refresh = useRefresh();
  // What it was when the form opened.
  const [before] = useState(initial);
  const [draft, setDraft] = useState(initial);
  const [deleting, setDeleting] = useState(false);
  const unsaved = useUnsavedChanges(
    draft.name !== before.name ||
      draft.role_id !== before.role_id ||
      draft.team_id !== before.team_id,
  );
  const locked = useSettingsLock();
  const profile = existing?.profile;
  const back = () => unsaved.leave(path("reglages/profils"), { replace: true });
  const save = useAction({
    mutationFn: (body: ProfileInput) =>
      profile
        ? api<MemberProfile>("PUT", `/profiles/${profile.id}`, body)
        : api<MemberProfile>("POST", "/profiles", body),
    onSuccess: () => {
      unsaved.release();
      return refresh();
    },
    onError: refresh,
    onDone: back,
  });
  const problem = problemOf(save.error, "name");
  const people = profile ? peopleWith(profile, existing.data.members) : 0;
  return (
    <section className="card stack edit">
      <h2>{profile ? t.common.editing(profile.name) : texts.create}</h2>
      <SettingsLockNote />
      <form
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
          value={draft.name}
          onChange={(name) => setDraft({ ...draft, name })}
          error={problem}
        />
        <Select
          label={texts.role}
          help={texts.roleHelp}
          value={draft.role_id}
          onChange={(role_id) => setDraft({ ...draft, role_id })}
          options={roles.map((role) => ({ value: role.id, label: roleName(role) }))}
        />
        <Select
          label={texts.team}
          help={texts.teamHelp}
          error={problemOf(save.error, "team_id")}
          value={draft.team_id ?? ""}
          onChange={(team_id) => setDraft({ ...draft, team_id: team_id || null })}
          options={[
            { value: "", label: texts.noTeam },
            ...teams.map((team) => ({ value: team.id, label: team.name })),
          ]}
        />
        {people > 0 && <p className="muted">{texts.appliesTo(people)}</p>}
        {!problem && !problemOf(save.error, "team_id") && <ErrorNote error={save.error} />}
        <div className="row apart">
          <div className="row">
            <Button type="submit" primary locked={locked} busy={save.isPending}>
              {profile ? t.common.save : texts.submit}
            </Button>
            <LinkButton to={path("reglages/profils")}>{t.common.cancel}</LinkButton>
          </div>
          {profile && (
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
  profile,
  data: { profiles, members, invitations },
  onClose,
  onDeleted,
  onDone,
}: {
  profile: MemberProfile;
  data: Data;
  onClose: () => void;
  onDeleted: () => void;
  onDone: () => void;
}) {
  const texts = t.profiles;
  const { api } = useTenant();
  const refresh = useRefresh();
  const first = ({ builtin }: MemberProfile) => Number(builtin === "default");
  const others = profiles
    .filter(({ id }) => id !== profile.id)
    .toSorted((a, b) => first(b) - first(a));
  const [successor, setSuccessor] = useState(others[0]?.id ?? "");
  const people = peopleWith(profile, members);
  // Invited with it, or gone with it.
  const absent =
    invitations.some((invitation) => invitation.profile_id === profile.id) ||
    members.some((member) => !member.active && member.profile_id === profile.id);
  const remove = useAction({
    mutationFn: () => {
      const query = people || absent ? `?successor=${successor}` : "";
      return api<void>("DELETE", `/profiles/${profile.id}${query}`);
    },
    onSuccess: () => {
      onDeleted();
      return refresh();
    },
    // Someone may have been given the profile meanwhile: the question shows up.
    onError: refresh,
    onDone,
  });
  return (
    <Dialog title={t.common.deleting(profile.name)} onClose={onClose}>
      {people || absent ? (
        <Select
          label={people ? texts.successor(people) : texts.successorOfOthers}
          help={
            people && absent ? `${texts.changesAtOnce} ${texts.othersToo}` : texts.changesAtOnce
          }
          value={successor}
          onChange={setSuccessor}
          options={others.map((one) => ({ value: one.id, label: profileName(one) }))}
        />
      ) : (
        <p>{texts.unused}</p>
      )}
      <ErrorNote error={remove.error} />
      <div className="row">
        <Button onClick={onClose}>{t.common.cancel}</Button>
        <Button primary busy={remove.isPending} onClick={() => remove.mutate()}>
          {texts.delete}
        </Button>
      </div>
    </Dialog>
  );
}
