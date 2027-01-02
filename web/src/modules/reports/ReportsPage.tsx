import { Link, useSearchParams } from "react-router";
import type { WidgetColumn } from "../../api/types/WidgetColumn.ts";
import type { WidgetSort } from "../../api/types/WidgetSort.ts";
import type { WidgetView } from "../../api/types/WidgetView.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { inSentence, plural } from "../../i18n/words.ts";
import { Skyline } from "../../ui/art.tsx";
import { LoadFailure, Loading, usePageTitle } from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { IconTile } from "../../ui/tiles.tsx";
import { type Known, NOTHING_KNOWN, sentence, typeOf } from "../guards/definition.ts";
import { useGuards, useKnown } from "../guards/queries.ts";
import { Exporter } from "../records/Exporter.tsx";
import { REPORTS } from "../widgets/address.ts";
import { Name } from "../widgets/components.tsx";
import { CustomizeButton } from "../widgets/CustomizeButton.tsx";
import { useScreenPage, useWidgetLines } from "../widgets/queries.ts";
import { useValueText } from "../widgets/values.ts";
import { groupsOf, nextSort, type ReportGroup } from "./reports.ts";
import { ReportTool } from "./ReportTool.tsx";
import "./reports.css";

const PAGE = 25;
const SHOWN = { screen: REPORTS, record: null };
/** In the address. */
const REPORT = "rapport";
const SORT = "tri";

/** The reports that this person may see, and the one of the address, or else the first one. */
export function ReportsPage() {
  const { can } = useTenant();
  const page = useScreenPage(SHOWN, false);
  const [params] = useSearchParams();
  const known = useKnown().data ?? NOTHING_KNOWN;
  usePageTitle(t.reports.title);
  if (!page.data) {
    return page.error ? (
      <LoadFailure error={page.error} retry={() => void page.refetch()} />
    ) : (
      <Loading />
    );
  }
  const groups = groupsOf(page.data.sections);
  const all = groups.flatMap(({ reports }) => reports);
  const asked = params.get(REPORT);
  const shown = asked === null ? all[0] : all.find(({ key }) => key === asked);
  const arranges = can("schemas.write");
  return (
    <div className="stack">
      <div className="row apart">
        <div className="page-title">
          <IconTile icon="table" color="teal" size="large" />
          <h1>{t.reports.title}</h1>
        </div>
        <div className="row">
          <ReportTool />
          {all.length > 0 && (
            <CustomizeButton screen={REPORTS} record={null} label={t.reports.customize} />
          )}
        </div>
      </div>
      {all.length === 0 ? (
        <div className="card centered">
          <Skyline />
          <h2>{t.reports.none}</h2>
          <p className="muted">
            {page.data.placed
              ? t.reports.noneForYou
              : arranges
                ? t.reports.createHelp
                : t.reports.noneHelp}
          </p>
          <CustomizeButton primary screen={REPORTS} record={null} label={t.reports.create} />
        </div>
      ) : (
        <div className="reports">
          <ReportList groups={groups} shown={shown} known={known} />
          {shown ? (
            <Report key={shown.key} report={shown} known={known} />
          ) : (
            <p className="card">{t.reports.unknown}</p>
          )}
        </div>
      )}
    </div>
  );
}

function ReportList({
  groups,
  shown,
  known,
}: {
  groups: ReportGroup[];
  shown: WidgetView | undefined;
  known: Known;
}) {
  return (
    <nav aria-label={t.reports.title} className="stack tight report-list">
      {groups.map(({ key, labels, reports }) => (
        <div key={key} className="stack tight">
          {labels && <h2 className="muted">{named(labels)}</h2>}
          {reports.map((report) => {
            const type = typeOf(known, report.object);
            return (
              <Link
                key={report.key}
                className="card"
                to={`?${new URLSearchParams({ [REPORT]: report.key })}`}
                aria-current={report === shown ? "true" : undefined}
              >
                <strong>{named(report.labels)}</strong>
                {type && <span className="muted">{named(type.many)}</span>}
              </Link>
            );
          })}
        </div>
      ))}
    </nav>
  );
}

function Report({ report, known }: { report: WidgetView; known: Known }) {
  const [params, setParams] = useSearchParams();
  const guards = useGuards().data;
  const text = useValueText();
  const sort = params.get(SORT);
  const page = Math.max(1, Math.trunc(Number(params.get("page"))) || 1);
  const lines = { sort, limit: PAGE, offset: (page - 1) * PAGE };
  const data = useWidgetLines(SHOWN, report.key, lines);
  const name = named(report.labels);
  const type = typeOf(known, report.object);
  const guard = guards?.find(({ key }) => key === report.guard);
  // Its name, until all that it is about is known.
  const asks =
    report.guard === null
      ? null
      : guard && type
        ? sentence(known, type, guard.definition)
        : guard
          ? named(guard.labels)
          : report.guard;
  const exported = `/views/screens/${REPORTS}/widgets/${report.key}/export`;

  function address(target: number) {
    const next = new URLSearchParams(params);
    if (target > 1) next.set("page", String(target));
    else next.delete("page");
    return `?${next}`;
  }
  /** Of all the records, from the first page. */
  function order(next: string) {
    setParams((current) => {
      current.set(REPORT, report.key);
      current.delete("page");
      current.set(SORT, next);
      return current;
    });
  }

  const rows = data.data?.type === "rows" ? data.data : null;
  const pages = Math.ceil((rows?.total ?? 0) / PAGE);
  return (
    <section className="card report" aria-label={name}>
      <div className="row apart">
        <div>
          <h2>{name}</h2>
          <p className="muted">{asks === null ? t.reports.all : t.reports.guard(asks)}</p>
        </div>
        <Exporter
          address={sort === null ? exported : `${exported}?${new URLSearchParams({ sort })}`}
          name={name}
        />
      </div>
      {!rows ? (
        data.error ? (
          <LoadFailure error={data.error} retry={() => void data.refetch()} />
        ) : (
          <Loading />
        )
      ) : rows.total === 0 ? (
        <div className="centered">
          <h3>{t.reports.empty}</h3>
          <p className="muted">
            {asks === null ? t.reports.emptyAll : `${t.reports.emptyHelp} ${asks}.`}
          </p>
        </div>
      ) : (
        <>
          <output>
            <strong>
              {plural(
                rows.total,
                inSentence(type ? named(type.one) : ""),
                inSentence(type ? named(type.many) : ""),
              )}
            </strong>{" "}
            <span className="muted">{t.reports.allowed}</span>
          </output>
          <div
            className={`scroll${data.isPlaceholderData ? " stale" : ""}`}
            // Goes through its columns with the arrows of the keyboard.
            {...{ role: "region", "aria-label": name, tabIndex: 0 }}
          >
            <table>
              <thead>
                <tr>
                  {rows.columns.map((column, index) => (
                    <Heading
                      key={index}
                      column={column}
                      current={rows.sort}
                      onSort={(information) => order(nextSort(information, rows.sort))}
                    />
                  ))}
                </tr>
              </thead>
              <tbody>
                {rows.rows.map((row, line) => (
                  <tr key={row.id ?? line} className={report.opens ? "opens" : undefined}>
                    {rows.columns.map((column, index) => {
                      const value = text(column, row.values[index]);
                      return index === 0 ? (
                        <th key={index} scope="row">
                          <Name widget={report} id={row.id}>
                            {value}
                          </Name>
                        </th>
                      ) : (
                        <td key={index}>{value || "–"}</td>
                      );
                    })}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          {(pages > 1 || page > 1) && (
            <nav aria-label={t.records.pages} className="row">
              {page > 1 && <Link to={address(Math.min(page - 1, pages))}>{t.records.previous}</Link>}
              <span>{t.records.page(page, pages)}</span>
              {page < pages && <Link to={address(page + 1)}>{t.records.next}</Link>}
            </nav>
          )}
        </>
      )}
    </section>
  );
}

/** Its title sorts all the records, when they can be in its order. */
function Heading({
  column,
  current,
  onSort,
}: {
  column: WidgetColumn;
  current: WidgetSort | null;
  onSort: (information: string) => void;
}) {
  const name = column.labels ? named(column.labels) : "";
  const { sort } = column;
  if (sort === null) return <th scope="col">{name}</th>;
  const sorted = current?.information === sort ? current : null;
  return (
    <th
      scope="col"
      aria-sort={sorted ? (sorted.descending ? "descending" : "ascending") : undefined}
    >
      <button type="button" title={t.reports.sortBy(name)} onClick={() => onSort(sort)}>
        {name}
        {sorted && <Icon name={sorted.descending ? "arrowDown" : "arrowUp"} size={14} />}
      </button>
    </th>
  );
}
