import {
  type ComponentProps,
  type CSSProperties,
  type ReactNode,
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { Link, Navigate, useLocation, useNavigate, useParams, useSearchParams } from "react-router";
import type { ExtendedSchema } from "../schema.ts";
import type { Structure } from "../../../api/types/Structure.ts";
import type { StructureTable } from "../../../api/types/StructureTable.ts";
import type { TablePlace } from "../../../api/types/TablePlace.ts";
import type { Norm } from "../../../api/types/Norm.ts";
import type { ValueList } from "../../../api/types/ValueList.ts";
import { isAllowed, useTenant } from "../../../core/tenant.ts";
import { UnknownPage } from "../../../core/TenantShell.tsx";
import { Diagram, type Selection } from "../../../diagram/index.ts";
import { culture, t } from "../../../i18n/index.ts";
import { named, ownName } from "../../../i18n/names.ts";
import { capital } from "../../../i18n/words.ts";
import {
  Button,
  Dialog,
  ErrorNote,
  LoadFailure,
  Loading,
  Select,
  usePageTitle,
} from "../../../ui/controls.tsx";
import { FoldButton, useFold } from "../../../ui/Fold.tsx";
import { Splitter, useWidth } from "../../../ui/Splitter.tsx";
import { useLists, useNorms, useSchemas, useUsedFields } from "../queries.ts";
import { AddedFieldGrid, NativeFieldGrid, NewFieldGrid } from "./FieldGrid.tsx";
import { LinkGrid } from "./LinkGrid.tsx";
import { ListGrid, NewValueGrid, ValueGrid } from "./ListGrid.tsx";
import { NewNormGrid, NormGrid } from "./NormGrid.tsx";
import {
  addedField,
  diagramOf,
  linkOf,
  listUsers,
  nativeFields,
  normUsers,
  objectOf,
  type Scope,
  scopeFor,
  scopeOf,
  selectionOf,
  tableOf,
} from "./model.ts";
import { isOwn } from "./ownLists.ts";
import { pathTo, type Place, placeOf } from "./place.ts";
import { useArrange, useLayouts, useStructure, useValues } from "./queries.ts";
import { type Arrival, CurrentObject, useObject } from "./scope.ts";
import { useFieldLock } from "./Grid.tsx";
import { TableGrid } from "./TableGrid.tsx";
import "./objects.css";

/** Loads what every page here needs. */
export function useData() {
  const structure = useStructure();
  const schemas = useSchemas();
  const lists = useLists();
  const norms = useNorms();
  const used = useUsedFields();
  const layouts = useLayouts();
  if (structure.data && schemas.data && lists.data && norms.data && used.data && layouts.data) {
    return {
      data: {
        structure: structure.data,
        schemas: schemas.data,
        lists: lists.data,
        norms: norms.data.filter(({ module }) => !module),
        used: used.data,
        layouts: layouts.data,
      },
    };
  }
  const failed = [structure, schemas, lists, norms, used, layouts].find((query) => query.error);
  return {
    waiting: failed ? (
      <LoadFailure error={failed.error} retry={() => void failed.refetch()} />
    ) : (
      <Loading />
    ),
  };
}

export const objectsOf = ({ tables }: Structure) => tables.filter(({ kind }) => kind === "object");

/** The width of what is beside the diagram: of the frame, and what changes it. */
export function useGridWidth() {
  const width = useWidth("crm.objects.grid", { usual: 300, min: 260, max: 800 });
  return {
    style: { "--grid-width": `${width.width}px` } as CSSProperties,
    edge: <Splitter label={t.objects.gridWidth} {...width} />,
  };
}

/** The objects of the CRM, what they are made of, and what can be changed there. */
export function ObjectsPage() {
  usePageTitle(t.objects.title);
  const { object } = useParams();
  const { path } = useTenant();
  const { data, waiting } = useData();
  if (!data) return waiting;
  if (!object) {
    return <Navigate to={path(pathTo(objectsOf(data.structure)[0]!.object))} replace />;
  }
  return <ObjectPage key={object} object={object} {...data} />;
}

interface Props {
  object: string;
  structure: Structure;
  schemas: ExtendedSchema[];
  lists: ValueList[];
  /** Those that the tenant made. */
  norms: Norm[];
  used: string[];
  /** Where the tables were moved to, by object. */
  layouts: Record<string, Record<string, TablePlace>>;
}

function ObjectPage({ object, structure, schemas, lists, norms, used, layouts }: Props) {
  const { tenant, path, can } = useTenant();
  const navigate = useNavigate();
  const grid = useGridWidth();
  const arrange = useArrange(object);
  const [tidying, setTidying] = useState(false);
  /** The object whose tables were moved for nobody else. */
  const [unkept, setUnkept] = useState<string>();
  const lock = useFieldLock();
  const { "*": rest = "" } = useParams();
  const { state, pathname, key } = useLocation();
  // What was opened last from the list, even once something else is chosen in the diagram.
  const [opening, setOpening] = useState(key);
  if ((state as Arrival | null)?.opening && opening !== key) setOpening(key);
  const whole = useMemo(
    () => scopeOf(structure, schemas, lists, object, (permission) => isAllowed(tenant, permission)),
    [structure, schemas, lists, object, tenant],
  );
  // Only what the address names: without anything, the table of the object.
  const asked = placeOf(rest, "");
  const shown = asked && "table" in asked ? asked.table : "";
  const scope = useMemo(() => whole && scopeFor(whole, shown), [whole, shown]);
  const diagram = useMemo(() => scope && diagramOf(scope), [scope]);
  const texts = useMemo(
    () => ({
      title: scope ? titleOf(scope) : "",
      tableHelp: t.objects.tableHelp,
      linkHelp: t.objects.linkHelp,
      link: t.objects.link,
      zoomIn: t.objects.zoomIn,
      zoomOut: t.objects.zoomOut,
      zoom: t.objects.zoom,
      fit: t.objects.fit,
      focus: t.objects.focus,
      tidy: t.objects.tidy,
    }),
    [scope],
  );
  const open = useCallback(
    (place: Place | Selection) => void navigate(path(pathTo(object, place))),
    // oxlint-disable-next-line react/exhaustive-deps -- the paths of a tenant do not change
    [navigate, object, tenant.id],
  );
  const context = useMemo(
    () => scope && { scope, open, arrival: (state ?? {}) as Arrival },
    [scope, open, state],
  );
  const place = whole && placeOf(rest, whole.main.key);
  if (!whole || !scope || !diagram || !context || !place || !exists(place)) return <UnknownPage />;
  // The address of a list may be that of another object, which used it before.
  const home = scope !== whole ? objectOf(whole, shown) : object;
  if (home !== object) return <Navigate to={path(pathTo(home, place))} state={state} replace />;

  // Alone, a list has nothing to be arranged with. On a touch screen, a finger that only goes
  // through the diagram often takes a table: nothing is changed for everyone.
  const kept = scope === whole;
  const touch = !matchMedia("(pointer: fine)").matches;
  // Whatever the settings: a lock holds what the work depends on, not how it is drawn.
  const allowed = can("schemas.write");
  const shared = kept && allowed && !touch;

  function exists(place: Place): boolean {
    switch (place.kind) {
      case "link":
        return scope!.links.some(({ key }) => key === place.link);
      case "norm":
        return norms.some(({ key }) => key === place.norm);
      case "newNorm":
        return true;
      default:
        return tableOf(scope!, place.table) !== undefined;
    }
  }
  return (
    <CurrentObject value={context}>
      <div className="objects" style={grid.style}>
        <Choices
          scope={whole}
          shown={tableOf(scope, shown)}
          norms={norms}
          norm={place.kind === "norm" ? place.norm : null}
        />
        <div className="objects-diagram">
          <ErrorNote error={arrange.error} />
          {unkept === object && kept && !shared && (
            <output className="banner warm">
              <span>
                <strong>{t.objects.unkept}</strong> {allowed ? t.objects.unkeptTouch : lock}
              </span>
            </output>
          )}
          <Diagram
            {...diagram}
            selected={selectionOf(scope, place)}
            onSelect={open}
            opening={opening}
            {...(kept && layouts[object] && { places: layouts[object] })}
            onMove={shared ? arrange.mutate : () => setUnkept(object)}
            {...(shared && { onTidy: () => setTidying(true) })}
            legend={<Legend />}
            texts={texts}
            locale={culture}
          />
        </div>
        <Panel
          path={pathname}
          place={place}
          norms={norms}
          used={used}
          edge={grid.edge}
        />
        {tidying && (
          <Dialog title={t.objects.tidy} onClose={() => setTidying(false)}>
            <p>{t.objects.tidyHelp(tenant.name)}</p>
            <div className="row">
              <Button
                primary
                onClick={() => {
                  arrange.mutate(null);
                  setTidying(false);
                }}
              >
                {t.objects.tidyConfirm}
              </Button>
              <Button onClick={() => setTidying(false)}>{t.common.cancel}</Button>
            </div>
          </Dialog>
        )}
      </div>
    </CurrentObject>
  );
}

function titleOf({ main, tables }: Scope) {
  const [first] = tables;
  return first!.kind === "list"
    ? t.objects.diagramOfList(ownName(first!.names))
    : t.objects.diagramOf(ownName(main.one));
}

const CHOICES = "objects-choices";
const OPENING: Arrival = { opening: true };

interface ChoicesProps {
  scope: Scope;
  /** The table in the grid. */
  shown?: StructureTable | undefined;
  norms: Norm[];
  /** Key of the norm in the grid. */
  norm?: string | null;
  /** They are shown instead of an object. */
  guards?: boolean;
}

/** What can be opened. */
export function Choices({ scope, shown, norms, norm = null, guards = false }: ChoicesProps) {
  const { tenant, production, path } = useTenant();
  const navigate = useNavigate();
  const fold = useFold("crm.objects.choices");
  const { structure, main } = scope;
  const objects = objectsOf(structure);
  const list = shown && isOwn(shown) ? shown.key : null;
  // A copy is one of the same company.
  const { name: company } = production ?? tenant;
  return (
    <div className="objects-side">
      <div id={CHOICES} hidden={fold.folded} className="objects-choices stack">
        <h1>{t.objects.title}</h1>
        <Select
          label={t.objects.module}
          value={main.block}
          options={structure.blocks.map(({ key, names }) => ({ value: key, label: ownName(names) }))}
          onChange={(block) => {
            const first = objects.find((table) => table.block === block);
            if (first) void navigate(path(pathTo(first.object)));
          }}
        />
        <nav aria-label={t.objects.itsObjects}>
          <h2>{t.objects.itsObjects}</h2>
          <ul>
            {objects
              .filter(({ block }) => block === main.block)
              .map(({ key, object, one }) => (
                <li key={key}>
                  <Link
                    to={path(pathTo(object))}
                    state={OPENING}
                    aria-current={!guards && !list && !norm && object === main.object ? "true" : undefined}
                  >
                    {capital(ownName(one))}
                  </Link>
                </li>
              ))}
          </ul>
        </nav>
        <nav aria-label={t.guards.title} className="objects-lists">
          <ul>
            <li>
              <Link to={path("objets/guards")} aria-current={guards ? "true" : undefined}>
                {t.guards.title}
              </Link>
            </li>
          </ul>
        </nav>
        <Made
          title={t.objects.ownLists(company)}
          items={scope.ownLists.map(({ key, labels }) => ({
            key,
            name: named(labels),
            to: pathTo(objectOf(scope, key), { kind: "table", table: key }),
            used: listUsers(scope, key).length > 0,
          }))}
          current={list}
        />
        <Made
          title={t.norms.own(company)}
          items={norms.map(({ key, labels }) => ({
            key,
            name: named(labels),
            to: pathTo(main.object, { kind: "norm", norm: key }),
            used: normUsers(scope, key).length > 0,
          }))}
          current={norm}
        />
      </div>
      <FoldButton
        {...fold}
        controls={CHOICES}
        hide={t.objects.hideChoices}
        show={t.objects.showChoices}
      />
    </div>
  );
}

interface MadeProps {
  title: string;
  items: { key: string; name: string; to: string; used: boolean }[];
  /** Key of the one in the grid. */
  current: string | null;
}

/** What the tenant made for its fields. */
function Made({ title, items, current }: MadeProps) {
  const { path } = useTenant();
  if (items.length === 0) return null;
  return (
    <nav aria-label={title} className="objects-lists">
      <h2>{title}</h2>
      <ul>
        {items
          .toSorted((a, b) => a.name.localeCompare(b.name, culture))
          .map(({ key, name, to, used }) => (
            <li key={key}>
              <Link
                to={path(to)}
                state={OPENING}
                aria-current={key === current ? "true" : undefined}
              >
                {name}
                {!used && <small>{t.objects.noUser}</small>}
              </Link>
            </li>
          ))}
      </ul>
    </nav>
  );
}

function Legend() {
  const { tenant } = useTenant();
  return (
    <>
      <span className="dg-key">{t.objects.object}</span>
      <span className="dg-key dg-linked">{t.objects.part}</span>
      <span className="dg-key dg-list">{t.objects.list}</span>
      <span className="dg-added">{t.objects.addedBy(tenant.name)}</span>
    </>
  );
}

interface PanelProps {
  path: string;
  place: Place;
  norms: Norm[];
  used: string[];
  edge: ReactNode;
}

const GRID = "objects-grid";

/** Where the grid is. On a phone it is below the diagram: goes to it. */
function Panel({ path, place, norms, used, edge }: PanelProps) {
  const panel = useRef<HTMLDivElement>(null);
  const inside = useRef(false);
  const shown = useRef(path);
  // The button pressed is gone with the previous grid: the focus is not lost.
  const takeFocus = useCallback(() => {
    if (inside.current && document.activeElement === document.body) {
      panel.current?.querySelector<HTMLElement>("h2")?.focus({ preventScroll: true });
    }
  }, []);
  useEffect(() => {
    if (shown.current === path) return;
    shown.current = path;
    if (matchMedia("(max-width: 800px)").matches) panel.current?.scrollIntoView();
  }, [path]);
  return (
    <SidePanel
      edge={edge}
      ref={panel}
      onFocus={() => {
        inside.current = true;
      }}
      onBlur={({ relatedTarget, currentTarget }) => {
        if (relatedTarget && !currentTarget.contains(relatedTarget)) inside.current = false;
      }}
    >
      {/* Nothing typed for something is kept for something else. */}
      <Details key={path} place={place} norms={norms} used={used} onShown={takeFocus} />
    </SidePanel>
  );
}

/** What can be hidden, or made wider with its `edge`. */
export function SidePanel({
  edge,
  children,
  ...props
}: Omit<ComponentProps<"div">, "id" | "hidden" | "className"> & { edge: ReactNode }) {
  const fold = useFold("crm.objects.gridHidden");
  return (
    <div className="objects-panel">
      <FoldButton
        {...fold}
        side="right"
        controls={GRID}
        hide={t.objects.hideGrid}
        show={t.objects.showGrid}
      />
      <div {...props} id={GRID} hidden={fold.folded} className="objects-grid">
        {edge}
        {children}
      </div>
    </div>
  );
}

interface DetailsProps {
  place: Place;
  norms: Norm[];
  used: string[];
  /** Once it is there, and not only loading. */
  onShown: () => void;
}

function Details({ place, norms, used, onShown }: DetailsProps) {
  const { scope } = useObject();
  useLayoutEffect(onShown, [onShown]);
  if (place.kind === "link") {
    return <LinkGrid link={scope.links.find(({ key }) => key === place.link)!} />;
  }
  if (place.kind === "norm") {
    return <NormGrid norm={norms.find(({ key }) => key === place.norm)!} />;
  }
  if (place.kind === "newNorm") return <NewNormGrid />;
  const table = tableOf(scope, place.table)!;
  switch (place.kind) {
    case "table":
      if (table.kind === "relation") return <LinkGrid link={linkOf(scope, table)!} />;
      return table.kind === "list" ? (
        <Values table={table} place={place} onShown={onShown} />
      ) : (
        <TableGrid table={table} />
      );
    case "field": {
      const native = nativeFields(scope, table).find(({ field }) => field.key === place.field);
      if (native) return <NativeFieldGrid table={table} {...native} />;
      const added = addedField(scope, table, place.field);
      if (!added) return <UnknownPage />;
      return <AddedFieldGrid {...added} used={used.includes(place.field)} />;
    }
    case "newField": {
      const added = place.group ? addedField(scope, table, place.group) : undefined;
      const group = added?.field;
      if (!table.target || (place.group && !group?.nested_schema_id)) return <UnknownPage />;
      return <NewFieldGrid table={added?.table ?? table} group={group} />;
    }
    case "value":
    case "newValue":
      return table.kind === "list" ? <Values table={table} place={place} onShown={onShown} /> : <UnknownPage />;
  }
}

/** A list, or one of its values. */
function Values({
  table,
  place,
  onShown,
}: Pick<DetailsProps, "onShown"> & {
  table: StructureTable;
  place: Extract<Place, { kind: "table" | "value" | "newValue" }>;
}) {
  const { data, error, refetch } = useValues(table.values!.path);
  const loaded = data !== undefined;
  useLayoutEffect(() => {
    if (loaded) onShown();
  }, [loaded, onShown]);
  if (!data) {
    return error ? <LoadFailure error={error} retry={() => void refetch()} /> : <Loading />;
  }
  if (place.kind === "table") return <ListGrid table={table} values={data} />;
  if (place.kind === "newValue") {
    const known = !place.parent || data.some(({ id }) => id === place.parent);
    return known && (!place.parent || table.values!.tree) ? (
      <NewValueGrid table={table} values={data} parent={place.parent} />
    ) : (
      <UnknownPage />
    );
  }
  const value = data.find(({ id }) => id === place.value);
  return value ? <ValueGrid table={table} values={data} value={value} /> : <UnknownPage />;
}

/** The screen « Propriétés » is now a part of this one: its addresses still work. */
export function OldProperties() {
  const { id } = useParams();
  const [params] = useSearchParams();
  const { path } = useTenant();
  const { data, waiting } = useData();
  if (!data) return waiting;
  const { structure, schemas } = data;
  const objects = objectsOf(structure);
  if (!id) {
    const table = objects.find(({ target }) => target === params.get("table")) ?? objects[0]!;
    return <Navigate to={path(pathTo(table.object))} replace />;
  }
  for (const table of objects) {
    const scope = scopeOf(structure, schemas, [], table.object, () => true)!;
    if (addedField(scope, table, id)) {
      const place: Place = { kind: "field", table: table.key, field: id };
      return <Navigate to={path(pathTo(table.object, place))} replace />;
    }
  }
  return <UnknownPage />;
}
