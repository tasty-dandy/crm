import { useQuery } from "@tanstack/react-query";
import { type ReactNode, useContext, useId, useMemo, useState } from "react";
import { Link } from "react-router";
import type { EventChoice } from "../api/types/EventChoice.ts";
import type { EventExample } from "../api/types/EventExample.ts";
import type { EventObject } from "../api/types/EventObject.ts";
import type { WebhookExposed } from "../api/types/WebhookExposed.ts";
import { t } from "../i18n/index.ts";
import { named, ownName } from "../i18n/names.ts";
import { useExposedMethods, versionPage } from "../modules/webhooks/queries.ts";
import { sectionsOf, typeOf } from "../modules/webhooks/structure.ts";
import { useSchemas } from "../modules/schemas/queries.ts";
import { LoadFailure, Loading } from "../ui/controls.tsx";
import { list, moment } from "../ui/format.ts";
import { Icon } from "../ui/Icon.tsx";
import { IconTile } from "../ui/tiles.tsx";
import { lookOf } from "./events.ts";
import { EventViews, INCOMING, useEventCatalogue } from "./Journal.tsx";
import { Modules } from "./module.ts";
import { kindOf, plain, searched, searchedMethods } from "./eventSearch.ts";
import { useTenant } from "./tenant.ts";

/** The events of each object: what a process will be able to react to. */
export function EventCatalogue() {
  return (
    <EventViews>
      <Possible />
    </EventViews>
  );
}

function Possible() {
  const { tenant, api } = useTenant();
  const [search, setSearch] = useState("");
  const catalogue = useEventCatalogue();
  const counts = useQuery({
    queryKey: [tenant.id, "events", "counts"],
    queryFn: () => api<Record<string, number>>("GET", "/events/counts"),
  });
  const exposed = useExposedMethods();
  const failure = catalogue.error ?? counts.error ?? exposed.error;
  if (!catalogue.data || !counts.data || !exposed.data) {
    return failure ? (
      <LoadFailure
        error={failure}
        retry={() => {
          void catalogue.refetch();
          void counts.refetch();
          void exposed.refetch();
        }}
      />
    ) : (
      <Loading />
    );
  }
  // The records first, before what sets them up.
  const objects = catalogue.data
    .filter((object) => object.reacts)
    .toSorted((a, b) => Number(b.extended !== null) - Number(a.extended !== null));
  const found = searched(objects, plain(search), ownName);
  const services = searchedMethods(exposed.data, plain(search));
  return (
    <>
      <search className="search">
        <Icon name="search" />
        <input
          type="search"
          aria-label={t.journal.search}
          placeholder={t.journal.search}
          value={search}
          onChange={(event) => setSearch(event.target.value)}
        />
      </search>
      {found.length + services.length === 0 && <output>{t.journal.noMatch}</output>}
      {found.map((object) => (
        <ObjectCard key={object.name} object={object} all={catalogue.data} counts={counts.data} />
      ))}
      {services.map((service) => (
        <ServiceCard key={`${service.id} ${service.contract_version}`} service={service} several={exposed.data.some((one) => one.id === service.id && one !== service)} counts={counts.data} />
      ))}
    </>
  );
}

interface CardProps {
  object: EventObject;
  all: EventObject[];
  counts: Record<string, number>;
}

function ObjectCard({ object, all, counts }: CardProps) {
  const look = lookOf(object.name, useContext(Modules));
  const nameOf = (name: string) => {
    const found = all.find((other) => other.name === name);
    return found ? ownName(found.names) : name;
  };
  const fields = object.fields.map((field) => ownName(field.names));
  if (object.extended) fields.push(t.journal.ownProperties);
  return (
    <section className="card stack tight" aria-label={ownName(object.names)}>
      <div className="row">
        <IconTile icon={look.icon} color={look.color} />
        <h2>{ownName(object.names)}</h2>
      </div>
      <ul className="possible">
        {object.events.map((event) => (
          <PossibleEvent
            key={event.name}
            event={event}
            object={object}
            related={event.related.map(nameOf)}
            count={counts[event.name] ?? 0}
          />
        ))}
      </ul>
      <p className="muted">{t.journal.gives(list(fields))}</p>
    </section>
  );
}

/** What another program sends: a method that is exposed is an event, as its contract says. */
function ServiceCard({
  service,
  several,
  counts,
}: {
  service: WebhookExposed;
  /** It has another version: both are told apart. */
  several: boolean;
  counts: Record<string, number>;
}) {
  const { path } = useTenant();
  const look = lookOf(INCOMING, useContext(Modules));
  const name = several ? t.transactions.of(service.name, service.contract_version) : service.name;
  return (
    <section className="card stack tight" aria-label={name}>
      <div className="row">
        <IconTile icon={look.icon} color={look.color} />
        <div className="lines">
          <h2>
            <Link to={path(versionPage(service.id, service.contract_version))}>{name}</Link>
          </h2>
          <span className="muted">{t.journal.incoming}</span>
        </div>
      </div>
      <ul className="possible">
        {service.contract.methods.map(({ name }) => {
          const kind = kindOf(service, name);
          const journal = new URLSearchParams({
            objet: INCOMING,
            contrat: service.contract_key,
            version: service.contract_version,
            methode: name,
            periode: "30",
          });
          return (
            <PossibleLine
              key={name}
              name={name}
              technical={kind}
              count={counts[kind] ?? 0}
              journal={journal}
            >
              {() => <MethodContent service={service} method={name} kind={kind} />}
            </PossibleLine>
          );
        })}
      </ul>
    </section>
  );
}

interface EventProps {
  event: EventChoice;
  object: EventObject;
  /** Names of the other objects given with it. */
  related: string[];
  count: number;
}

function PossibleEvent({ event, object, related, count }: EventProps) {
  return (
    <PossibleLine
      name={ownName(event.names)}
      technical={event.name}
      count={count}
      journal={new URLSearchParams({ evenement: event.name, periode: "30" })}
      note={related.length > 0 ? t.journal.alsoGives(list(related)) : null}
    >
      {() => <Content event={event.name} object={object} />}
    </PossibleLine>
  );
}

function PossibleLine({
  name,
  technical,
  count,
  journal,
  note,
  children,
}: {
  name: string;
  technical: string;
  /** In thirty days. */
  count: number;
  /** What shows them in the journal. */
  journal: URLSearchParams;
  note?: string | null;
  /** What it holds, once it is open. */
  children: () => ReactNode;
}) {
  const { path } = useTenant();
  const [open, setOpen] = useState(false);
  const details = useId();
  return (
    <li>
      <div className="possible-event opens">
        <div className="lines">
          <span>{name}</span>
          {note && <small className="muted">{note}</small>}
        </div>
        <code className="muted">{technical}</code>
        {count > 0 ? (
          <Link to={path(`reglages/evenements?${journal}`)}>{t.journal.times(count)}</Link>
        ) : (
          <span className="muted">{t.journal.never}</span>
        )}
        <button
          type="button"
          className="button square opener"
          aria-label={t.journal.open(name)}
          aria-expanded={open}
          aria-controls={details}
          onClick={() => setOpen(!open)}
        >
          <Icon name={open ? "down" : "right"} />
        </button>
      </div>
      <div id={details}>{open && children()}</div>
    </li>
  );
}

/** What is given to whatever reacts to an event: its fields, then a real one. */
function Content({ event, object }: { event: string; object: EventObject }) {
  const schemas = useSchemas();
  const example = useExample(event);
  if (!schemas.data || example.data === undefined) {
    const failure = schemas.error ?? example.error;
    return failure ? (
      <LoadFailure
        error={failure}
        retry={() => {
          void schemas.refetch();
          void example.refetch();
        }}
      />
    ) : (
      <Loading />
    );
  }
  const added = schemas.data
    .filter(({ target }) => object.extended !== null && target === object.extended)
    .flatMap(({ fields }) => fields)
    .filter(({ archived_at }) => !archived_at);
  const rows = [
    ...object.fields.map(({ key, names }) => [`state.${key}`, ownName(names)]),
    ...added.map(({ key, labels }) => [`state.extended.${key}`, named(labels)]),
    ...Object.entries(t.journal.contents),
  ];
  const last = example.data;
  return (
    <div className="stack tight event-details">
      <section>
        <h3>{t.journal.content}</h3>
        <div className="scroll">
          <table className="inner-table">
            <thead>
              <tr>
                <th scope="col">{t.journal.field}</th>
                <th scope="col">{t.journal.contentKey}</th>
              </tr>
            </thead>
            <tbody>
              {rows.map(([key, label]) => (
                <tr key={key}>
                  <th scope="row">{label}</th>
                  <td>
                    <code>{key}</code>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </section>
      <Example title={t.journal.example} none={t.journal.noExample} last={last} />
    </div>
  );
}

function useExample(event: string) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "events", "example", event],
    queryFn: () =>
      api<EventExample | null>("GET", `/events/catalogue/${encodeURIComponent(event)}`),
  });
}

function Example({
  title,
  none,
  last,
}: {
  title: string;
  none: string;
  last: EventExample | null;
}) {
  const { path } = useTenant();
  return (
    <section>
      <h3>{title}</h3>
      {last ? (
        <>
          <p>
            <time dateTime={last.occurred_at}>{moment(last.occurred_at)}</time> ·{" "}
            <Link to={path(`reglages/evenements/${last.id}`)}>{t.journal.inJournal}</Link>
          </p>
          <pre className="event-content">{JSON.stringify(last.content, null, 2)}</pre>
        </>
      ) : (
        <p className="muted">{none}</p>
      )}
    </section>
  );
}

/** What the CRM adds to each message. */
const TECHNICAL = [
  "_event_id",
  "_integrated_at",
  "_sender",
  "_contract_id",
  "_contract_version",
  "_method",
  "_source",
];

/** What a message holds: what its contract says, then what the CRM adds to it. */
function MethodContent({
  service: { contract, identifiers },
  method,
  kind,
}: {
  service: WebhookExposed;
  method: string;
  kind: string;
}) {
  const identifying = identifiers[method];
  const example = useExample(kind);
  const sections = useMemo(() => sectionsOf(contract, method), [contract, method]);
  const fields = sections.flatMap(({ rows }) => rows);
  return (
    <div className="stack tight event-details">
      <section>
        <h3>{t.journal.content}</h3>
        <div className="scroll">
          <table className="inner-table">
            <thead>
              <tr>
                <th scope="col">{t.journal.field}</th>
                <th scope="col">{t.common.type}</th>
                <th scope="col">{t.common.required}</th>
              </tr>
            </thead>
            <tbody>
              {fields.map(({ path, field, required }) => (
                <tr key={path}>
                  <th scope="row">
                    <code>{path}</code>
                  </th>
                  <td>{typeOf(field.shape)}</td>
                  <td>{required ? t.common.yes : t.common.no}</td>
                </tr>
              ))}
              {identifying &&
                (identifying.shorten ? ["_external_id", "_external_id_full"] : ["_external_id"]).map(
                  (name) => (
                    <tr key={name}>
                      <th scope="row">
                        <code>{name}</code>
                      </th>
                      <td colSpan={2} className="muted">
                        {name === "_external_id"
                          ? t.journal.identified(identifying.expression)
                          : t.journal.identifiedFull}{" "}
                        {identifying.personal && (
                          <span className="chip to-change">{t.webhooks.personal}</span>
                        )}
                      </td>
                    </tr>
                  ),
                )}
              {TECHNICAL.map((name) => (
                <tr key={name}>
                  <th scope="row">
                    <code>{name}</code>
                  </th>
                  <td colSpan={2} className="muted">
                    {t.journal.technical}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </section>
      {example.data === undefined ? (
        example.error ? (
          <LoadFailure error={example.error} retry={() => void example.refetch()} />
        ) : (
          <Loading />
        )
      ) : (
        <Example
          title={t.journal.lastMessage}
          none={t.journal.noMessage}
          last={example.data}
        />
      )}
    </div>
  );
}
