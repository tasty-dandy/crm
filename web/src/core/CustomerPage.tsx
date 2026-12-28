import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useNavigate, useParams } from "react-router";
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

function ResourcesForm({ content: { customer, servers } }: { content: CustomerContent }) {
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const { resources, used } = customer;
  const saved = {
    tenants: String(resources?.tenants ?? ""),
    space: String(resources?.space_gb ?? ""),
    unlimited: resources?.tenants === null,
    // Nothing to choose from a single one.
    server: resources?.server_id ?? (servers.length === 1 ? servers[0]!.id : null),
  };
  const [typed, setTyped] = useState(saved);
  const { tenants, space, unlimited, server } = typed;
  const changed = JSON.stringify(typed) !== JSON.stringify(saved);
  const { dialog, release } = useUnsavedChanges(changed);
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
      void navigate(CUSTOMERS_PAGE);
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

  const problem = (field: string) => problemOf(save.error, field);
  const inPlace = ["tenants", "space_gb", "server_id"].some(problem);
  return (
    <form
      className="card stack"
      onSubmit={(event) => {
        event.preventDefault();
        if (!changed || !server) return;
        const limits = unlimited ? null : { tenants: whole(tenants), space_gb: whole(space) };
        save.mutate({ server_id: server, limits });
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
        options={servers.map((server) => {
          const left = leftOf(server);
          return {
            value: server.id,
            label: (
              <span className="row apart grow">
                {server.name}
                <span className="muted">
                  {left === null ? t.customers.noSpace : t.customers.left(size(left * GIGABYTE))}
                </span>
              </span>
            ),
          };
        })}
        error={problem("server_id")}
      />
      <output className={warnings.length > 0 ? "banner warm" : "visually-hidden"}>
        <span className="stack tight">
          {warnings.map((warning) => (
            <span key={warning}>{warning}</span>
          ))}
        </span>
      </output>
      {!inPlace && <ErrorNote error={save.error} />}
      <div className="row">
        <Button type="submit" primary busy={save.isPending} idle={!changed || !server}>
          {resources ? t.common.save : t.customers.allocateThis}
        </Button>
        <LinkButton to={CUSTOMERS_PAGE}>{t.common.cancel}</LinkButton>
      </div>
    </form>
  );
}
