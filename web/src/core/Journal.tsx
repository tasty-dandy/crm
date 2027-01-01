import { useInfiniteQuery, useQuery } from "@tanstack/react-query";
import { type ReactNode, useContext, useId, useState } from "react";
import { Link, NavLink, useParams, useSearchParams } from "react-router";
import type { Author } from "../api/types/Author.ts";
import type { EventObject } from "../api/types/EventObject.ts";
import type { Handling } from "../api/types/Handling.ts";
import type { IncomingSource } from "../api/types/IncomingSource.ts";
import type { IncomingTold } from "../api/types/IncomingTold.ts";
import type { JournalDetail } from "../api/types/JournalDetail.ts";
import type { JournalEvent } from "../api/types/JournalEvent.ts";
import type { JsonValue } from "../api/types/serde_json/JsonValue.ts";
import type { SentEvent } from "../api/types/SentEvent.ts";
import type { Title } from "../api/types/Title.ts";
import { ApiError } from "../api/error.ts";
import { t } from "../i18n/index.ts";
import { named, ownName, titleText } from "../i18n/names.ts";
import { actorName, authorOf, originOf } from "../modules/records/changes.ts";
import { useApplicationEvents } from "../modules/events/queries.ts";
import { servicePage } from "../modules/webhooks/queries.ts";
import { faultsOf } from "../modules/webhooks/reception.ts";
import { useStructure } from "../modules/schemas/objects/queries.ts";
import { useSchemas } from "../modules/schemas/queries.ts";
import { valueText } from "../modules/schemas/values.ts";
import { BackLink, Button, LoadFailure, Loading, usePageTitle } from "../ui/controls.tsx";
import { calendarDate, list, moment, timeOf, wholeDayOf } from "../ui/format.ts";
import { Icon } from "../ui/Icon.tsx";
import { number } from "../i18n/words.ts";
import { IconTile } from "../ui/tiles.tsx";
import { identifierProblem, type StepError, stepProblem } from "./incoming.ts";
import { eventName, lookOf, nameOr, told } from "./events.ts";
import { Modules, useTellingModules } from "./module.ts";
import { useTenant } from "./tenant.ts";

const PAGE = 50;
const PERIODS = ["1", "7", "30", "90"];
const USUAL = "7";
const ALWAYS = "tout";
/** Name of each filter in the address, and on the server. */
const FILTERS = { objet: "object", evenement: "event", auteur: "actor" } as const;
/** What other programs send. */
export const INCOMING = "incoming";
/** The same, for these only. */
const INCOMING_FILTERS = {
  expediteur: "sender",
  contrat: "contract",
  version: "version",
  methode: "method",
} as const;

export function useEventCatalogue() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: ["event-catalogue", tenant.id],
    queryFn: () => api<EventObject[]>("GET", "/events/catalogue"),
    staleTime: Infinity,
    enabled: tenant.is_admin,
  });
}

/** Title and views of the events. Only for administrators. */
export function EventViews({ children }: { children: ReactNode }) {
  usePageTitle(t.journal.title);
  const { tenant, path } = useTenant();
  // The settings around already say whom they are for.
  if (!tenant.is_admin) return null;
  return (
    <>
      <nav className="row views" aria-label={t.journal.tabs}>
        <NavLink className="chip" to={path("reglages/evenements")} end>
          {t.journal.journal}
        </NavLink>
        <NavLink className="chip" to={path("reglages/evenements/possibles")}>
          {t.journal.possible}
        </NavLink>
        <NavLink className="chip" to={path("reglages/evenements/a-venir")}>
          {t.coming.tab}
        </NavLink>
      </nav>
      {children}
    </>
  );
}

/** All that happened, the latest first. The filters are kept in the address. */
export function Journal() {
  return (
    <EventViews>
      <Events />
    </EventViews>
  );
}

function Events() {
  const { tenant, api } = useTenant();
  const [params, setParams] = useSearchParams();
  const catalogue = useEventCatalogue().data ?? [];
  const authors = useQuery({
    queryKey: [tenant.id, "events", "authors"],
    queryFn: () => api<Author[]>("GET", "/events/authors"),
  });
  const asked = params.get("periode") ?? USUAL;
  const period = asked === ALWAYS || PERIODS.includes(asked) ? asked : USUAL;
  const query = new URLSearchParams({ limit: String(PAGE) });
  const ofMessages = Object.entries(INCOMING_FILTERS);
  const messages =
    params.get("objet") === INCOMING || ofMessages.some(([name]) => params.has(name));
  for (const [name, server] of [...Object.entries(FILTERS), ...ofMessages]) {
    const value = params.get(name);
    if (value) query.set(server, value);
  }
  if (period !== ALWAYS) query.set("days", period);
  const events = useInfiniteQuery({
    queryKey: [tenant.id, "events", query.toString()],
    queryFn: ({ pageParam }) => {
      const page = new URLSearchParams(query);
      if (pageParam) page.set("before", pageParam);
      return api<JournalEvent[]>("GET", `/events?${page}`);
    },
    initialPageParam: null as string | null,
    // What they are about is known a moment after they are received.
    refetchInterval: ({ state }) =>
      state.data?.pages.flat().some(({ incoming }) => incoming?.identifying || incoming?.processing) ? 2000 : false,
    getNextPageParam: (page) => (page.length === PAGE ? page.at(-1)!.id : null),
  });

  const sources =
    useQuery({
      queryKey: [tenant.id, "events", "incoming"],
      queryFn: () => api<IncomingSource[]>("GET", "/events/incoming"),
      enabled: messages,
    }).data ?? [];
  const known = (values: (string | null)[]) =>
    [...new Set(values)]
      .filter((value) => value !== null)
      .toSorted((a, b) => a.localeCompare(b))
      .map((value): [string, string] => [value, value]);

  const own = useApplicationEvents().data?.own ?? [];

  const object = params.get("objet") ?? "";
  const shown = object ? catalogue.filter(({ name }) => name === object) : catalogue;
  const set = (name: string, value: string) =>
    setParams((current) => {
      if (value) current.set(name, value);
      else current.delete(name);
      const event = current.get("evenement");
      if (name === "objet" && value && event && !event.startsWith("event.") && !event.startsWith(`${value}.`)) {
        current.delete("evenement");
      }
      if (name === "objet" && value !== INCOMING) {
        for (const [filter] of ofMessages) current.delete(filter);
      }
      return current;
    });
  const select = (name: string, label: string, any: string, options: [string, string][]) => {
    const value = params.get(name) ?? "";
    // One that is no longer known still filters.
    const known = !value || options.some(([option]) => option === value);
    return (
      <select aria-label={label} value={value} onChange={(event) => set(name, event.target.value)}>
        <option value="">{any}</option>
        {!known && <option value={value}>{value}</option>}
        {options.map(([option, text]) => (
          <option key={option} value={option}>
            {text}
          </option>
        ))}
      </select>
    );
  };
  const all = events.data?.pages.flat();
  return (
    <>
      <search className="row events-filters">
        {select(
          "objet",
          t.journal.object,
          t.journal.anyObject,
          [
            ...catalogue.map(({ name, names }): [string, string] => [name, ownName(names)]),
            [INCOMING, t.journal.incoming],
          ],
        )}
        {select(
          "evenement",
          t.journal.event,
          t.journal.anyEvent,
          [
            // They can be about any record.
            ...own.map(({ key, labels }): [string, string] => [`event.${key}`, named(labels)]),
            ...shown.flatMap((of) =>
              of.events.map(({ name, names }): [string, string] => [
                name,
                object ? ownName(names) : `${ownName(of.names)}${t.common.colon}${ownName(names)}`,
              ]),
            ),
          ],
        )}
        {select(
          "auteur",
          t.journal.author,
          t.journal.anyAuthor,
          (authors.data ?? []).map(({ actor, name }) => [actor, actorName(actor, name)]),
        )}
        <select
          aria-label={t.journal.period}
          value={period}
          onChange={(event) => set("periode", event.target.value)}
        >
          {PERIODS.map((days) => (
            <option key={days} value={days}>
              {days === "1" ? t.journal.today : t.journal.days(Number(days))}
            </option>
          ))}
          <option value={ALWAYS}>{t.journal.always}</option>
        </select>
        {messages && (
          <>
            {select(
              "expediteur",
              t.journal.sender,
              t.journal.anySender,
              known(sources.map(({ sender }) => sender)),
            )}
            {select(
              "contrat",
              t.journal.contract,
              t.journal.anyContract,
              known(sources.map(({ contract_id }) => contract_id)),
            )}
            {select(
              "version",
              t.journal.version,
              t.journal.anyVersion,
              known(sources.map(({ contract_version }) => contract_version)),
            )}
            {select(
              "methode",
              t.journal.method,
              t.journal.anyMethod,
              known(sources.map(({ method }) => method)),
            )}
          </>
        )}
      </search>
      {!all ? (
        events.error ? (
          <LoadFailure error={events.error} retry={() => void events.refetch()} />
        ) : (
          <Loading />
        )
      ) : all.length === 0 ? (
        <div className="card centered">
          <h2>{t.journal.none}</h2>
          <p className="muted">{t.journal.noneHelp}</p>
          <Button onClick={() => setParams({ periode: ALWAYS })}>{t.journal.clear}</Button>
        </div>
      ) : (
        byDay(all).map(({ day, events }) => (
          <section key={day} className="stack tight" aria-label={day}>
            <h2 className="day">{day}</h2>
            <ol className="card events">
              {events.map((event) => (
                <EventRow key={event.id} event={event} />
              ))}
            </ol>
          </section>
        ))
      )}
      {events.hasNextPage && (
        <Button busy={events.isFetchingNextPage} onClick={() => void events.fetchNextPage()}>
          {t.journal.older}
        </Button>
      )}
    </>
  );
}

function byDay(events: JournalEvent[]) {
  const days: { day: string; events: JournalEvent[] }[] = [];
  for (const event of events) {
    const day = wholeDayOf(event.occurred_at);
    if (days.at(-1)?.day === day) days.at(-1)!.events.push(event);
    else days.push({ day, events: [event] });
  }
  return days;
}

function State({ of }: { of: Handling | null }) {
  if (!of) return <span className="chip customer">{t.journal.handled}</span>;
  return <span className={`chip ${of === "failed" ? "stop" : "prospect"}`}>{t.journal[of]}</span>;
}

/** What kind of data it is, and whether it can be used. */
function MessageTags({ told }: { told: IncomingTold | null }) {
  if (!told) return null;
  return (
    <>
      <span className="chip module">{t.journal.incoming}</span>{" "}
      {told.error && <span className="chip stop">{t.journal.inError}</span>}
      {told.identifying && <span className="chip inactive">{t.journal.identifying}</span>}
      {told.processing && !told.identifying && (
        <span className="chip inactive">{t.journal.processing}</span>
      )}
      {told.processed && <span className="chip customer">{t.journal.processed}</span>}
    </>
  );
}

function EventRow({ event }: { event: JournalEvent }) {
  const [open, setOpen] = useState(false);
  const { path } = useTenant();
  const look = lookOf(event.object_type, useContext(Modules));
  const origin = originOf(event);
  const details = useId();
  const name = eventName(event);
  return (
    <li>
      <div className="event opens">
        <time dateTime={event.occurred_at}>{timeOf(event.occurred_at)}</time>
        <IconTile icon={look.icon} color={look.color} />
        <div className="lines">
          <span>
            <strong>{name}</strong> {event.handling && <State of={event.handling} />}
            <MessageTags told={event.incoming} />
          </span>
          {event.title &&
            (look.path && event.object_id ? (
              <Link to={path(look.path(event.object_id))}>{titleText(event.title)}</Link>
            ) : (
              <span>{titleText(event.title)}</span>
            ))}
        </div>
        <div className="lines author">
          <span>{authorOf(event)}</span>
          {origin && <small className="muted">{t.records.following(origin)}</small>}
        </div>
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
      <div id={details}>{open && <Details id={event.id} />}</div>
    </li>
  );
}

/** An event alone, at its own address. */
export function JournalEntry() {
  const { id } = useParams();
  const { path } = useTenant();
  return (
    <EventViews>
      <BackLink to={path("reglages/evenements")}>{t.journal.all}</BackLink>
      <Entry key={id} id={id!} />
    </EventViews>
  );
}

function useDetail(id: string) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "events", "one", id],
    queryFn: () => api<JournalDetail>("GET", `/events/${encodeURIComponent(id)}`),
    // What it is about is known a moment after it is received.
    refetchInterval: ({ state }) => (state.data?.incoming?.identifying || state.data?.incoming?.processing ? 2000 : false),
  });
}

function Entry({ id }: { id: string }) {
  const { path } = useTenant();
  const modules = useContext(Modules);
  const detail = useDetail(id);
  const event = detail.data;
  if (!event) {
    if (detail.error instanceof ApiError && [404, 422].includes(detail.error.status)) {
      return <h2>{t.journal.unknown}</h2>;
    }
    return detail.error ? (
      <LoadFailure error={detail.error} retry={() => void detail.refetch()} />
    ) : (
      <Loading />
    );
  }
  const look = lookOf(event.object_type, modules);
  const origin = originOf(event);
  return (
    <div className="card stack">
      <div className="row">
        <IconTile icon={look.icon} color={look.color} size="medium" />
        <div className="lines">
          <h2>{eventName(event)}</h2>
          <span>
            <MessageTags told={event.incoming} />
          </span>
          {event.title &&
            (look.path && event.object_id ? (
              <Link to={path(look.path(event.object_id))}>{titleText(event.title)}</Link>
            ) : (
              <span>{titleText(event.title)}</span>
            ))}
          <span className="muted">
            <time dateTime={event.occurred_at}>{moment(event.occurred_at)}</time> · {authorOf(event)}
            {origin && ` · ${t.records.following(origin)}`}
          </span>
        </div>
      </div>
      <Details id={id} />
    </div>
  );
}

function Related({
  event,
  state,
  said = (event) => event,
}: {
  event: JournalEvent;
  state?: boolean;
  /** What the link says of it. */
  said?: (event: string) => string;
}) {
  const { path } = useTenant();
  return (
    <li className="row">
      {state && <State of={event.handling} />}
      <Link to={path(`reglages/evenements/${event.id}`)}>
        {said(eventName(event) + (event.title ? `, ${titleText(event.title)}` : ""))}
      </Link>
    </li>
  );
}

/** What an event that the company made held, in the words of the day when it was sent. */
function Sent({ sent }: { sent: SentEvent }) {
  const text = (kind: string, value: JsonValue): string => {
    if (Array.isArray(value)) return value.map((one) => text(kind, one)).join(", ");
    if (typeof value === "boolean") return value ? t.common.yes : t.common.no;
    if (typeof value === "number") return number(value);
    return kind === "date" ? calendarDate(String(value)) : String(value);
  };
  return (
    <section>
      <h3>{t.events.sentWith}</h3>
      <div className="scroll">
        <table className="inner-table">
          <tbody>
            {sent.fields.map(({ key, labels, type, chosen }) => {
              const value = sent.values[key];
              return (
                <tr key={key}>
                  <th scope="row">{named(labels)}</th>
                  <td>
                    {value === undefined || value === null ? (
                      <span className="muted">{t.records.empty}</span>
                    ) : chosen.length > 0 ? (
                      chosen.map(named).join(", ")
                    ) : (
                      text(type, value)
                    )}
                  </td>
                </tr>
              );
            })}
            <tr>
              <th scope="row">{t.events.from}</th>
              <td>{t.events.module(named(sent.module.labels))}</td>
            </tr>
            <tr>
              <th scope="row">{t.events.sentBy}</th>
              <td>{t.events.module(named(sent.sent_by.labels))}</td>
            </tr>
          </tbody>
        </table>
      </div>
    </section>
  );
}

/** What another program sent, and why nothing can be done with it, if so. */
function Message({
  told,
  content,
  stuckOn,
}: {
  told: IncomingTold;
  content: JsonValue;
  stuckOn: Title | null;
}) {
  const { path } = useTenant();
  const { errors } = t.journal;
  const { error } = told;
  const { missing, type } = faultsOf(error);
  const unidentified = error && identifierProblem(error);
  const field = (name: string) => {
    const value = typeof content === "object" && !Array.isArray(content) ? content?.[name] : null;
    return typeof value === "string" ? value : null;
  };
  const identifier = field("_external_id");
  const full = field("_external_id_full");
  return (
    <>
      {error && (
        <section>
          <h3>{t.journal.why}</h3>
          <ul>
            {error.reason === "method_missing" && <li>{errors.method_missing}</li>}
            {error.reason === "method_unknown" && <li>{errors.method_unknown(error.method)}</li>}
            {error.reason === "unchecked" && <li>{errors.unchecked}</li>}
            {unidentified && <li>{unidentified}</li>}
            {error.reason === "step" && <StepProblem error={error} stuckOn={stuckOn} />}
            {error.reason === "identifier_taken" && (
              <li>
                <Link to={path(`reglages/evenements/${error.event_id}`)}>{t.journal.identifiedFirst}</Link>
              </li>
            )}
            {missing.length > 0 && <li>{errors.missing(list(missing))}</li>}
            {type.length > 0 && <li>{errors.type(list(type))}</li>}
          </ul>
        </section>
      )}
      {(identifier || full) && (
        <section>
          <h3>{t.journal.identifier}</h3>
          <ul>
            {identifier && (
              <li>
                <code className="event-identifier">{identifier}</code>{" "}
                {told.identifier_personal && (
                  <span className="chip to-change">{t.webhooks.personal}</span>
                )}
              </li>
            )}
            {full && (
              <li>
                {t.journal.identifiedFull}
                {t.common.colon}
                <code className="event-identifier">{full}</code>
              </li>
            )}
          </ul>
        </section>
      )}
      <section>
        <h3>{t.journal.message}</h3>
        {content === null ? (
          <p className="muted">{t.journal.erased}</p>
        ) : (
          <pre className="event-content">{JSON.stringify(content, null, 2)}</pre>
        )}
        <p>
          <Link to={path(servicePage(told.service_id))}>{t.journal.service}</Link>
        </p>
      </section>
    </>
  );
}

/** The step of its transaction that failed, with the names of today. */
function StepProblem({ error, stuckOn }: { error: StepError; stuckOn: Title | null }) {
  const { path } = useTenant();
  const modules = useContext(Modules);
  const structure = useStructure().data;
  const schema = (useSchemas().data ?? []).find(({ target }) => target === error.table);
  const table = structure?.tables.find(({ target }) => target === error.table);
  const { failure } = error;
  const names = {
    table: table ? ownName(table.names) : null,
    field: (key: string) => {
      const own = schema?.fields.find((one) => one.key === key);
      return own ? named(own.labels) : key === "name" ? t.common.name : key;
    },
    record: stuckOn && titleText(stuckOn),
  };
  const to = failure.why === "archived" && lookOf(failure.object, modules).path?.(failure.id);
  return (
    <>
      <li>{stepProblem(error, names)}</li>
      {to && (
        <li>
          <Link to={path(to)}>{t.journal.stuckOn}</Link>
        </li>
      )}
      <li>{t.journal.nothingKept}</li>
    </>
  );
}

function Details({ id }: { id: string }) {
  const detail = useDetail(id);
  const schemas = useSchemas();
  const modules = useTellingModules();
  const event = detail.data;
  const failure = detail.error ?? schemas.error;
  if (!event || !schemas.data) {
    return failure ? (
      <LoadFailure
        error={failure}
        retry={() => {
          void detail.refetch();
          void schemas.refetch();
        }}
      />
    ) : (
      <Loading />
    );
  }
  const look = lookOf(event.object_type, modules);
  const whole = { title: event.title, fields: event.changes };
  const changes = event.changes.map((change) =>
    told(
      change,
      look,
      schemas.data,
      (field, value) => valueText(field, value, schemas.data),
      whole,
    ),
  );
  return (
    <div className="stack tight event-details">
      {event.cause && (
        <section>
          <h3>{t.journal.becauseOf}</h3>
          <ul>
            <Related event={event.cause} />
          </ul>
        </section>
      )}
      {event.object_id && (
        <section>
          <h3>{t.journal.previous}</h3>
          {event.previous ? (
            <ul>
              <Related event={event.previous} said={t.journal.seePrevious} />
            </ul>
          ) : (
            <p className="muted">{t.journal.firstOne}</p>
          )}
        </section>
      )}
      {event.incoming && <Message told={event.incoming} content={event.received} stuckOn={event.stuck_on} />}
      {event.sent && <Sent sent={event.sent} />}
      {((!event.sent && !event.incoming) || changes.length > 0) && (
      <section>
        <h3>{t.journal.changed}</h3>
        {changes.length === 0 ? (
          <p className="muted">{t.journal.nothingChanged}</p>
        ) : (
          <div className="scroll">
            <table className="inner-table">
              <thead>
                <tr>
                  <th scope="col">{t.journal.field}</th>
                  <th scope="col">{t.journal.before}</th>
                  <th scope="col">{t.journal.after}</th>
                </tr>
              </thead>
              <tbody>
                {changes.map(({ label, before, after }, index) => (
                  // Several rows of a same part have the same names.
                  // oxlint-disable-next-line react/no-array-index-key
                  <tr key={index}>
                    <th scope="row">{label}</th>
                    <td>{before ?? <span className="muted">{t.records.empty}</span>}</td>
                    <td>{after ?? <span className="muted">{t.records.empty}</span>}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </section>
      )}
      <section>
        <h3>{t.journal.ledTo}</h3>
        {event.led_to.length + event.reactions.length === 0 ? (
          <p className="muted">{t.journal.nothing}</p>
        ) : (
          <ul className="stack tight">
            {event.reactions.map((reaction) => (
              <li key={reaction.listener} className="row">
                <State of={reaction.handling} />
                {nameOr(reaction.listener_names, reaction.listener)}
              </li>
            ))}
            {event.led_to.map((other) => (
              <Related key={other.id} event={other} state />
            ))}
          </ul>
        )}
      </section>
      <section>
        <h3>{t.journal.stored}</h3>
        <ul className="muted">
          {event.tables.map(({ table, action, count }) => (
            <li key={`${table} ${action}`}>
              <code>{table}</code> {t.journal.rows[action as keyof typeof t.journal.rows](count)}
            </li>
          ))}
          <li>
            <code>{event.event}</code> · {t.journal.operation(event.operation_id)}
          </li>
        </ul>
      </section>
    </div>
  );
}
