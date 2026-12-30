import { useQuery } from "@tanstack/react-query";
import { useContext, useId, useState } from "react";
import { Link } from "react-router";
import type { EventChoice } from "../api/types/EventChoice.ts";
import type { EventExample } from "../api/types/EventExample.ts";
import type { EventObject } from "../api/types/EventObject.ts";
import { t } from "../i18n/index.ts";
import { named, ownName } from "../i18n/names.ts";
import { useSchemas } from "../modules/schemas/queries.ts";
import { LoadFailure, Loading } from "../ui/controls.tsx";
import { list, moment } from "../ui/format.ts";
import { Icon } from "../ui/Icon.tsx";
import { IconTile } from "../ui/tiles.tsx";
import { lookOf } from "./events.ts";
import { EventViews, useEventCatalogue } from "./Journal.tsx";
import { Modules } from "./module.ts";
import { plain, searched } from "./eventSearch.ts";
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
  const failure = catalogue.error ?? counts.error;
  if (!catalogue.data || !counts.data) {
    return failure ? (
      <LoadFailure
        error={failure}
        retry={() => {
          void catalogue.refetch();
          void counts.refetch();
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
      {found.length === 0 && <output>{t.journal.noMatch}</output>}
      {found.map((object) => (
        <ObjectCard key={object.name} object={object} all={catalogue.data} counts={counts.data} />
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

interface EventProps {
  event: EventChoice;
  object: EventObject;
  /** Names of the other objects given with it. */
  related: string[];
  count: number;
}

function PossibleEvent({ event, object, related, count }: EventProps) {
  const { path } = useTenant();
  const [open, setOpen] = useState(false);
  const details = useId();
  const name = ownName(event.names);
  const journal = new URLSearchParams({ evenement: event.name, periode: "30" });
  return (
    <li>
      <div className="possible-event opens">
        <div className="lines">
          <span>{name}</span>
          {related.length > 0 && (
            <small className="muted">{t.journal.alsoGives(list(related))}</small>
          )}
        </div>
        <code className="muted">{event.name}</code>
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
      <div id={details}>{open && <Content event={event.name} object={object} />}</div>
    </li>
  );
}

/** What is given to whatever reacts to an event: its fields, then a real one. */
function Content({ event, object }: { event: string; object: EventObject }) {
  const { tenant, api, path } = useTenant();
  const schemas = useSchemas();
  const example = useQuery({
    queryKey: [tenant.id, "events", "example", event],
    queryFn: () => api<EventExample | null>("GET", `/events/catalogue/${event}`),
  });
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
      <section>
        <h3>{t.journal.example}</h3>
        {last ? (
          <>
            <p>
              <time dateTime={last.occurred_at}>{moment(last.occurred_at)}</time> ·{" "}
              <Link to={path(`reglages/evenements/${last.id}`)}>{t.journal.inJournal}</Link>
            </p>
            <pre className="event-content">{JSON.stringify(last.content, null, 2)}</pre>
          </>
        ) : (
          <p className="muted">{t.journal.noExample}</p>
        )}
      </section>
    </div>
  );
}
