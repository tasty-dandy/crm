import { Link } from "react-router";
import type { Event } from "../../api/types/Event.ts";
import { Button, LoadFailure, Loading } from "../../ui/controls.tsx";
import { moment } from "../../ui/format.ts";
import { IconTile } from "../../ui/tiles.tsx";
import { ToRecord } from "../schemas/FieldText.tsx";
import { useRecordName } from "../schemas/queries.ts";
import { nameText } from "../schemas/values.ts";
import { authorOf, type Line, originOf } from "./changes.ts";
import type { RecordKind } from "./kind.ts";
import { useHistory } from "./queries.ts";
import { t } from "../../i18n/index.ts";

interface Props {
  kind: RecordKind<string>;
  id: string;
  /** Time at which the record is shown, unless it is now. */
  at: string | null;
  describe: (event: Event) => Line;
}

/** « Ticket : Livrer la tireuse » */
function Made({ target, id, object }: NonNullable<Line["records"]>[number]) {
  const record = useRecordName(target, id);
  const text = object + t.common.colon + nameText(record);
  return (
    <span>
      {record ? (
        <ToRecord target={target} id={id}>
          {text}
        </ToRecord>
      ) : (
        text
      )}
    </span>
  );
}

export function History({ kind, id, at, describe }: Props) {
  const history = useHistory(kind, id);
  const events = history.data?.pages.flat();
  return (
    <section className="card stack">
      <h2>{t.records.history}</h2>
      {events ? (
        <ol className="timeline">
          {events.map((event, index) => {
            const line = describe(event);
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
                  {origin && <span>{t.records.following(origin)}</span>}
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
