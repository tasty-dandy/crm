/** All that will leave by itself, the nearest first. Each block tells what it planned. */
import { useInfiniteQuery, useQuery } from "@tanstack/react-query";
import { useContext, useId, useState } from "react";
import { Link, useSearchParams } from "react-router";
import type { ComingChoices } from "../api/types/ComingChoices.ts";
import type { ComingEvent } from "../api/types/ComingEvent.ts";
import type { ComingEvents } from "../api/types/ComingEvents.ts";
import { t } from "../i18n/index.ts";
import { named, ownName, titleText } from "../i18n/names.ts";
import { enumeration } from "../i18n/words.ts";
import { useApplicationEvents } from "../modules/events/queries.ts";
import { Button, LoadFailure, Loading } from "../ui/controls.tsx";
import { nearDate, timeOf } from "../ui/format.ts";
import { Icon } from "../ui/Icon.tsx";
import { IconTile } from "../ui/tiles.tsx";
import { byDay, isLate } from "./comingDays.ts";
import { lookOf } from "./events.ts";
import { EventViews, useEventCatalogue } from "./Journal.tsx";
import { type ComingTold, Modules } from "./module.ts";
import { useTenant } from "./tenant.ts";
import { cityOf, todayIn } from "./timezones.ts";

/** How often the first page is read again: what left is no longer there. */
const MINUTE = 60_000;
/** Name of each filter in the address, and on the server. */
const FILTERS = { objet: "object", evenement: "event" } as const;

export function Coming() {
  return (
    <EventViews>
      <Departures />
    </EventViews>
  );
}

/** What can be asked for: only what is planned. */
function useChoices() {
  const { tenant, api } = useTenant();
  const choices = useQuery({
    queryKey: [tenant.id, "coming", "choices"],
    queryFn: () => api<ComingChoices>("GET", "/events/coming/choices"),
    refetchOnMount: "always",
  }).data;
  const catalogue = useEventCatalogue().data ?? [];
  const own = useApplicationEvents().data?.own ?? [];
  const modules = useContext(Modules);
  const names: Record<string, string> = Object.fromEntries([
    ...own.map(({ key, labels }) => [`event.${key}`, named(labels)]),
    ...modules.flatMap(({ coming }) =>
      Object.values(coming ?? {}).flatMap(({ events }) => Object.entries(events?.() ?? {})),
    ),
  ]);
  const objects = (choices?.objects ?? []).map((name): [string, string] => {
    const object = catalogue.find((one) => one.name === name);
    return [name, object ? ownName(object.names) : name];
  });
  const events = (choices?.events ?? []).map((name): [string, string] => [name, names[name] ?? name]);
  return { objects, events };
}

function Departures() {
  const { tenant, api } = useTenant();
  const [params, setParams] = useSearchParams();
  const choices = useChoices();
  const query = new URLSearchParams();
  for (const [name, server] of Object.entries(FILTERS)) {
    const value = params.get(name);
    if (value) query.set(server, value);
  }
  const coming = useInfiniteQuery({
    queryKey: [tenant.id, "coming", query.toString()],
    queryFn: ({ pageParam }) => {
      const page = new URLSearchParams(query);
      if (pageParam) page.set("after", pageParam);
      return api<ComingEvents>("GET", `/events/coming?${page}`);
    },
    initialPageParam: null as string | null,
    getNextPageParam: ({ next }) => next,
    refetchOnMount: "always",
    refetchInterval: ({ state }) => (state.data?.pages.length === 1 ? MINUTE : false),
  });
  const set = (name: string, value: string) =>
    setParams((current) => {
      if (value) current.set(name, value);
      else current.delete(name);
      return current;
    });
  const select = (name: string, label: string, any: string, options: [string, string][]) => {
    const value = params.get(name) ?? "";
    // What just left still filters.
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
  const pages = coming.data?.pages;
  const now = new Date(coming.dataUpdatedAt);
  return (
    <>
      <search className="row events-filters">
        {select("objet", t.journal.object, t.journal.anyObject, choices.objects)}
        {select("evenement", t.journal.event, t.journal.anyEvent, choices.events)}
      </search>
      {pages?.[0]?.held && <p className="banner plain">{t.coming.held}</p>}
      {!pages ? (
        coming.error ? (
          <LoadFailure error={coming.error} retry={() => void coming.refetch()} />
        ) : (
          <Loading />
        )
      ) : pages[0]!.items.length === 0 ? (
        query.size > 0 ? (
          <div className="card centered">
            <h2>{t.coming.none}</h2>
            <p className="muted">{t.coming.noneHelp}</p>
            <Button onClick={() => setParams({})}>{t.journal.clear}</Button>
          </div>
        ) : (
          <div className="card centered">
            <h2>{t.coming.empty}</h2>
            <p className="muted">{t.coming.emptyHelp}</p>
          </div>
        )
      ) : (
        <>
          {byDay(pages).map(({ day, timezone, events }) => {
            const title = nearDate(day, todayIn(timezone, now));
            return (
              <section key={events[0]!.id} className="stack tight" aria-label={title}>
                <h2 className="day">{title}</h2>
                <ol className="card events coming">
                  {events.map((event) => (
                    <Row
                      key={event.id}
                      event={event}
                      company={pages[0]!.timezone}
                      late={isLate(event, now)}
                    />
                  ))}
                </ol>
              </section>
            );
          })}
          {coming.hasNextPage && (
            <Button busy={coming.isFetchingNextPage} onClick={() => void coming.fetchNextPage()}>
              {t.coming.more}
            </Button>
          )}
          <p className="banner info">{t.coming.help}</p>
        </>
      )}
    </>
  );
}

function Row({ event, company, late }: { event: ComingEvent; company: string; late: boolean }) {
  const [open, setOpen] = useState(false);
  const { path } = useTenant();
  const modules = useContext(Modules);
  const details = useId();
  const look = lookOf(event.setting ?? event.object_type ?? "", modules);
  const foreseen = modules.flatMap(({ coming }) => (event.setting && coming?.[event.setting]) || []);
  const told = foreseen[0]?.tell(event);
  const title = told?.title ?? named(event.labels);
  const record = event.title ? titleText(event.title) : t.coming.gone;
  const toRecord = event.object_type && lookOf(event.object_type, modules).path;
  const setting = event.setting_id ? look.path?.(event.setting_id) : undefined;
  const zone = event.timezone === company ? undefined : t.dates.inZone(cityOf(event.timezone));
  return (
    <li className={open ? "open" : undefined}>
      <div className="event opens">
        <time dateTime={event.due_at}>{timeOf(event.leaves)}</time>
        <IconTile icon={look.icon} color={look.color} />
        <div className="lines">
          <span>
            <strong>{title}</strong> {late && <span className="chip prospect">{t.coming.late}</span>}
          </span>
          {toRecord && !event.gone ? (
            <Link to={path(toRecord(event.object_id))}>{record}</Link>
          ) : (
            <span>{record}</span>
          )}
          {event.gone && event.title && <small className="muted">{t.coming.gone}</small>}
        </div>
        <div className="lines author">
          {told && <span>{told.source}</span>}
          <small className="muted">{[told?.delay, zone].filter(Boolean).join(" · ")}</small>
        </div>
        <button
          type="button"
          className="button square opener"
          aria-label={t.coming.open(title, record)}
          aria-expanded={open}
          aria-controls={details}
          onClick={() => setOpen(!open)}
        >
          <Icon name={open ? "down" : "right"} />
        </button>
      </div>
      <div id={details}>
        {open && <Details event={event} told={told} setting={setting && path(setting)} />}
      </div>
    </li>
  );
}

function Details({
  event,
  told,
  setting,
}: {
  event: ComingEvent;
  told: ComingTold | undefined;
  /** Address of what had it planned, if it is still there. */
  setting: string | undefined;
}) {
  const texts = t.coming;
  return (
    <dl className="event-details coming-details">
      {told && (
        <>
          <dt>{texts.because}</dt>
          <dd>{told.because}</dd>
        </>
      )}
      {told?.onlyIf && (
        <>
          <dt>{texts.onlyIf}</dt>
          <dd>{told.onlyIf}</dd>
        </>
      )}
      <dt>{texts.time}</dt>
      <dd>{texts.at(timeOf(event.leaves), cityOf(event.timezone))}</dd>
      {told && (
        <>
          <dt>{texts.launches}</dt>
          <dd>{told.launches.length > 0 ? enumeration(told.launches) : texts.launchesNothing}</dd>
          <dt>{texts.setIn}</dt>
          <dd>{setting ? <Link to={setting}>{told.setIn}</Link> : told.setIn}</dd>
        </>
      )}
    </dl>
  );
}
