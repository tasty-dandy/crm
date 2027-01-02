import { type ReactNode, useRef, useState } from "react";
import { Navigate, useParams } from "react-router";
import type { Member } from "../api/types/Member.ts";
import type { MemberProfile } from "../api/types/MemberProfile.ts";
import type { PendingInvitation } from "../api/types/PendingInvitation.ts";
import type { PresetDetail } from "../api/types/PresetDetail.ts";
import type { PresetObject } from "../api/types/PresetObject.ts";
import type { ProfileInput } from "../api/types/ProfileInput.ts";
import type { Role } from "../api/types/Role.ts";
import type { Team } from "../api/types/Team.ts";
import { useAction } from "../api/useAction.ts";
import { t } from "../i18n/index.ts";
import { problemOf } from "../i18n/messages.ts";
import { givenTo, ProfilePresets, sameGiven } from "../modules/presets/ProfilePresets.tsx";
import { usePresetObjects, usePresets } from "../modules/presets/queries.ts";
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
  presets: PresetDetail[];
  /** What presets can be for. */
  objects: PresetObject[];
}

/** What members get in one go: a role, maybe a team, and presets. */
export function Profiles() {
  return <WithProfiles>{(data) => <List {...data} />}</WithProfiles>;
}

export function NewProfile() {
  return (
    <WithProfiles>
      {(data) => (
        <Form
          data={data}
          initial={{
            name: "",
            role_id: data.roles.find((role) => role.is_default)?.id ?? "",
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
        // It may have been deleted.
        if (!profile) return <Navigate to={path("reglages/profils")} replace />;
        return (
          <Form
            key={profile.id}
            data={data}
            initial={{ name: profile.name, role_id: profile.role_id, team_id: profile.team_id }}
            profile={profile}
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
  const presets = usePresets();
  const objects = usePresetObjects();
  if (
    profiles.data &&
    roles.data &&
    teams.data &&
    members.data &&
    invitations.data &&
    presets.data &&
    objects.data
  ) {
    return children({
      profiles: profiles.data,
      roles: roles.data,
      teams: teams.data,
      members: members.data,
      invitations: invitations.data,
      presets: presets.data,
      objects: objects.data,
    });
  }
  const all = [profiles, roles, teams, members, invitations, presets, objects];
  const failed = all.filter(({ error }) => error);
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
                  <Opener locked={locked} to={path(`reglages/profils/${profile.id}`)}>
                    {profileName(profile)}
                  </Opener>
                </strong>
                <span className="muted">
                  {given(profile)} · {t.roles.people(peopleWith(profile, members))}
                </span>
              </span>
            </span>
            <span className="row">
              {profile.builtin && <span className="muted">{t.roles.always}</span>}
              <Icon name="right" />
            </span>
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
  data,
  initial,
  profile,
}: {
  data: Data;
  initial: ProfileInput;
  /** `undefined` for a new one. */
  profile?: MemberProfile;
}) {
  const { roles, teams, presets, objects } = data;
  const texts = t.profiles;
  const { api, path } = useTenant();
  const refresh = useRefresh();
  // What it was when the form opened.
  const [before] = useState(initial);
  const [draft, setDraft] = useState(initial);
  const [givenBefore] = useState(() => (profile ? givenTo(presets, profile.id) : []));
  const [chosen, setGiven] = useState(givenBefore);
  // Someone may have deleted one since.
  const given = chosen.filter(({ preset_id }) => presets.some(({ id }) => id === preset_id));
  const [deleting, setDeleting] = useState(false);
  // Made by a first try, whose presets were refused.
  const made = useRef(profile?.id);
  const toSave = useRef<HTMLFormElement>(null);
  const unsaved = useUnsavedChanges(
    draft.name !== before.name ||
      draft.role_id !== before.role_id ||
      draft.team_id !== before.team_id ||
      !sameGiven(given, givenBefore),
    toSave,
  );
  const locked = useSettingsLock();
  const back = () => unsaved.leave(path("reglages/profils"), { replace: true });
  const save = useAction({
    mutationFn: async (body: ProfileInput) => {
      // Only the presets of those of the CRM change.
      if (!profile?.builtin) {
        const saved = made.current
          ? await api<MemberProfile>("PUT", `/profiles/${made.current}`, body)
          : await api<MemberProfile>("POST", "/profiles", body);
        made.current = saved.id;
      }
      if (!sameGiven(given, givenBefore)) {
        await api<void>("PUT", `/presets/profiles/${made.current}`, given);
      }
    },
    onSuccess: () => {
      unsaved.release();
      return refresh();
    },
    onError: refresh,
    onDone: back,
  });
  const problem = problemOf(save.error, "name");
  const people = profile ? peopleWith(profile, data.members) : 0;
  return (
    <section className="card stack edit">
      <h2>{profile ? t.common.editing(profileName(profile)) : texts.create}</h2>
      <SettingsLockNote />
      <form
        ref={toSave}
        className="stack tight"
        onSubmit={(event) => {
          event.preventDefault();
          if (!locked && !save.isPending) save.mutate(draft);
        }}
      >
        {profile?.builtin ? (
          <p className="muted">
            {profile.builtin === "admin" ? t.members.administratorHelp : t.members.memberHelp}{" "}
            {texts.onlyPresets}
          </p>
        ) : (
          <>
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
          </>
        )}
        <ProfilePresets
          presets={presets}
          objects={objects}
          given={given}
          onChange={setGiven}
          locked={locked}
          error={problemOf(save.error, "presets")}
        />
        {people > 0 && <p className="muted">{texts.appliesTo(people)}</p>}
        {!["name", "team_id", "presets"].some((field) => problemOf(save.error, field)) && (
          <ErrorNote error={save.error} />
        )}
        <div className="row apart">
          <div className="row">
            <Button type="submit" primary locked={locked} busy={save.isPending}>
              {profile ? t.common.save : texts.submit}
            </Button>
            <LinkButton to={path("reglages/profils")}>{t.common.cancel}</LinkButton>
          </div>
          {profile && !profile.builtin && (
            <Button locked={locked} onClick={() => setDeleting(true)}>
              {texts.askDeletion}
            </Button>
          )}
        </div>
      </form>
      {deleting && profile && (
        <Deletion
          profile={profile}
          data={data}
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
        <Button danger primary busy={remove.isPending} onClick={() => remove.mutate()}>
          {texts.delete}
        </Button>
      </div>
    </Dialog>
  );
}
