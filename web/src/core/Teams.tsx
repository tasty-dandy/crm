import { useQuery } from "@tanstack/react-query";
import { type ReactNode, useRef, useState } from "react";
import { Navigate, useParams } from "react-router";
import type { Assigned } from "../api/types/Assigned.ts";
import type { Member } from "../api/types/Member.ts";
import type { MemberProfile } from "../api/types/MemberProfile.ts";
import type { Team } from "../api/types/Team.ts";
import type { TeamInput } from "../api/types/TeamInput.ts";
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
import { list } from "../ui/format.ts";
import { Icon } from "../ui/Icon.tsx";
import { Receivers } from "./Absence.tsx";
import { useCounted } from "./counted.ts";
import { useMembers, useProfiles, useRefresh, useTeams } from "./queries.ts";
import { SettingsLockNote, useSettingsLock } from "./SettingsLock.tsx";
import { useTenant } from "./tenant.ts";

interface Data {
  teams: Team[];
  profiles: MemberProfile[];
  members: Member[];
}

/** Those of the company. A profile puts people in one. */
export function Teams() {
  return <WithTeams>{(data) => <List {...data} />}</WithTeams>;
}

export function NewTeam() {
  return <WithTeams>{() => <Form />}</WithTeams>;
}

export function TeamPage() {
  const { id } = useParams();
  const { path } = useTenant();
  return (
    <WithTeams>
      {({ teams, profiles, members }) => {
        const team = teams.find((one) => one.id === id);
        // Someone may have deleted it.
        if (!team) return <Navigate to={path("reglages/equipes")} replace />;
        const given = profilesOf(team, profiles);
        return (
          <div className="stack" key={team.id}>
            <Form team={team} teams={teams} profiles={given} />
            <Receivers members={peopleOf(given, members)} />
          </div>
        );
      }}
    </WithTeams>
  );
}

function WithTeams({ children }: { children: (data: Data) => ReactNode }) {
  usePageTitle(t.teams.title);
  const { tenant } = useTenant();
  // The frame of the settings says whom they are for.
  return tenant.is_admin ? <Loaded>{children}</Loaded> : null;
}

function Loaded({ children }: { children: (data: Data) => ReactNode }) {
  const teams = useTeams();
  const profiles = useProfiles();
  const members = useMembers();
  if (teams.data && profiles.data && members.data) {
    return children({ teams: teams.data, profiles: profiles.data, members: members.data });
  }
  const failed = [teams, profiles, members].filter(({ error }) => error);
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

const profilesOf = (team: Team, profiles: MemberProfile[]) =>
  profiles.filter((profile) => profile.team_id === team.id);

/** Those who can come in with one of these profiles. */
function peopleOf(profiles: MemberProfile[], members: Member[]): Member[] {
  const ids = profiles.map(({ id }) => id);
  return members.filter((one) => one.active && ids.includes(one.profile_id));
}

function List({ teams, profiles, members }: Data) {
  const texts = t.teams;
  const { tenant, path } = useTenant();
  const locked = useSettingsLock();
  const details = (team: Team) => {
    const given = profilesOf(team, profiles);
    if (!given.length) return texts.noProfile;
    return `${list(given.map(({ name }) => name))} · ${t.roles.people(peopleOf(given, members).length)}`;
  };
  return (
    <>
      <SettingsLockNote />
      <p className="muted">{texts.intro(tenant.name)}</p>
      {teams.length > 0 && (
        <ul className="stack tight">
          {teams.map((team) => (
            <li key={team.id} className="card row apart opens">
              <span className="identity">
                <span className="lines grow">
                  <strong>
                    <Opener locked={locked} to={path(`reglages/equipes/${team.id}`)}>
                      {team.name}
                    </Opener>
                  </strong>
                  <span className="muted">{details(team)}</span>
                </span>
              </span>
              <Icon name="right" />
            </li>
          ))}
        </ul>
      )}
      <div className="row">
        <LinkButton primary writes locked={locked} to={path("reglages/equipes/nouveau")}>
          <Icon name="plus" /> {texts.create}
        </LinkButton>
      </div>
    </>
  );
}

function Form({
  team,
  teams = [],
  profiles = [],
}: {
  team?: Team;
  teams?: Team[];
  profiles?: MemberProfile[];
}) {
  const texts = t.teams;
  const { api, path } = useTenant();
  const refresh = useRefresh();
  // What it was when the form opened.
  const [before] = useState(team?.name ?? "");
  const [name, setName] = useState(before);
  const [deleting, setDeleting] = useState(false);
  const toSave = useRef<HTMLFormElement>(null);
  const unsaved = useUnsavedChanges(name !== before, toSave);
  const locked = useSettingsLock();
  const back = () => unsaved.leave(path("reglages/equipes"), { replace: true });
  const save = useAction({
    mutationFn: (body: TeamInput) =>
      team ? api<Team>("PUT", `/teams/${team.id}`, body) : api<Team>("POST", "/teams", body),
    onSuccess: () => {
      unsaved.release();
      return refresh();
    },
    onError: refresh,
    onDone: back,
  });
  const problem = problemOf(save.error, "name");
  return (
    <section className="card stack edit">
      <h2>{team ? t.common.editing(team.name) : texts.create}</h2>
      <SettingsLockNote />
      <form
        ref={toSave}
        className="stack tight"
        onSubmit={(event) => {
          event.preventDefault();
          if (!locked && !save.isPending) save.mutate({ name });
        }}
      >
        <TextInput
          label={t.common.name}
          help={texts.nameHelp}
          required
          autoComplete="off"
          placeholder={texts.example}
          value={name}
          onChange={setName}
          error={problem}
        />
        {!problem && <ErrorNote error={save.error} />}
        <div className="row apart">
          <div className="row">
            <Button type="submit" primary locked={locked} busy={save.isPending}>
              {team ? t.common.save : texts.submit}
            </Button>
            <LinkButton to={path("reglages/equipes")}>{t.common.cancel}</LinkButton>
          </div>
          {team && (
            <Button locked={locked} onClick={() => setDeleting(true)}>
              {texts.askDeletion}
            </Button>
          )}
        </div>
      </form>
      {deleting && team && (
        <Deletion
          team={team}
          others={teams.filter(({ id }) => id !== team.id)}
          profiles={profiles}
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
  team,
  others,
  profiles,
  onClose,
  onDeleted,
  onDone,
}: {
  team: Team;
  others: Team[];
  profiles: MemberProfile[];
  onClose: () => void;
  onDeleted: () => void;
  onDone: () => void;
}) {
  const texts = t.teams;
  const { api, tenant } = useTenant();
  const refresh = useRefresh();
  const counted = useCounted();
  const [successor, setSuccessor] = useState("");
  const assigned = useQuery({
    queryKey: [tenant.id, "assigned", team.id],
    queryFn: () => api<Assigned[]>("GET", `/teams/${team.id}/assigned`),
    // Counted again each time: others work meanwhile.
    gcTime: 0,
  });
  const chosen = Boolean(assigned.data?.length);
  const remove = useAction({
    // Said only for the records that were shown: the server tells if there are some since.
    mutationFn: () => {
      const query = chosen ? `?successor=${successor}` : "";
      return api<void>("DELETE", `/teams/${team.id}${query}`);
    },
    onSuccess: () => {
      onDeleted();
      return refresh();
    },
    onError: () => {
      void assigned.refetch();
      return refresh();
    },
    onDone,
  });
  return (
    <Dialog title={t.common.deleting(team.name)} onClose={onClose}>
      <p>{profiles.length ? texts.leaves(profiles.length) : texts.unused}</p>
      {assigned.data && chosen && (
        <>
          <p>{texts.chosenOn(counted(assigned.data))}</p>
          <Select
            label={texts.replacement}
            value={successor}
            onChange={setSuccessor}
            options={[
              { value: "", label: texts.noReplacement },
              ...others.map(({ id, name }) => ({ value: id, label: name })),
            ]}
          />
        </>
      )}
      <ErrorNote error={remove.error ?? assigned.error} />
      <div className="row">
        <Button onClick={onClose}>{t.common.cancel}</Button>
        <Button
          danger
          primary
          busy={remove.isPending}
          idle={!assigned.data}
          onClick={() => remove.mutate()}
        >
          {texts.delete}
        </Button>
      </div>
    </Dialog>
  );
}
