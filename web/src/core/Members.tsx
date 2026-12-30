import { useQuery } from "@tanstack/react-query";
import { useContext, useState } from "react";
import type { Assigned } from "../api/types/Assigned.ts";
import type { InvitationInput } from "../api/types/InvitationInput.ts";
import type { Member } from "../api/types/Member.ts";
import type { MemberUpdate } from "../api/types/MemberUpdate.ts";
import type { MemberProfile } from "../api/types/MemberProfile.ts";
import type { NewInvitation } from "../api/types/NewInvitation.ts";
import type { PendingInvitation as Pending } from "../api/types/PendingInvitation.ts";
import type { Role } from "../api/types/Role.ts";
import type { Team } from "../api/types/Team.ts";
import { useAction } from "../api/useAction.ts";
import { t } from "../i18n/index.ts";
import { problemOf } from "../i18n/messages.ts";
import {
  Button,
  Dialog,
  ErrorNote,
  LoadFailure,
  Loading,
  Opener,
  Radios,
  Select,
  TextInput,
  usePageTitle,
} from "../ui/controls.tsx";
import { list } from "../ui/format.ts";
import { Icon } from "../ui/Icon.tsx";
import { Avatar } from "../ui/tiles.tsx";
import { InvitationLink, PendingInvitation } from "./invitations.tsx";
import { Modules } from "./module.ts";
import {
  useInvitations,
  useMembers,
  useProfiles,
  useRefresh,
  useRoles,
  useTeams,
} from "./queries.ts";
import { profileName, roleName, useTenant } from "./tenant.ts";

/** Those who work in the tenant, and what they may do. */
export function Members() {
  usePageTitle(t.members.title);
  const { tenant } = useTenant();
  // The frame of the settings says whom they are for.
  return tenant.is_admin ? <Content /> : null;
}

function Content() {
  const members = useMembers();
  const profiles = useProfiles();
  const roles = useRoles();
  const teams = useTeams();
  const invitations = useInvitations();
  if (members.data && profiles.data && roles.data && teams.data && invitations.data) {
    return (
      <People
        members={members.data}
        profiles={profiles.data}
        roles={roles.data}
        teams={teams.data}
        invitations={invitations.data}
      />
    );
  }
  const failed = [members, profiles, roles, teams, invitations].filter(({ error }) => error);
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

function People({
  members,
  profiles,
  roles,
  teams,
  invitations,
}: {
  members: Member[];
  profiles: MemberProfile[];
  roles: Role[];
  teams: Team[];
  invitations: Pending[];
}) {
  const texts = t.members;
  const { tenant, user } = useTenant();
  const [asked, setAsked] = useState(false);
  const [changing, setChanging] = useState<Member | null>(null);
  const [leaving, setLeaving] = useState<Member | null>(null);
  // Never asked again to the server, which does not know its link.
  const [created, setCreated] = useState<(NewInvitation & { email: string }) | null>(null);
  const useful = created && invitations.some(({ id }) => id === created.id);
  const active = members.filter((member) => member.active);
  const removed = members.filter((member) => !member.active);
  const profileNamed = (id: string) => {
    const profile = profiles.find((one) => one.id === id);
    if (!profile) return undefined;
    const team = teams.find((one) => one.id === profile.team_id);
    const name = profileName(profile);
    return team ? `${name} · ${t.profiles.team}${t.common.colon}${team.name}` : name;
  };
  return (
    <>
      <p className="muted">{texts.intro(tenant.name)}</p>
      <ul className="stack tight">
        {active.map((member) => (
          <li key={member.id} className="card row apart opens">
            <Identity
              member={member}
              details={[member.email, profileNamed(member.profile_id)].filter(Boolean).join(" · ")}
              onOpen={member.id === user.id ? undefined : () => setChanging(member)}
            />
            {member.id === user.id ? (
              <span className="muted">{texts.you}</span>
            ) : (
              <Icon name="right" />
            )}
          </li>
        ))}
        {invitations.map((invitation) => (
          <Invited
            key={invitation.id}
            invitation={invitation}
            profile={profileNamed(invitation.profile_id)}
          />
        ))}
      </ul>
      {useful ? (
        <InvitationLink key={created.id} {...created} onClose={() => setCreated(null)} />
      ) : asked ? (
        <Invite
          profiles={profiles}
          roles={roles}
          onCreated={(invitation) => {
            setCreated(invitation);
            setAsked(false);
          }}
          onCancel={() => setAsked(false)}
        />
      ) : (
        <div className="row">
          <Button primary onClick={() => setAsked(true)}>
            <Icon name="plus" /> {texts.invite}
          </Button>
        </div>
      )}
      {removed.length > 0 && (
        <section className="stack tight" aria-labelledby="removed-members">
          <h2 id="removed-members">{texts.removed}</h2>
          <ul className="stack tight">
            {removed.map((member) => (
              <Removed key={member.id} member={member} />
            ))}
          </ul>
        </section>
      )}
      {changing && (
        <Change
          member={changing}
          profiles={profiles}
          roles={roles}
          onClose={() => setChanging(null)}
          onRemoval={() => {
            setChanging(null);
            setLeaving(changing);
          }}
        />
      )}
      {leaving && (
        <Removal
          member={leaving}
          others={active.filter(({ id }) => id !== leaving.id)}
          onClose={() => setLeaving(null)}
        />
      )}
    </>
  );
}

function Identity({
  member,
  details,
  onOpen,
}: {
  member: Member;
  details: string;
  onOpen?: (() => void) | undefined;
}) {
  return (
    <span className="identity row">
      <Avatar name={member.name} size="medium" />
      <span className="lines grow">
        <strong>
          {onOpen ? <Opener onOpen={onOpen}>{member.name}</Opener> : member.name}
        </strong>
        <span className="muted">{details}</span>
      </span>
    </span>
  );
}

function Invited({
  invitation,
  profile,
}: {
  invitation: Pending;
  profile: string | undefined;
}) {
  const { api } = useTenant();
  const cancel = useAction({
    mutationFn: () => api<void>("DELETE", `/users/invitations/${invitation.id}`),
    onSettled: useRefresh(),
  });
  return <PendingInvitation invitation={invitation} profile={profile} cancel={cancel} />;
}

function Removed({ member }: { member: Member }) {
  const { api } = useTenant();
  const restore = useAction({
    mutationFn: () => api<Member>("POST", `/users/${member.id}/restore`),
    onSettled: useRefresh(),
  });
  return (
    <li className="card stack tight">
      <div className="row apart">
        <Identity member={member} details={member.email} />
        <Button
          aria-label={t.members.restoreLabel(member.name)}
          busy={restore.isPending}
          onClick={() => restore.mutate()}
        >
          {t.members.restore}
        </Button>
      </div>
      <ErrorNote error={restore.error} />
    </li>
  );
}

function ProfileChoice({
  profiles,
  roles,
  value,
  onChange,
}: {
  profiles: MemberProfile[];
  roles: Role[];
  value: string;
  onChange: (id: string) => void;
}) {
  const texts = t.members;
  const first = (profile: MemberProfile) => Number(profile.builtin === "default");
  const usual = profiles.toSorted((a, b) => first(b) - first(a));
  const helpOf = ({ builtin, role_id }: MemberProfile) => {
    if (builtin === "admin") return texts.administratorHelp;
    if (builtin === "default") return texts.memberHelp;
    const role = roles.find(({ id }) => id === role_id);
    return role && texts.withRole(roleName(role));
  };
  return (
    <Radios
      label={texts.profile}
      value={value}
      onChange={onChange}
      options={usual.map((profile) => ({
        value: profile.id,
        label: profileName(profile),
        help: helpOf(profile),
      }))}
    />
  );
}

function Invite({
  profiles,
  roles,
  onCreated,
  onCancel,
}: {
  profiles: MemberProfile[];
  roles: Role[];
  onCreated: (invitation: NewInvitation & { email: string }) => void;
  onCancel: () => void;
}) {
  const texts = t.members;
  const { api } = useTenant();
  const refresh = useRefresh();
  const [email, setEmail] = useState("");
  const [profile, setProfile] = useState(
    profiles.find(({ builtin }) => builtin === "default")?.id ?? "",
  );
  const invite = useAction({
    mutationFn: async (body: InvitationInput) => ({
      ...(await api<NewInvitation>("POST", "/users/invitations", body)),
      email: body.email.trim(),
    }),
    // The link shows up beside its invitation.
    onSuccess: refresh,
    onError: refresh,
    onDone: onCreated,
  });
  const problem = problemOf(invite.error, "email");
  return (
    <section className="card stack">
      <h2>{texts.invite}</h2>
      <form
        className="stack tight"
        onSubmit={(event) => {
          event.preventDefault();
          if (!invite.isPending) invite.mutate({ email, profile_id: profile });
        }}
      >
        <TextInput
          label={t.core.email}
          help={texts.emailHelp}
          type="email"
          autoComplete="off"
          required
          value={email}
          onChange={setEmail}
          error={problem}
        />
        <ProfileChoice
          profiles={profiles}
          roles={roles}
          value={profile}
          onChange={setProfile}
        />
        {!problem && <ErrorNote error={invite.error} />}
        <div className="row">
          <Button type="submit" primary busy={invite.isPending}>
            {texts.createLink}
          </Button>
          <Button onClick={onCancel}>{t.common.cancel}</Button>
        </div>
      </form>
    </section>
  );
}

function Change({
  member,
  profiles,
  roles,
  onClose,
  onRemoval,
}: {
  member: Member;
  profiles: MemberProfile[];
  roles: Role[];
  onClose: () => void;
  onRemoval: () => void;
}) {
  const { api } = useTenant();
  const refresh = useRefresh();
  const [profile, setProfile] = useState(member.profile_id);
  const save = useAction({
    mutationFn: (body: MemberUpdate) => api<Member>("PUT", `/users/${member.id}`, body),
    onSettled: refresh,
    onDone: onClose,
  });
  return (
    <Dialog title={member.name} onClose={onClose}>
      <ProfileChoice
          profiles={profiles}
          roles={roles}
          value={profile}
          onChange={setProfile}
        />
      <ErrorNote error={save.error} />
      <div className="row apart">
        <div className="row">
          <Button onClick={onClose}>{t.common.cancel}</Button>
          <Button
            primary
            busy={save.isPending}
            idle={profile === member.profile_id}
            onClick={() => save.mutate({ profile_id: profile })}
          >
            {t.common.save}
          </Button>
        </div>
        <Button onClick={onRemoval}>{t.members.askRemoval}</Button>
      </div>
    </Dialog>
  );
}

function Removal({
  member,
  others,
  onClose,
}: {
  member: Member;
  others: Member[];
  onClose: () => void;
}) {
  const texts = t.members;
  const { api, tenant, user } = useTenant();
  const refresh = useRefresh();
  const modules = useContext(Modules);
  const [successor, setSuccessor] = useState(user.id);
  const assigned = useQuery({
    queryKey: [tenant.id, "assigned", member.id],
    queryFn: () => api<Assigned[]>("GET", `/users/${member.id}/assigned`),
    // Counted again each time: others work meanwhile.
    gcTime: 0,
  });
  const remove = useAction({
    mutationFn: () => {
      const query = successor && `?successor=${successor}`;
      return api<void>("DELETE", `/users/${member.id}${query}`);
    },
    onSettled: refresh,
    onDone: onClose,
  });
  const records = assigned.data?.flatMap(({ object, count }) => {
    const counted = modules.find((module) => module.successor?.[object])?.successor?.[object];
    return counted ? [counted(count)] : [];
  });
  return (
    <Dialog title={texts.removeTitle(member.name)} onClose={onClose}>
      <p>{texts.removeHelp(member.name, tenant.name)}</p>
      {records && records.length > 0 && (
        <Select
          label={texts.successor(list(records))}
          help={texts.nobodyHelp}
          value={successor}
          onChange={setSuccessor}
          options={[
            ...others.map(({ id, name }) => ({ value: id, label: name })),
            { value: "", label: texts.nobody },
          ]}
        />
      )}
      <ErrorNote error={remove.error ?? assigned.error} />
      <div className="row">
        <Button onClick={onClose}>{t.common.cancel}</Button>
        <Button
          primary
          busy={remove.isPending}
          idle={!assigned.data}
          onClick={() => remove.mutate()}
        >
          {texts.remove}
        </Button>
      </div>
    </Dialog>
  );
}
