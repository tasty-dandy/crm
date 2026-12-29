import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useContext, useState } from "react";
import type { Assigned } from "../api/types/Assigned.ts";
import type { InvitationInput } from "../api/types/InvitationInput.ts";
import type { Member } from "../api/types/Member.ts";
import type { MemberUpdate } from "../api/types/MemberUpdate.ts";
import type { NewInvitation } from "../api/types/NewInvitation.ts";
import type { PendingInvitation as Pending } from "../api/types/PendingInvitation.ts";
import type { Role } from "../api/types/Role.ts";
import { useAction } from "../api/useAction.ts";
import { t } from "../i18n/index.ts";
import { problemOf } from "../i18n/messages.ts";
import {
  Button,
  Dialog,
  ErrorNote,
  LoadFailure,
  Loading,
  Radios,
  Select,
  TextInput,
  usePageTitle,
} from "../ui/controls.tsx";
import { Icon } from "../ui/Icon.tsx";
import { Avatar } from "../ui/tiles.tsx";
import { InvitationLink, PendingInvitation } from "./invitations.tsx";
import { Modules } from "./module.ts";
import { useMembers } from "./queries.ts";
import { roleOf, useTenant } from "./tenant.ts";

/** Those who work in the tenant, and what they may do. */
export function Members() {
  usePageTitle(t.members.title);
  const { tenant } = useTenant();
  // The frame of the settings says whom they are for.
  return tenant.is_admin ? <Content /> : null;
}

const nameOf = ({ name, ...role }: Role) => roleOf({ ...role, role_name: name });

function Content() {
  const { tenant, api } = useTenant();
  const members = useMembers();
  const roles = useQuery({
    queryKey: [tenant.id, "roles"],
    queryFn: () => api<Role[]>("GET", "/roles"),
  });
  const invitations = useQuery({
    queryKey: [tenant.id, "invitations"],
    queryFn: () => api<Pending[]>("GET", "/users/invitations"),
  });
  if (members.data && roles.data && invitations.data) {
    return <People members={members.data} roles={roles.data} invitations={invitations.data} />;
  }
  const failed = [members, roles, invitations].filter(({ error }) => error);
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

/** Reads everything again after a change, refused or not: records change hands too. */
function useRefresh() {
  const { tenant } = useTenant();
  const queryClient = useQueryClient();
  return () => queryClient.invalidateQueries({ queryKey: [tenant.id] });
}

function People({
  members,
  roles,
  invitations,
}: {
  members: Member[];
  roles: Role[];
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
  const roleNamed = (id: string) => {
    const role = roles.find((one) => one.id === id);
    return role && nameOf(role);
  };
  return (
    <>
      <p className="muted">{texts.intro(tenant.name)}</p>
      <ul className="stack tight">
        {active.map((member) => (
          <li key={member.id} className="card row apart">
            <Identity member={member} details={`${member.email} · ${roleOf(member)}`} />
            {member.id === user.id ? (
              <span className="muted">{texts.you}</span>
            ) : (
              <Button
                aria-label={t.common.editThis(member.name)}
                onClick={() => setChanging(member)}
              >
                {t.common.edit}
              </Button>
            )}
          </li>
        ))}
        {invitations.map((invitation) => (
          <Invited
            key={invitation.id}
            invitation={invitation}
            role={roleNamed(invitation.role_id)}
          />
        ))}
      </ul>
      {useful ? (
        <InvitationLink key={created.id} {...created} onClose={() => setCreated(null)} />
      ) : asked ? (
        <Invite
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

function Identity({ member, details }: { member: Member; details: string }) {
  return (
    <span className="identity row">
      <Avatar name={member.name} size="medium" />
      <span className="lines grow">
        <strong>{member.name}</strong>
        <span className="muted">{details}</span>
      </span>
    </span>
  );
}

function Invited({ invitation, role }: { invitation: Pending; role: string | undefined }) {
  const { api } = useTenant();
  const cancel = useAction({
    mutationFn: () => api<void>("DELETE", `/users/invitations/${invitation.id}`),
    onSettled: useRefresh(),
  });
  return <PendingInvitation invitation={invitation} role={role} cancel={cancel} />;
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

function RoleChoice({
  roles,
  value,
  onChange,
}: {
  roles: Role[];
  value: string;
  onChange: (id: string) => void;
}) {
  const texts = t.members;
  const usual = roles.toSorted((a, b) => Number(b.is_default) - Number(a.is_default));
  return (
    <Radios
      label={texts.role}
      value={value}
      onChange={onChange}
      options={usual.map((role) => ({
        value: role.id,
        label: nameOf(role),
        help: role.is_admin
          ? texts.administratorHelp
          : role.is_default
            ? texts.memberHelp
            : undefined,
      }))}
    />
  );
}

function Invite({
  roles,
  onCreated,
  onCancel,
}: {
  roles: Role[];
  onCreated: (invitation: NewInvitation & { email: string }) => void;
  onCancel: () => void;
}) {
  const texts = t.members;
  const { api } = useTenant();
  const refresh = useRefresh();
  const [email, setEmail] = useState("");
  const [role, setRole] = useState(roles.find(({ is_default }) => is_default)?.id ?? "");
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
          if (!invite.isPending) invite.mutate({ email, role_id: role });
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
        <RoleChoice roles={roles} value={role} onChange={setRole} />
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
  roles,
  onClose,
  onRemoval,
}: {
  member: Member;
  roles: Role[];
  onClose: () => void;
  onRemoval: () => void;
}) {
  const { api } = useTenant();
  const refresh = useRefresh();
  const [role, setRole] = useState(member.role_id);
  const save = useAction({
    mutationFn: (body: MemberUpdate) => api<Member>("PUT", `/users/${member.id}`, body),
    onSettled: refresh,
    onDone: onClose,
  });
  return (
    <Dialog title={member.name} onClose={onClose}>
      <RoleChoice roles={roles} value={role} onChange={setRole} />
      <ErrorNote error={save.error} />
      <div className="row apart">
        <div className="row">
          <Button onClick={onClose}>{t.common.cancel}</Button>
          <Button
            primary
            busy={save.isPending}
            idle={role === member.role_id}
            onClick={() => save.mutate({ role_id: role })}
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
  const question = assigned.data
    ?.map(({ object, count }) => modules.find((m) => m.successor?.[object])?.successor?.[object]?.(count))
    .filter(Boolean)
    .join(" · ");
  return (
    <Dialog title={texts.removeTitle(member.name)} onClose={onClose}>
      <p>{texts.removeHelp(member.name, tenant.name)}</p>
      {question && (
        <Select
          label={question}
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
