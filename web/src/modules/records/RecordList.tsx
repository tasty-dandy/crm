import { Fragment, type ReactNode } from "react";
import { Link, useSearchParams } from "react-router";
import type { ListingColumn } from "../../api/types/ListingColumn.ts";
import { useTenant } from "../../core/tenant.ts";
import { Skyline } from "../../ui/art.tsx";
import {
  Button,
  LinkButton,
  LoadFailure,
  Loading,
  usePageTitle,
} from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { IconTile } from "../../ui/tiles.tsx";
import { GuardFilter } from "../guards/GuardFilter.tsx";
import { actionOf, useListActions } from "./actions.tsx";
import { propertiesOf, type RecordKind, titleOf } from "./kind.ts";
import { Exporter } from "./Exporter.tsx";
import { RecordLockNote } from "./lock.tsx";
import { MeasuredCell, MeasuredFilter, useMeasures } from "./measured.tsx";
import { useSchemas } from "../schemas/queries.ts";
import { PeopleFilter } from "../schemas/People.tsx";
import { COUNTED_BY } from "../schemas/countedBy.ts";
import { OFF_RULE } from "../schemas/offRule.ts";
import { useListing } from "./listing.ts";
import { useRecords } from "./queries.ts";
import { SearchBox } from "./SearchBox.tsx";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";

const PAGE = 25;
/** In the address. */
const SORT = "tri";

/** What has the list, when it is only a part of a page that the tenant made. */
export interface Within {
  /** Of the list, on this page. */
  key: string;
  /** Name of the page. */
  page: string;
  /** The page is being arranged: what is told to those who use it is not. */
  arranged?: boolean;
}

/** How a line of these records is drawn, by the key of the column. */
export type Cells<Item> = Partial<Record<string, (item: Item) => ReactNode>>;

/** To draw a filter. */
export interface FilterTools {
  label: string;
  value: string;
  onChange: (value: string) => void;
}

interface Props<Item> {
  kind: RecordKind<string>;
  /**
   * How each filter that the server has is drawn, by its key, with its name in the
   * address. One that is not here is for programs only.
   */
  filters: Record<string, { name: string; control: (tools: FilterTools) => ReactNode }>;
  /** Keys of the columns that the page chose. All of them otherwise. */
  chosen?: string[] | undefined;
  /**
   * A cell of a column that the server has. The first one is a heading, with what it opens.
   * None for a column that this page does not know: the server may be more recent.
   */
  cell: (column: ListingColumn, item: Item) => ReactNode;
  /** Columns that only this screen has, and where. */
  arrange?: (columns: ListingColumn[]) => ListingColumn[];
  /** There can be more columns than the page has room for. */
  wide?: boolean;
  within?: Within;
  texts: {
    search: string;
    archived: string;
    noneArchived: string;
    seeArchived: string;
    seeAll: string;
    welcome: string;
    welcomeHelp: string;
    noMatch: string;
    noMatchHelp: string;
    count: (count: number) => string;
  };
}

/** The search is kept in the address: it can be shared, or found again. */
export function RecordList<Item extends { id: string }>({
  kind,
  filters,
  chosen,
  cell,
  arrange = (columns) => columns,
  wide = false,
  within,
  texts,
}: Props<Item>) {
  const { path } = useTenant();
  const [params, setParams] = useSearchParams();
  const listing = useListing(kind, chosen);
  const schemas = useSchemas().data;
  const fields = schemas ? propertiesOf(kind, schemas) : [];
  const offered = (listing.data?.filters ?? []).flatMap(({ key, labels, property, measured }) => {
    const target = property !== null && fields.find((field) => field.key === property)?.target;
    const filter =
      filters[key] ??
      (measured
        ? {
            name: key,
            control: (tools: FilterTools) => <MeasuredFilter measured={measured} {...tools} />,
          }
        : target && {
            name: key,
            control: (tools: FilterTools) => <PeopleFilter target={target} {...tools} />,
          });
    return filter ? { key, label: named(labels), ...filter } : [];
  });
  const sorts = listing.data?.sorts ?? [];
  const columns = arrange(listing.data?.columns ?? []);
  const names = {
    recherche: "search",
    [OFF_RULE]: "off_rule",
    [COUNTED_BY]: "counted_by",
    guard: "guard",
    ...Object.fromEntries(Object.entries(filters).map(([key, { name }]) => [name, key])),
    ...Object.fromEntries(offered.map(({ key, name }) => [name, key])),
  };
  // Several lists can be on a page: each one has its own names in the address.
  const prefix = within ? `${within.key}.` : "";
  const archived = params.has(`${prefix}archives`);
  const page = Math.max(1, Math.trunc(Number(params.get(`${prefix}page`))) || 1);
  const name = titleOf(kind);
  const heading = archived ? texts.archived : name;
  usePageTitle(within ? null : heading);

  const query = new URLSearchParams({ limit: `${PAGE}`, offset: `${(page - 1) * PAGE}` });
  const value = (name: string) => params.get(prefix + name) ?? "";
  const asked = Object.entries(names).filter(([name]) => value(name));
  for (const [name, server] of asked) query.set(server, value(name));
  if (archived) query.set("archived", "true");
  const [usual] = sorts;
  const sort = sorts.find((one) => one.key === value(SORT)) ?? usual;
  if (sort && sort !== usual) {
    query.set("sort", sort.key.replace(/^-/, ""));
    if (sort.key.startsWith("-")) query.set("descending", "true");
  }
  // The same, whole.
  const all = new URLSearchParams(query);
  for (const only of ["limit", "offset", "descending"]) all.delete(only);
  if (all.has("sort")) all.set("sort", sort!.key);
  if (chosen) all.set("columns", chosen.join(","));
  const exported = `/views/${encodeURIComponent(kind.one)}/export?${all}`;
  const records = useRecords<{ items: Item[]; total: number }>(kind, query.toString());
  const ids = records.data?.items.map(({ id }) => id) ?? [];
  const measures = useMeasures(kind, ids, columns);
  const actions = useListActions(kind);
  const create = actionOf(actions.data, "create");
  const locked = Boolean(create?.off);

  function set(name: string, value: string, replace = false) {
    setParams(
      (current) => {
        if (value) current.set(prefix + name, value);
        else current.delete(prefix + name);
        current.delete(`${prefix}page`);
        return current;
      },
      { replace },
    );
  }
  function address(target: number) {
    const next = new URLSearchParams(params);
    if (target > 1) next.set(`${prefix}page`, String(target));
    else next.delete(`${prefix}page`);
    return `?${next}`;
  }
  /** Without a search. What else is on the page stays as it is. */
  function whole(archived: boolean) {
    const kept = within ? [...params].filter(([name]) => !name.startsWith(prefix)) : [];
    return new URLSearchParams(archived ? [...kept, [`${prefix}archives`, ""]] : kept);
  }

  const title = (
    <div className="row apart">
      {!within ? (
        <div className="page-title">
          <IconTile icon={kind.icon} color={kind.color} size="large" />
          <h1>{heading}</h1>
        </div>
      ) : (
        // Just under the name of the page, the same one says nothing more.
        <div>
          <h2 className={heading === within.page ? "visually-hidden" : undefined}>{heading}</h2>
        </div>
      )}
      <div className="row">
        <Exporter address={exported} kind={kind.name} name={heading} />
        {!archived && create && (
          <LinkButton writes primary to={path(`${kind.path}/nouveau`)} locked={locked}>
            <Icon name="plus" />
            {named(create.names)}
          </LinkButton>
        )}
      </div>
    </div>
  );
  // The band of the page says it already, and so would each list of it.
  const note = locked && !within?.arranged && <RecordLockNote what={kind.texts.toEdit} />;
  const otherList = archived ? (
    <Link to={`?${whole(false)}`}>{texts.seeAll}</Link>
  ) : (
    <Link to={`?${whole(true)}`}>{texts.seeArchived}</Link>
  );

  if (records.data?.total === 0 && asked.length === 0 && !records.isPlaceholderData) {
    return (
      <div className="stack">
        {note}
        {title}
        <div className="card centered">
          <Skyline />
          <h2>{archived ? texts.noneArchived : texts.welcome}</h2>
          {!archived && (
            <>
              <p className="muted">{texts.welcomeHelp}</p>
              {create && (
                <LinkButton writes primary to={path(`${kind.path}/nouveau`)} locked={locked}>
                  {named(create.names)}
                </LinkButton>
              )}
            </>
          )}
        </div>
        <p>{otherList}</p>
      </div>
    );
  }

  const pages = Math.ceil((records.data?.total ?? 0) / PAGE);
  return (
    <div className="stack">
      {note}
      {title}
      <search className="row filters">
        <SearchBox
          label={texts.search}
          value={value("recherche")}
          onChange={(value) => set("recherche", value, true)}
        />
        {offered.map(({ key, name, label, control }) => (
          <Fragment key={key}>
            {control({ label, value: value(name), onChange: (next) => set(name, next) })}
          </Fragment>
        ))}
        {sorts.length > 1 && (
          <select
            aria-label={t.records.sort}
            value={sort!.key}
            onChange={({ target }) => set(SORT, target.value === usual!.key ? "" : target.value)}
          >
            {sorts.map(({ key, labels }) => (
              <option key={key} value={key}>
                {named(labels)}
              </option>
            ))}
          </select>
        )}
        {value(OFF_RULE) && (
          <OffRule field={value(OFF_RULE)} onClear={() => set(OFF_RULE, "")} />
        )}
        {value(COUNTED_BY) && (
          <CountedBy of={value(COUNTED_BY)} onClear={() => set(COUNTED_BY, "")} />
        )}
        {value("guard") && (
          <GuardFilter guard={value("guard")} onClear={() => set("guard", "")} />
        )}
      </search>
      {!records.data || !listing.data || !actions.data ? (
        records.error || listing.error || actions.error ? (
          <LoadFailure
            error={records.error ?? listing.error ?? actions.error}
            retry={() => {
              void records.refetch();
              void listing.refetch();
              void actions.refetch();
            }}
          />
        ) : (
          <Loading />
        )
      ) : records.data.total === 0 ? (
        <div className="card centered">
          <h2>{texts.noMatch}</h2>
          <p className="muted">{texts.noMatchHelp}</p>
          <Button onClick={() => setParams(whole(archived))}>
            {t.records.clearFilters}
          </Button>
        </div>
      ) : (
        <div
          className={`card table-card${wide ? " scroll" : ""}${records.isPlaceholderData ? " stale" : ""}`}
          // Goes through its columns with the arrows of the keyboard.
          {...(wide && { role: "region", "aria-label": name, tabIndex: 0 })}
        >
          <table>
            <thead>
              <tr>
                {columns.map((column) => (
                  <th key={column.key} scope="col">
                    {named(column.labels)}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {records.data.items.map((item) => (
                <tr key={item.id} className="opens">
                  {columns.map((column) => (
                    <Fragment key={column.key}>
                      {column.measured ? (
                        <MeasuredCell column={column} values={measures?.[item.id]} />
                      ) : (
                        (cell(column, item) ?? <td>–</td>)
                      )}
                    </Fragment>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      <div className="row apart">
        <output className="muted">
          {records.data && texts.count(records.data.total)}
        </output>
        {(pages > 1 || page > 1) && (
          <nav aria-label={t.records.pages} className="row">
            {page > 1 && <Link to={address(Math.min(page - 1, pages))}>{t.records.previous}</Link>}
            <span>{t.records.page(page, pages)}</span>
            {page < pages && <Link to={address(page + 1)}>{t.records.next}</Link>}
          </nav>
        )}
        {otherList}
      </div>
    </div>
  );
}

function useFieldName(field: string): string {
  const fields = useSchemas().data?.flatMap((schema) => schema.fields);
  const name = fields?.find(({ id }) => id === field)?.labels;
  return name ? named(name) : "…";
}

const Kept = ({ which, onClear }: { which: string; onClear: () => void }) => (
  <span className="row">
    <strong>{which}</strong>
    <Button onClick={onClear}>{t.norms.seeAll}</Button>
  </span>
);

/** Only those that do not respect what this field asks are shown. */
const OffRule = ({ field, onClear }: { field: string; onClear: () => void }) => (
  <Kept which={t.norms.listed(useFieldName(field))} onClear={onClear} />
);

/** Only those that a calculated field comes from. `of`: the field, then its record. */
const CountedBy = ({ of, onClear }: { of: string; onClear: () => void }) => (
  <Kept which={t.formulas.countedIn(useFieldName(of.split(":")[0]!))} onClear={onClear} />
);
