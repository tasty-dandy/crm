import { useContext, useState } from "react";
import { Link } from "react-router";
import type { Event } from "../../api/types/Event.ts";
import { useBlockTitle } from "../../core/block.ts";
import { Modules, type ToldProps } from "../../core/module.ts";
import { SentValues } from "../../core/SentValues.tsx";
import { Button, LoadFailure, Loading } from "../../ui/controls.tsx";
import { moment } from "../../ui/format.ts";
import { IconTile } from "../../ui/tiles.tsx";
import { authorOf, type Line, originOf, toldOnce } from "./changes.ts";
import { overrideLine } from "../refusals/told.ts";
import { changeLine, shownLine } from "../schemas/told.ts";
import { ToRecord } from "../schemas/FieldText.tsx";
import { useObjects } from "../relations/queries.ts";
import { useRelationLine } from "../relations/useRelationLine.ts";
import type { RecordKind } from "./kind.ts";
import { Made } from "./Made.tsx";
import { useHistory, useSources } from "./queries.ts";
import { t } from "../../i18n/index.ts";
import { ownName } from "../../i18n/names.ts";

interface Props {
  kind: RecordKind<string>;
  id: string;
  /** Time at which the record is shown, unless it is now. */
  at: string | null;
  describe: (event: Event) => Line;
}

export function History({ kind, id, at, describe }: Props) {
  const [all, setAll] = useState(true);
  const comes = (useSources(kind, id).data?.from.length ?? 0) > 0;
  const history = useHistory(kind, id, all);
  const events = history.data && toldOnce(history.data.pages.flat());
  const relationLine = useRelationLine(id, events);
  const title = useBlockTitle(t.records.history);
  const texts = t.records.sources;
  const last = events?.find(({ of }) => !of);
  return (
    <section className="card stack">
      <h2>{title}</h2>
      {events ? (
        <ol className="timeline">
          {events.map((event) => {
            const common = overrideLine(event) ?? shownLine(event) ?? changeLine(event);
            const line = common ?? (event.of ? null : (relationLine(event) ?? describe(event)));
            // After the latest change, the record is as it is now.
            const past = event !== last && !event.of && event.occurred_at !== at;
            const shown = { event, past, tells: all && comes };
            return line ? (
              <Happened key={event.id} {...shown} line={line} />
            ) : (
              <Elsewhere key={event.id} event={event}>
                {(line) => <Happened {...shown} line={line} />}
              </Elsewhere>
            );
          })}
        </ol>
      ) : history.error ? (
        <LoadFailure error={history.error} retry={() => void history.refetch()} />
      ) : (
        <Loading />
      )}
      {history.hasNextPage && (
        <Button busy={history.isFetchingNextPage} onClick={() => void history.fetchNextPage()}>
          {t.records.seeOlder}
        </Button>
      )}
      {comes && (
        <fieldset className="history-choice">
          <legend className="visually-hidden">{texts.which}</legend>
          {[true, false].map((one) => (
            <Button key={String(one)} primary={all === one} aria-pressed={all === one} onClick={() => setAll(one)}>
              {one ? texts.all : texts.only}
            </Button>
          ))}
        </fieldset>
      )}
    </section>
  );
}

/** What happened to another record, as its own block tells it. */
function Elsewhere({ event, children }: ToldProps) {
  const { object, id } = event.of!;
  const relationLine = useRelationLine(id, [event]);
  const Told = useContext(Modules).find(({ told }) => told?.[object])?.told?.[object];
  const relation = relationLine(event);
  if (relation) return children(relation);
  // Its block is not there, or not yet.
  if (!Told) return children({ icon: "pen", color: "blue", verb: t.records.otherChange, details: [] });
  return <Told event={event}>{children}</Told>;
}

interface HappenedProps {
  event: Event;
  line: Line;
  /** The record can be seen as it was then. */
  past: boolean;
  /** Says which record it is about. */
  tells: boolean;
}

function Happened({ event, line, past, tells }: HappenedProps) {
  const origin = originOf(event);
  return (
    <li>
      <span className="rail">
        <IconTile icon={line.icon} color={line.color} />
      </span>
      <div className="lines">
        <span>
          <strong>{authorOf(event)}</strong> {line.verb}
        </span>
        {line.details.map((detail) => (
          <span key={detail}>{detail}</span>
        ))}
        {line.records?.map((record) => (
          <Made key={record.id} {...record} />
        ))}
        {event.sent && (
          <details>
            <summary>{t.events.sentWith}</summary>
            <SentValues sent={event.sent} />
          </details>
        )}
        {origin && !event.brought && <span>{t.records.following(origin)}</span>}
        {event.brought?.name && <span>{t.records.broughtBy(event.brought.name)}</span>}
        {tells && <About of={event.of} />}
        <small>
          <time dateTime={event.occurred_at}>{moment(event.occurred_at)}</time>
        </small>
        {past && (
          <Link className="link" to={`?${new URLSearchParams({ at: event.occurred_at })}`}>
            {t.records.seeAtThatTime}
          </Link>
        )}
      </div>
    </li>
  );
}

/** The record that a line is about: this one, or one that it comes from. */
function About({ of }: { of: Event["of"] }) {
  const objects = useObjects();
  const texts = t.records.sources;
  const names = of && objects(of.object)?.names;
  return (
    <span>
      <span className="visually-hidden">{texts.of + t.common.colon}</span>
      <span className={`chip ${of ? "customer" : "inactive"}`}>{names ? ownName(names) : of ? of.name : texts.here}</span>
      {of && (
        <>
          {" "}
          <ToRecord target={of.target} id={of.id}>
            {of.name}
          </ToRecord>
        </>
      )}
    </span>
  );
}
