/** The looks that a widget can have. Each one only draws what its places hold. */
import { type ComponentType, useContext } from "react";
import type { JsonValue } from "../../api/types/serde_json/JsonValue.ts";
import type { WidgetColumn } from "../../api/types/WidgetColumn.ts";
import type { WidgetData } from "../../api/types/WidgetData.ts";
import type { WidgetRow } from "../../api/types/WidgetRow.ts";
import type { WidgetView } from "../../api/types/WidgetView.ts";
import { Modules } from "../../core/module.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { Opener } from "../../ui/controls.tsx";
import { elapsed, monthOf } from "../../ui/format.ts";
import { Avatar } from "../../ui/tiles.tsx";
import { type DrawingProps, Nothing } from "./drawing.tsx";
import { Rail } from "./Rail.tsx";
import { Still, useArranging, useColumnSorting } from "./Arranging.tsx";
import { columnOrder } from "./columnOrder.ts";
import { ToChange } from "../schemas/Withdrawn.tsx";
import { useValueText, useWithdrawnValue } from "./values.ts";

type Rows = Extract<WidgetData, { type: "rows" }>;

interface RowsProps extends Rows {
  widget: WidgetView;
}

/** The first column that is in a place, with its position in the values. */
function placeOf(columns: WidgetColumn[], place: string) {
  const index = columns.findIndex((column) => column.place === place);
  return index === -1 ? null : { column: columns[index]!, index };
}

/** Text of a place in a row. */
function useCell(columns: WidgetColumn[]) {
  const text = useValueText();
  return ({ values }: WidgetRow, place: string) => {
    const found = placeOf(columns, place);
    return found ? text(found.column, values[found.index]) : "";
  };
}

/** Where the records of a type are, once their module told it. */
export function useLookOf(object: string) {
  const modules = useContext(Modules);
  return modules.map(({ objects }) => objects?.[object]).find(Boolean);
}

/** The name of a record, which opens it if the widget does so. */
export function Name({ widget, id, children }: { widget: WidgetView; id: string | null; children: string }) {
  const { path } = useTenant();
  const look = useLookOf(widget.object);
  const to = widget.opens && id !== null && look?.path?.(id);
  const name = children || t.common.notFilled;
  return to ? <Opener to={path(to)}>{name}</Opener> : <strong>{name}</strong>;
}

const opens = (widget: WidgetView, more = "") => `${more}${widget.opens ? " opens" : ""}`.trim();

function Figure({ columns, rows }: RowsProps) {
  const text = useValueText();
  const values = rows[0]?.values;
  const main = placeOf(columns, "value");
  const detail = placeOf(columns, "detail");
  if (!main || !values) return <Nothing />;
  const value = values[main.index];
  // The words of the settings, or information.
  const words =
    detail &&
    (detail.column.kind === "text" && values[detail.index] === null && detail.column.labels
      ? named(detail.column.labels)
      : text(detail.column, values[detail.index]));
  if (value === null || value === undefined) return <p className="muted">{t.common.notFilled}</p>;
  const since = main.column.kind === "date" ? elapsed(String(value)) : null;
  return (
    <p className="figure">
      <strong>{since ?? text(main.column, value)}</strong>{" "}
      {detail ? (
        <span>{words}</span>
      ) : (
        since && <span className="more">{monthOf(String(value))}</span>
      )}
    </p>
  );
}

/** Each column with its place in the values: as it was read, or as it is being arranged. */
function useColumns(read: WidgetColumn[]) {
  const arranged = useArranging()?.columns?.list;
  const names = read.map(({ labels }) => (labels ? named(labels) : ""));
  if (!arranged) return read.map((column, index) => ({ column, index, name: names[index]! }));
  const wanted = arranged.map(({ name }) => name);
  const order = columnOrder(wanted, names);
  return wanted.map((name, place) => {
    const index = order[place]!;
    return { column: read[index], index, name };
  });
}

function Details({ columns: read, rows }: RowsProps) {
  const text = useValueText();
  const withdrawn = useWithdrawnValue();
  const columns = useColumns(read);
  const sorting = useColumnSorting();
  const values = rows[0]?.values;
  return (
    <dl className="details">
      {columns.map(({ column, index, name }, place) => (
        <div key={place} {...sorting(place)}>
          <dt>{name}</dt>
          {column && values && (
            <dd>
              {text(column, values[index]) || (
                <span className="plain muted">{t.common.notFilled}</span>
              )}
              {withdrawn(column, values[index]) && (
                <Still>
                  <ToChange />
                </Still>
              )}
            </dd>
          )}
        </div>
      ))}
    </dl>
  );
}

function List({ widget, columns, rows }: RowsProps) {
  const cell = useCell(columns);
  return (
    <ul className="stack tight">
      {rows.map((row, index) => {
        const name = cell(row, "title");
        const [subtitle, right, tag] = ["subtitle", "right", "tag"].map((place) => cell(row, place));
        return (
          <li key={row.id ?? index} className={opens(widget, "row apart")}>
            <span className="identity">
              <Avatar name={name || "?"} size="medium" />
              <span className="lines">
                <Name widget={widget} id={row.id}>
                  {name}
                </Name>
                {subtitle && <span className="muted">{subtitle}</span>}
              </span>
            </span>
            {tag && <span className="chip">{tag}</span>}
            {right && <span className="muted aside">{right}</span>}
          </li>
        );
      })}
    </ul>
  );
}

function Table({ widget, columns: read, rows }: RowsProps) {
  const text = useValueText();
  const columns = useColumns(read);
  const sorting = useColumnSorting();
  const arranging = useArranging() !== null;
  const table = (
    <table className={`widget-table${arranging ? " arranging" : ""}`}>
      <thead>
        <tr>
          {columns.map(({ name }, place) => (
            <th key={place} scope="col" {...sorting(place)}>
              {name}
            </th>
          ))}
        </tr>
      </thead>
      <tbody inert={arranging}>
        {rows.map((row, line) => (
          <tr key={row.id ?? line} className={opens(widget) || undefined}>
            {columns.map(({ column, index }, place) => {
              const value = column ? text(column, row.values[index]) : "";
              return place === 0 ? (
                <th key={place} scope="row">
                  <Name widget={widget} id={row.id}>
                    {value}
                  </Name>
                </th>
              ) : (
                <td key={place}>{value}</td>
              );
            })}
          </tr>
        ))}
      </tbody>
    </table>
  );
  // Many columns may not fit beside the settings.
  return arranging ? <div className="widget-table-scroll">{table}</div> : table;
}

const amount = (value: JsonValue | undefined) => (typeof value === "number" ? value : 0);

function Bars({ columns, rows }: RowsProps) {
  const cell = useCell(columns);
  const value = placeOf(columns, "value")?.index ?? 1;
  const most = Math.max(...rows.map(({ values }) => amount(values[value])), 0);
  return (
    <ul className="bars">
      {rows.map((row, index) => (
        <li key={index}>
          <span>{cell(row, "group") || t.common.notFilled}</span>
          <strong>{cell(row, "value") || "0"}</strong>
          <progress
            aria-hidden="true"
            max={most || 1}
            value={Math.max(amount(row.values[value]), 0)}
          />
        </li>
      ))}
    </ul>
  );
}

function Timeline({ columns, rows }: RowsProps) {
  const cell = useCell(columns);
  return (
    <ol className="dates">
      {rows.map((row, index) => {
        const detail = cell(row, "detail");
        return (
          <li key={row.id ?? index}>
            <span className="muted">{cell(row, "date") || t.common.notFilled}</span>
            <span>
              <strong>{cell(row, "title") || t.common.notFilled}</strong>
              {detail && ` · ${detail}`}
            </span>
          </li>
        );
      })}
    </ol>
  );
}

/** The average of a step says little without the longest one beside it. */
function StepTimes({ columns, rows }: RowsProps) {
  const text = useValueText();
  return (
    <table className="widget-table">
      <thead>
        <tr>
          {columns.map(({ place, labels }) => (
            <th key={place} scope="col">
              {labels && named(labels)}
            </th>
          ))}
        </tr>
      </thead>
      <tbody>
        {rows.map(({ values }, line) => (
          <tr key={line}>
            {columns.map((column, index) => {
              const value = text(column, values[index]) || "–";
              return index === 0 ? (
                <th key={column.place} scope="row">
                  {value}
                </th>
              ) : (
                <td key={column.place}>{value}</td>
              );
            })}
          </tr>
        ))}
      </tbody>
    </table>
  );
}

/** Records, or a message when there is none, and how many more there are. */
const ofRows = (Drawing: ComponentType<RowsProps>, many = false) =>
  function OfRows({ data, widget }: DrawingProps) {
    const columns = useArranging()?.columns;
    if (data.type !== "rows" || data.rows.length === 0) {
      return (
        <>
          {/* Its columns are there to be arranged, even without a record. */}
          {data.type === "rows" && columns && <Drawing {...data} widget={widget} />}
          <Nothing />
        </>
      );
    }
    return (
      <>
        <Drawing {...data} widget={widget} />
        {many && data.total > data.rows.length && (
          <p className="muted">{t.widgets.shown(data.rows.length, data.total)}</p>
        )}
      </>
    );
  };

/** By key of these components on the server. */
export const COMPONENTS: Record<string, ComponentType<DrawingProps>> = {
  number: ofRows(Figure),
  details: ofRows(Details),
  list: ofRows(List, true),
  table: ofRows(Table, true),
  bars: ofRows(Bars, true),
  timeline: ofRows(Timeline, true),
  rail: Rail,
  step_times: ofRows(StepTimes),
};
