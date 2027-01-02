import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useRef, useState } from "react";
import { useParams } from "react-router";
import { request } from "../api/client.ts";
import type { CustomerContent } from "../api/types/CustomerContent.ts";
import type { ResourcesInput } from "../api/types/ResourcesInput.ts";
import type { ServerChoice } from "../api/types/ServerChoice.ts";
import { useAction } from "../api/useAction.ts";
import { t } from "../i18n/index.ts";
import { problemOf } from "../i18n/messages.ts";
import {
  BackLink,
  Button,
  Checkbox,
  ErrorNote,
  LinkButton,
  LoadFailure,
  Loading,
  Radios,
  TextInput,
  usePageTitle,
  useUnsavedChanges,
} from "../ui/controls.tsx";
import { moment, size } from "../ui/format.ts";
import { CUSTOMERS_PAGE, customerQuery, customersQuery } from "./customers.ts";
import { profileQuery } from "./queries.ts";
import { GIGABYTE, serversQuery } from "./servers.ts";
import { whole } from "./whole.ts";

/** What a customer account may use for its companies. */
export function CustomerPage() {
  const id = useParams()["id"]!;
  const content = useQuery({ ...customerQuery(id), refetchOnWindowFocus: false });
  const customer = content.data?.customer;
  usePageTitle(customer?.name ?? t.customers.title);
  return (
    <div className="stack edit">
      <BackLink to={CUSTOMERS_PAGE}>{t.customers.title}</BackLink>
      {content.data && customer ? (
        <>
          <h1>{customer.name}</h1>
          <p className="muted">
            {t.customers.createdBy(
              customer.creator,
              customer.creator_email,
              moment(customer.created_at),
            )}
          </p>
          <ResourcesForm key={id} content={content.data} />
        </>
      ) : content.error ? (
        <LoadFailure error={content.error} retry={() => void content.refetch()} />
      ) : (
        <Loading />
      )}
    </div>
  );
}

/** What is left to give there, in billions of bytes. */
const leftOf = ({ space_gb, allocated_gb }: ServerChoice) =>
  space_gb === null ? null : Math.max(0, space_gb - allocated_gb);

function ServerLabel({ server }: { server: ServerChoice }) {
  const left = leftOf(server);
  return (
    <span className="row apart grow">
      {server.name}
      <span className="muted">
        {left === null ? t.customers.noSpace : t.customers.left(size(left * GIGABYTE))}
      </span>
    </span>
  );
}

function ResourcesForm({ content: { customer, servers } }: { content: CustomerContent }) {
  const queryClient = useQueryClient();
  const { resources, used, copy_resources: copies } = customer;
  const saved = {
    tenants: String(resources?.tenants ?? ""),
    space: String(resources?.space_gb ?? ""),
    unlimited: resources?.tenants === null,
    // Nothing to choose from a single one.
    server: resources?.server_id ?? (servers.length === 1 ? servers[0]!.id : null),
    copying: copies !== null,
    copies: String(copies?.copies ?? ""),
    copySpace: String(copies?.space_gb ?? ""),
    copyServers: servers
      .map(({ id }) => id)
      .filter((id) => copies?.servers.includes(id) ?? servers.length === 1),
  };
  const [typed, setTyped] = useState(saved);
  const { tenants, space, unlimited, server, copying, copySpace, copyServers } = typed;
  const changed = JSON.stringify(typed) !== JSON.stringify(saved);
  const toSave = useRef<HTMLFormElement>(null);
  const { dialog, release, leave } = useUnsavedChanges(changed, toSave);
  const save = useAction({
    mutationFn: (body: ResourcesInput) =>
      request<CustomerContent>("PUT", `/auth/customers/${customer.id}/resources`, { body }),
    onSuccess: (content) => {
      queryClient.setQueryData(customerQuery(customer.id).queryKey, content);
      // What is left on the servers changes for the others too.
      void queryClient.invalidateQueries({ queryKey: customersQuery.queryKey });
      void queryClient.invalidateQueries({ queryKey: serversQuery.queryKey });
      // It may be the person's own.
      void queryClient.invalidateQueries({ queryKey: profileQuery.queryKey });
    },
    onDone: () => {
      release();
      leave(CUSTOMERS_PAGE);
    },
  });

  const warnings: string[] = [];
  const chosen = servers.find(({ id }) => id === server);
  const left = chosen ? leftOf(chosen) : null;
  if (!unlimited && left !== null && whole(space) > left) warnings.push(t.customers.over(size(left * GIGABYTE)));
  if (!unlimited && whole(tenants) > 0 && whole(tenants) < customer.tenants) {
    warnings.push(t.customers.fewer(customer.tenants));
  }
  if (!unlimited && used !== null && whole(space) > 0 && whole(space) * GIGABYTE < used) {
    warnings.push(t.customers.less(size(used)));
  }
  if (customer.tenants > 0 && resources && server !== resources.server_id) {
    warnings.push(t.customers.moved);
  }

  if (copying && !unlimited) {
    for (const choice of servers) {
      const { id, name } = choice;
      const left = leftOf(choice);
      // The companies go there too.
      const taken = id === typed.server ? whole(space) : 0;
      if (copyServers.includes(id) && left !== null && whole(space) <= left && taken + whole(copySpace) > left) {
        warnings.push(t.customers.copies.over(name, size(Math.max(0, left - taken) * GIGABYTE)));
      }
    }
  }
  const { count, used: usedByCopies } = customer.copies;
  if (count > 0 && (!copying || (!unlimited && whole(typed.copies) > 0 && whole(typed.copies) < count))) {
    warnings.push(t.customers.copies.fewer(count));
  }
  if (
    copying &&
    !unlimited &&
    usedByCopies !== null &&
    whole(copySpace) > 0 &&
    whole(copySpace) * GIGABYTE < usedByCopies
  ) {
    warnings.push(t.customers.copies.less(size(usedByCopies)));
  }

  const complete = Boolean(server) && (!copying || copyServers.length > 0);
  const problem = (field: string) => problemOf(save.error, field);
  const inPlace = [
    "tenants",
    "space_gb",
    "server_id",
    "copies.copies",
    "copies.space_gb",
    "copies.servers",
  ].some(problem);
  return (
    <form
      ref={toSave}
      className="card stack"
      onSubmit={(event) => {
        event.preventDefault();
        if (!changed || !server || !complete) return;
        const limits = unlimited ? null : { tenants: whole(tenants), space_gb: whole(space) };
        const copyLimits = unlimited
          ? null
          : { copies: whole(typed.copies), space_gb: whole(copySpace) };
        const copies = copying ? { servers: copyServers, limits: copyLimits } : null;
        save.mutate({ server_id: server, limits, copies });
      }}
    >
      {dialog}
      <Checkbox
        label={t.customers.unlimited}
        checked={unlimited}
        onChange={(unlimited) => setTyped((typed) => ({ ...typed, unlimited }))}
      />
      {!unlimited && (
        <div className="halves">
          <TextInput
            label={t.customers.tenants}
            inputMode="numeric"
            value={tenants}
            onChange={(tenants) => setTyped((typed) => ({ ...typed, tenants }))}
            error={problem("tenants")}
          />
          <TextInput
            label={t.customers.space}
            inputMode="numeric"
            value={space}
            onChange={(space) => setTyped((typed) => ({ ...typed, space }))}
            error={problem("space_gb")}
          />
        </div>
      )}
      <Radios
        label={t.customers.server}
        value={server}
        onChange={(server) => setTyped((typed) => ({ ...typed, server }))}
        options={servers.map((server) => ({
          value: server.id,
          label: <ServerLabel server={server} />,
        }))}
        error={problem("server_id")}
      />
      <h2>{t.customers.copies.title}</h2>
      <p className="muted">{t.customers.copies.help}</p>
      <Checkbox
        label={t.customers.copies.allowed}
        checked={copying}
        onChange={(copying) => setTyped((typed) => ({ ...typed, copying }))}
      />
      {copying && !unlimited && (
        <div className="halves">
          <TextInput
            label={t.customers.copies.count}
            inputMode="numeric"
            value={typed.copies}
            onChange={(copies) => setTyped((typed) => ({ ...typed, copies }))}
            error={problem("copies.copies")}
          />
          <TextInput
            label={t.customers.copies.space}
            inputMode="numeric"
            value={copySpace}
            onChange={(copySpace) => setTyped((typed) => ({ ...typed, copySpace }))}
            error={problem("copies.space_gb")}
          />
        </div>
      )}
      {copying && (
        <fieldset
          className="stack tight"
          aria-describedby={problem("copies.servers") ? "copy-servers-error" : undefined}
        >
          <legend>{t.customers.copies.servers}</legend>
          {servers.map((server) => (
            <Checkbox
              key={server.id}
              label={<ServerLabel server={server} />}
              checked={copyServers.includes(server.id)}
              onChange={(checked) =>
                setTyped((typed) => ({
                  ...typed,
                  // In a set order, so that a choice taken back changes nothing.
                  copyServers: servers
                    .map(({ id }) => id)
                    .filter((id) =>
                      id === server.id ? checked : typed.copyServers.includes(id),
                    ),
                }))
              }
            />
          ))}
          {problem("copies.servers") && (
            <span id="copy-servers-error" className="error">
              {problem("copies.servers")}
            </span>
          )}
        </fieldset>
      )}
      <output className={warnings.length > 0 ? "banner warm" : "visually-hidden"}>
        <span className="stack tight">
          {warnings.map((warning) => (
            <span key={warning}>{warning}</span>
          ))}
        </span>
      </output>
      {!inPlace && <ErrorNote error={save.error} />}
      <div className="row">
        <Button type="submit" primary busy={save.isPending} idle={!changed || !complete}>
          {resources ? t.common.save : t.customers.allocateThis}
        </Button>
        <LinkButton to={CUSTOMERS_PAGE}>{t.common.cancel}</LinkButton>
      </div>
    </form>
  );
}
