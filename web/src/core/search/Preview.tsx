import { useQuery } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import type { Preview as Told } from "../../api/types/Preview.ts";
import type { PreviewField } from "../../api/types/PreviewField.ts";
import { t } from "../../i18n/index.ts";
import { messageOf } from "../../i18n/messages.ts";
import { number } from "../../i18n/words.ts";
import { Button, Loading } from "../../ui/controls.tsx";
import { calendarDate, moment } from "../../ui/format.ts";
import { IconTile } from "../../ui/tiles.tsx";
import { useTenant } from "../tenant.ts";
import type { Item } from "./items.ts";
import { Marked } from "./Marked.tsx";
import { whereIs } from "./places.ts";

/** Long enough to go over several lines without asking for each of them. */
const PASSING = 120;

/** What is shown of the line that is chosen, next to the list. */
export function Preview({ item, typed, onOpen }: { item: Item; typed: string; onOpen: () => void }) {
  const { name, type, icon, color, record, screen } = item;
  return (
    <section className="search-preview" aria-label={t.search.preview}>
      <div className="search-sheet">
        <div className="row">
          <IconTile icon={icon} color={color} size="large" />
          <div className="lines grow">
            <h2>
              <Marked text={name} typed={typed} />
            </h2>
            <span className="muted">{type}</span>
          </div>
        </div>
        {screen && (
          <p>
            <Marked text={whereIs(screen)} typed={typed} />
          </p>
        )}
        {/* Another record starts again: nothing of the previous one is shown. */}
        {record && <Content key={item.key} record={record} typed={typed} />}
      </div>
      <div className="search-go">
        <kbd>{t.search.enter}</kbd>
        <Button primary onClick={onOpen}>
          {screen ? t.search.openScreen : t.search.openRecord}
        </Button>
      </div>
    </section>
  );
}

/** What it says by itself. A widget chosen for the object will take its place. */
function Content({ record: { object, id }, typed }: { record: NonNullable<Item["record"]>; typed: string }) {
  const { tenant, api } = useTenant();
  const [stays, setStays] = useState(false);
  useEffect(() => {
    const timer = setTimeout(() => setStays(true), PASSING);
    return () => clearTimeout(timer);
  }, []);
  const { data, error, isFetching, refetch } = useQuery({
    queryKey: [tenant.id, "search", "preview", object, id],
    queryFn: () => api<Told>("GET", `/search/preview/${object}/${id}`),
    enabled: stays,
    gcTime: 0,
  });
  if (!data) {
    if (!error) return <Loading />;
    return (
      <div role="alert" className="stack tight">
        <p>{messageOf(error)}</p>
        <Button busy={isFetching} onClick={() => void refetch()}>
          {t.common.retry}
        </Button>
      </div>
    );
  }
  return (
    <dl className="search-fields">
      {data.fields.map((field) => (
        <div key={field.label}>
          <dt>{field.label}</dt>
          <dd>
            {field.values.map((value) => (
              <span key={value}>
                <Marked text={shownAs(field, value)} typed={typed} />
              </span>
            ))}
          </dd>
        </div>
      ))}
      <div>
        <dt>{t.search.changed}</dt>
        <dd>{moment(data.updated_at)}</dd>
      </div>
    </dl>
  );
}

function shownAs({ kind }: Pick<PreviewField, "kind">, value: string): string {
  if (kind === "number") return number(Number(value));
  if (kind === "date") return calendarDate(value);
  if (kind === "moment") return moment(value);
  if (kind === "boolean") return value === "true" ? t.common.yes : t.common.no;
  return value;
}
