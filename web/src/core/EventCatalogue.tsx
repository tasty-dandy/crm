import { useQuery } from "@tanstack/react-query";
import { useContext, useState } from "react";
import { Link } from "react-router";
import type { EventObject } from "../api/types/EventObject.ts";
import { t } from "../i18n/index.ts";
import { ownName } from "../i18n/names.ts";
import { LoadFailure, Loading } from "../ui/controls.tsx";
import { list } from "../ui/format.ts";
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
  const { path } = useTenant();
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
        {object.events.map((event) => {
          const count = counts[event.name] ?? 0;
          const journal = new URLSearchParams({ evenement: event.name, periode: "30" });
          return (
            <li key={event.name}>
              <div className="lines">
                <span>{ownName(event.names)}</span>
                {event.related.length > 0 && (
                  <small className="muted">
                    {t.journal.alsoGives(list(event.related.map(nameOf)))}
                  </small>
                )}
              </div>
              <code className="muted">{event.name}</code>
              {count > 0 ? (
                <Link to={path(`reglages/evenements?${journal}`)}>{t.journal.times(count)}</Link>
              ) : (
                <span className="muted">{t.journal.never}</span>
              )}
            </li>
          );
        })}
      </ul>
      <p className="muted">{t.journal.gives(list(fields))}</p>
    </section>
  );
}
