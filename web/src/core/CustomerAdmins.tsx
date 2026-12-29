import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useRef, useState } from "react";
import { Navigate, useParams } from "react-router";
import { request } from "../api/client.ts";
import { ApiError } from "../api/error.ts";
import { useToken } from "../api/session.ts";
import type { Customer } from "../api/types/Customer.ts";
import type { CustomerAdmins as Admins } from "../api/types/CustomerAdmins.ts";
import type { CustomerInvitation } from "../api/types/CustomerInvitation.ts";
import type { CustomerInvitationInput } from "../api/types/CustomerInvitationInput.ts";
import type { NewCustomerInvitation } from "../api/types/NewCustomerInvitation.ts";
import type { Profile } from "../api/types/Profile.ts";
import type { User } from "../api/types/User.ts";
import { useAction } from "../api/useAction.ts";
import { t } from "../i18n/index.ts";
import { problemOf } from "../i18n/messages.ts";
import {
  Button,
  Dialog,
  ErrorNote,
  LoadFailure,
  Loading,
  TextInput,
  usePageTitle,
} from "../ui/controls.tsx";
import { dayOf } from "../ui/format.ts";
import { Icon } from "../ui/Icon.tsx";
import { Avatar, IconTile } from "../ui/tiles.tsx";
import { CustomerShell } from "./CustomerShell.tsx";
import { useCustomerShown } from "./customers.ts";
import { Entrance } from "./Entrance.tsx";
import { profileQuery } from "./queries.ts";
import { AnySignIn } from "./SignIn.tsx";

/** Those who administer a customer account, for one of them. */
export function CustomerAdmins() {
  return useToken() ? <SignedIn /> : <AnySignIn />;
}

function SignedIn() {
  const { id } = useParams();
  const profile = useQuery(profileQuery);
  const customer = useCustomerShown(profile.data, id);
  if (profile.error && !profile.data) {
    return (
      <Entrance title="CRM" intro={t.core.tagline}>
        <LoadFailure error={profile.error} retry={() => void profile.refetch()} />
      </Entrance>
    );
  }
  if (!profile.data) return null;
  if (!customer) return <Navigate to="/?choix" replace />;
  return (
    <CustomerShell profile={profile.data} customer={customer}>
      <Page key={customer.id} profile={profile.data} customer={customer} />
    </CustomerShell>
  );
}

const adminsKey = (customer: Customer) => ["customer-admins", customer.id];

function Page({ profile, customer }: { profile: Profile; customer: Customer }) {
  const texts = t.customers.admins;
  usePageTitle(texts.title);
  const queryClient = useQueryClient();
  const admins = useQuery({
    queryKey: adminsKey(customer),
    queryFn: () => request<Admins>("GET", `/auth/customers/${customer.id}/admins`),
  });
  const removed = admins.error instanceof ApiError && admins.error.status === 404;
  useEffect(() => {
    if (removed) void queryClient.invalidateQueries({ queryKey: profileQuery.queryKey });
  }, [removed, queryClient]);
  return (
    <>
      <div className="page-title">
        <IconTile icon="person" color="blue" size="large" />
        <h1>{texts.title}</h1>
      </div>
      <p className="muted">{texts.intro(customer.name)}</p>
      {admins.data ? (
        <People profile={profile} customer={customer} content={admins.data} />
      ) : admins.error ? (
        <LoadFailure error={admins.error} retry={() => void admins.refetch()} />
      ) : (
        <Loading />
      )}
    </>
  );
}

function People({
  profile: { user },
  customer,
  content: { admins, invitations },
}: {
  profile: Profile;
  customer: Customer;
  content: Admins;
}) {
  const texts = t.customers.admins;
  const [asked, setAsked] = useState(false);
  const [removing, setRemoving] = useState<User | null>(null);
  // Never asked again to the server, which does not know it.
  const [created, setCreated] = useState<NewCustomerInvitation | null>(null);
  const useful = created && invitations.some(({ id }) => id === created.id);
  const alone = admins.length === 1 && invitations.length === 0;
  return (
    <>
      <ul className="stack tight">
        {admins.map((admin) => (
          <li key={admin.id} className="card row apart">
            <span className="identity row">
              <Avatar name={admin.name} size="medium" />
              <span className="lines grow">
                <strong>{admin.name}</strong>
                <span className="muted">{admin.email}</span>
              </span>
            </span>
            {admin.id === user.id ? (
              <span className="muted">{texts.you}</span>
            ) : (
              <Button
                aria-label={texts.removeLabel(admin.name)}
                onClick={() => setRemoving(admin)}
              >
                {t.common.remove}
              </Button>
            )}
          </li>
        ))}
        {invitations.map((invitation) => (
          <Pending key={invitation.id} customer={customer} invitation={invitation} />
        ))}
      </ul>
      {alone && !asked && <p className="banner info">{texts.alone}</p>}
      {useful ? (
        <NewLink key={created.id} invitation={created} onClose={() => setCreated(null)} />
      ) : asked ? (
        <Invite
          customer={customer}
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
      {removing && (
        <Removal customer={customer} admin={removing} onClose={() => setRemoving(null)} />
      )}
    </>
  );
}

/** Reads them again after a change, refused or not. */
function useRefresh(customer: Customer) {
  const queryClient = useQueryClient();
  return () => queryClient.invalidateQueries({ queryKey: adminsKey(customer) });
}

function Pending({
  customer,
  invitation,
}: {
  customer: Customer;
  invitation: CustomerInvitation;
}) {
  const texts = t.customers.admins;
  const cancel = useAction({
    mutationFn: () =>
      request<void>("DELETE", `/auth/customers/${customer.id}/invitations/${invitation.id}`),
    onSettled: useRefresh(customer),
  });
  return (
    <li className="card stack tight">
      <div className="row apart">
        <span className="identity row">
          <span aria-hidden="true" className="tile round ink medium">
            @
          </span>
          <span className="lines grow">
            <strong>{invitation.email}</strong>
            <span className="muted">{texts.waiting(dayOf(invitation.expires_at))}</span>
          </span>
        </span>
        <Button
          aria-label={texts.cancelLabel(invitation.email)}
          busy={cancel.isPending}
          onClick={() => cancel.mutate()}
        >
          {texts.cancel}
        </Button>
      </div>
      <ErrorNote error={cancel.error} />
    </li>
  );
}

function Invite({
  customer,
  onCreated,
  onCancel,
}: {
  customer: Customer;
  onCreated: (invitation: NewCustomerInvitation) => void;
  onCancel: () => void;
}) {
  const texts = t.customers.admins;
  const refresh = useRefresh(customer);
  const [email, setEmail] = useState("");
  const invite = useAction({
    mutationFn: (body: CustomerInvitationInput) =>
      request<NewCustomerInvitation>("POST", `/auth/customers/${customer.id}/invitations`, {
        body,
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
          if (!invite.isPending) invite.mutate({ email });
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

function NewLink({
  invitation: { email, token },
  onClose,
}: {
  invitation: NewCustomerInvitation;
  onClose: () => void;
}) {
  const texts = t.customers.admins;
  const link = `${window.location.origin}/invitation#${token}`;
  const input = useRef<HTMLInputElement>(null);
  const [copied, setCopied] = useState(false);
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(link);
      setCopied(true);
    } catch {
      // Not allowed by the browser: ready to be copied by hand.
      input.current?.select();
    }
  };
  return (
    <section className="card stack tight">
      <h2>{texts.sendLink(email)}</h2>
      <div className="field">
        <input ref={input} aria-label={texts.link} readOnly value={link} />
      </div>
      <p className="muted">{texts.linkHelp}</p>
      <div className="row">
        <Button primary onClick={() => void copy()}>
          {texts.copy}
        </Button>
        <Button onClick={onClose}>{t.common.close}</Button>
        <output className="muted">{copied && texts.copied}</output>
      </div>
    </section>
  );
}

function Removal({
  customer,
  admin,
  onClose,
}: {
  customer: Customer;
  admin: User;
  onClose: () => void;
}) {
  const texts = t.customers.admins;
  const refresh = useRefresh(customer);
  const remove = useAction({
    mutationFn: () =>
      request<void>("DELETE", `/auth/customers/${customer.id}/admins/${admin.id}`),
    onSettled: refresh,
    onDone: onClose,
  });
  return (
    <Dialog title={texts.removeTitle(admin.name)} onClose={onClose}>
      <p>{texts.removeHelp(admin.name, customer.name)}</p>
      <p>{texts.accessKept}</p>
      <ErrorNote error={remove.error} />
      <div className="row">
        <Button onClick={onClose}>{t.common.cancel}</Button>
        <Button primary busy={remove.isPending} onClick={() => remove.mutate()}>
          {t.common.remove}
        </Button>
      </div>
    </Dialog>
  );
}
