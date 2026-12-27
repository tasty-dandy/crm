import { Link } from "react-router";
import { Button, LoadFailure, Loading } from "../../ui/controls.tsx";
import { moment } from "../../ui/format.ts";
import { IconTile } from "../../ui/tiles.tsx";
import { authorOf, describe, type Names } from "./changes.ts";
import { useHistory } from "./queries.ts";

interface Props {
  id: string;
  /** Time at which the record is shown, unless it is now. */
  at: string | null;
  names: Names;
}

export function History({ id, at, names }: Props) {
  const history = useHistory(id);
  const events = history.data?.pages.flat();
  return (
    <section className="card stack">
      <h2>Historique</h2>
      {events ? (
        <ol className="timeline">
          {events.map((event, index) => {
            const line = describe(event, names);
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
                  <small>
                    <time dateTime={event.occurred_at}>{moment(event.occurred_at)}</time>
                  </small>
                  {/* After the latest change, the record is as it is now. */}
                  {index > 0 && event.occurred_at !== at && (
                    <Link className="link" to={`?${new URLSearchParams({ at: event.occurred_at })}`}>
                      Voir la fiche à ce moment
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
          Voir les changements plus anciens
        </Button>
      )}
    </section>
  );
}
