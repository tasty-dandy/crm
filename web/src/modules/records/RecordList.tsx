import type { ReactNode } from "react";
import { Link, useSearchParams } from "react-router";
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
import { type RecordKind, titleOf } from "./kind.ts";
import { RecordLockNote, useRecordLock } from "./lock.tsx";
import { useSchemas } from "../schemas/queries.ts";
import { OFF_RULE } from "../schemas/offRule.ts";
import { useRecords } from "./queries.ts";
import { SearchBox } from "./SearchBox.tsx";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";

const PAGE = 25;
/** In the address. */
const SORT = "tri";

interface Props<Item> {
  kind: RecordKind<string>;
  /** Filters besides the search: name in the address, name for the server. */
  filters: Record<string, string>;
  /** Their inputs. */
  controls?: (tools: {
    value: (name: string) => string;
    set: (name: string, value: string) => void;
  }) => ReactNode;
  columns: string[];
  /** The cells of a line, the first one being its heading, with what it opens. */
  row: (item: Item) => ReactNode;
  /** The ways to sort them: a column, after a « - » for the last ones first. The first is the usual one. */
  sorts?: { value: string; label: string }[];
  /** There can be more columns than the page has room for. */
  wide?: boolean;
  /** Name of the page, when it is one that the tenant made. That of the records otherwise. */
  title?: string;
  /** What can be done with this page. */
  tools?: ReactNode;
  /** To know about all of them. */
  notice?: ReactNode;
  texts: {
    search: string;
    create: string;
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
  controls,
  columns,
  row,
  sorts = [],
  wide = false,
  title: name = titleOf(kind),
  tools,
  notice,
  texts,
}: Props<Item>) {
  const { path } = useTenant();
  const [params, setParams] = useSearchParams();
  const names = { recherche: "search", [OFF_RULE]: "off_rule", guard: "guard", ...filters };
  const archived = params.has("archives");
  const page = Math.max(1, Math.trunc(Number(params.get("page"))) || 1);
  usePageTitle(archived ? texts.archived : name);

  const query = new URLSearchParams({ limit: `${PAGE}`, offset: `${(page - 1) * PAGE}` });
  const value = (name: string) => params.get(name) ?? "";
  const asked = Object.entries(names).filter(([name]) => value(name));
  for (const [name, server] of asked) query.set(server, value(name));
  if (archived) query.set("archived", "true");
  const [usual] = sorts;
  const sort = sorts.find((one) => one.value === value(SORT)) ?? usual;
  if (sort && sort !== usual) {
    query.set("sort", sort.value.replace(/^-/, ""));
    if (sort.value.startsWith("-")) query.set("descending", "true");
  }
  const records = useRecords<{ items: Item[]; total: number }>(kind, query.toString());
  const locked = useRecordLock(kind);

  function set(name: string, value: string, replace = false) {
    setParams(
      (current) => {
        if (value) current.set(name, value);
        else current.delete(name);
        current.delete("page");
        return current;
      },
      { replace },
    );
  }
  function address(target: number) {
    const next = new URLSearchParams(params);
    if (target > 1) next.set("page", String(target));
    else next.delete("page");
    return `?${next}`;
  }

  const title = (
    <div className="row apart">
      <div className="page-title">
        <IconTile icon={kind.icon} color={kind.color} size="large" />
        <h1>{archived ? texts.archived : name}</h1>
      </div>
      {!archived && (
        <div className="row">
          {tools}
          <LinkButton writes primary to={path(`${kind.path}/nouveau`)} locked={locked}>
            <Icon name="plus" />
            {texts.create}
          </LinkButton>
        </div>
      )}
    </div>
  );
  const note = (
    <>
      {notice}
      {locked && <RecordLockNote what={kind.texts.toEdit} />}
    </>
  );
  const otherList = archived ? (
    <Link to="?">{texts.seeAll}</Link>
  ) : (
    <Link to="?archives">{texts.seeArchived}</Link>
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
              <LinkButton writes primary to={path(`${kind.path}/nouveau`)} locked={locked}>
                {texts.create}
              </LinkButton>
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
        {controls?.({ value, set })}
        {sort && (
          <select
            aria-label={t.records.sort}
            value={sort.value}
            onChange={({ target }) => set(SORT, target.value === usual!.value ? "" : target.value)}
          >
            {sorts.map(({ value, label }) => (
              <option key={value} value={value}>
                {label}
              </option>
            ))}
          </select>
        )}
        {value(OFF_RULE) && (
          <OffRule field={value(OFF_RULE)} onClear={() => set(OFF_RULE, "")} />
        )}
        {value("guard") && (
          <GuardFilter guard={value("guard")} onClear={() => set("guard", "")} />
        )}
      </search>
      {!records.data ? (
        records.error ? (
          <LoadFailure error={records.error} retry={() => void records.refetch()} />
        ) : (
          <Loading />
        )
      ) : records.data.total === 0 ? (
        <div className="card centered">
          <h2>{texts.noMatch}</h2>
          <p className="muted">{texts.noMatchHelp}</p>
          <Button onClick={() => setParams(archived ? { archives: "" } : {})}>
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
                  <th key={column} scope="col">
                    {column}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {records.data.items.map((item) => (
                <tr key={item.id} className="opens">
                  {row(item)}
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

/** Only those that do not respect what this field asks are shown. */
function OffRule({ field, onClear }: { field: string; onClear: () => void }) {
  const fields = useSchemas().data?.flatMap((schema) => schema.fields);
  const name = fields?.find(({ id }) => id === field)?.labels;
  return (
    <span className="row">
      <strong>{t.norms.listed(name ? named(name) : "…")}</strong>
      <Button onClick={onClear}>{t.norms.seeAll}</Button>
    </span>
  );
}
