import { Link } from "react-router";
import type { Event } from "../../api/types/Event.ts";
import { useBlockTitle } from "../../core/block.ts";
import { SentValues } from "../../core/SentValues.tsx";
import { Button, LoadFailure, Loading } from "../../ui/controls.tsx";
import { moment } from "../../ui/format.ts";
import { IconTile } from "../../ui/tiles.tsx";
import { authorOf, type Line, originOf, toldOnce } from "./changes.ts";
import { overrideLine } from "../refusals/told.ts";
import { changeLine, shownLine } from "../schemas/told.ts";
import { useRelationLine } from "../relations/useRelationLine.ts";
import type { RecordKind } from "./kind.ts";
import { Made } from "./Made.tsx";
import { useHistory } from "./queries.ts";
import { t } from "../../i18n/index.ts";

interface Props {
  kind: RecordKind<string>;
  id: string;
  /** Time at which the record is shown, unless it is now. */
  at: string | null;
  describe: (event: Event) => Line;
}

export function History({ kind, id, at, describe }: Props) {
  const history = useHistory(kind, id);
  const events = history.data && toldOnce(history.data.pages.flat());
  const relationLine = useRelationLine(id, events);
  const title = useBlockTitle(t.records.history);
  return (
    <section className="card stack">
      <h2>{title}</h2>
      {events ? (
        <ol className="timeline">
          {events.map((event, index) => {
            const line = relationLine(event) ?? overrideLine(event) ?? shownLine(event) ?? changeLine(event) ?? describe(event);
            const origin = originOf(event);
            return (
              <li key={event.id}>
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
                  <small>
                    <time dateTime={event.occurred_at}>{moment(event.occurred_at)}</time>
                  </small>
                  {/* After the latest change, the record is as it is now. */}
                  {index > 0 && event.occurred_at !== at && (
                    <Link className="link" to={`?${new URLSearchParams({ at: event.occurred_at })}`}>
                      {t.records.seeAtThatTime}
                    </Link>
                  )}
                </div>
              </li>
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
    </section>
  );
}
