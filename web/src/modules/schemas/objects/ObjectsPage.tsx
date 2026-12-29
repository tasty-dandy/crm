import { useCallback, useEffect, useLayoutEffect, useMemo, useRef } from "react";
import { Link, Navigate, useLocation, useNavigate, useParams, useSearchParams } from "react-router";
import type { SchemaDetail } from "../../../api/types/SchemaDetail.ts";
import type { Structure } from "../../../api/types/Structure.ts";
import type { StructureTable } from "../../../api/types/StructureTable.ts";
import { isAllowed, useTenant } from "../../../core/tenant.ts";
import { UnknownPage } from "../../../core/TenantShell.tsx";
import { Diagram, type Selection } from "../../../diagram/index.ts";
import { culture, t } from "../../../i18n/index.ts";
import { ownName } from "../../../i18n/names.ts";
import { capital } from "../../../i18n/words.ts";
import { LoadFailure, Loading, Select, usePageTitle } from "../../../ui/controls.tsx";
import { useSchemas, useUsedFields } from "../queries.ts";
import { AddedFieldGrid, NativeFieldGrid, NewFieldGrid } from "./FieldGrid.tsx";
import { LinkGrid } from "./LinkGrid.tsx";
import { ListGrid, NewValueGrid, ValueGrid } from "./ListGrid.tsx";
import { addedField, diagramOf, nativeFields, scopeOf, selectionOf, tableOf } from "./model.ts";
import { pathTo, type Place, placeOf } from "./place.ts";
import { useStructure, useValues } from "./queries.ts";
import { type Arrival, CurrentObject, useObject } from "./scope.ts";
import { TableGrid } from "./TableGrid.tsx";
import "./objects.css";

/** Loads what every page here needs. */
function useData() {
  const structure = useStructure();
  const schemas = useSchemas();
  const used = useUsedFields();
  if (structure.data && schemas.data && used.data) {
    return { data: { structure: structure.data, schemas: schemas.data, used: used.data } };
  }
  const failed = [structure, schemas, used].find((query) => query.error);
  return {
    waiting: failed ? (
      <LoadFailure error={failed.error} retry={() => void failed.refetch()} />
    ) : (
      <Loading />
    ),
  };
}

const objectsOf = ({ tables }: Structure) => tables.filter(({ kind }) => kind === "object");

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
  schemas: SchemaDetail[];
  used: string[];
}

function ObjectPage({ object, structure, schemas, used }: Props) {
  const { tenant, path } = useTenant();
  const navigate = useNavigate();
  const { "*": rest = "" } = useParams();
  const { state, pathname } = useLocation();
  const scope = useMemo(
    () => scopeOf(structure, schemas, object, (permission) => isAllowed(tenant, permission)),
    [structure, schemas, object, tenant],
  );
  const diagram = useMemo(() => scope && diagramOf(scope), [scope]);
  const texts = useMemo(
    () => ({
      title: scope ? t.objects.diagramOf(ownName(scope.main.one)) : "",
      tableHelp: t.objects.tableHelp,
      linkHelp: t.objects.linkHelp,
      link: t.objects.link,
      zoomIn: t.objects.zoomIn,
      zoomOut: t.objects.zoomOut,
      zoom: t.objects.zoom,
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
  const place = scope && placeOf(rest, scope.main.key);
  if (!scope || !diagram || !context || !place || !exists(place)) return <UnknownPage />;

  function exists(place: Place): boolean {
    return place.kind === "link"
      ? scope!.links.some(({ key }) => key === place.link)
      : tableOf(scope!, place.table) !== undefined;
  }
  return (
    <CurrentObject value={context}>
      <div className="objects">
        <Choices structure={structure} main={scope.main} />
        <div className="objects-diagram">
          <Diagram
            {...diagram}
            selected={selectionOf(scope, place)}
            onSelect={open}
            legend={<Legend />}
            texts={texts}
            locale={culture}
          />
        </div>
        <Panel path={pathname} place={place} used={used} />
      </div>
    </CurrentObject>
  );
}

function Choices({ structure, main }: { structure: Structure; main: StructureTable }) {
  const { path } = useTenant();
  const navigate = useNavigate();
  const objects = objectsOf(structure);
  return (
    <div className="objects-choices stack">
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
                  aria-current={object === main.object ? "true" : undefined}
                >
                  {capital(ownName(one))}
                </Link>
              </li>
            ))}
        </ul>
      </nav>
    </div>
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

/** Where the grid is. On a phone it is below the diagram: goes to it. */
function Panel({ path, place, used }: { path: string; place: Place; used: string[] }) {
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
    // Only watches where the focus is.
    // oxlint-disable-next-line jsx-a11y/no-static-element-interactions
    <div
      ref={panel}
      className="objects-grid"
      onFocus={() => {
        inside.current = true;
      }}
      onBlur={({ relatedTarget, currentTarget }) => {
        if (relatedTarget && !currentTarget.contains(relatedTarget)) inside.current = false;
      }}
    >
      {/* Nothing typed for something is kept for something else. */}
      <Details key={path} place={place} used={used} onShown={takeFocus} />
    </div>
  );
}

interface DetailsProps {
  place: Place;
  used: string[];
  /** Once it is there, and not only loading. */
  onShown: () => void;
}

function Details({ place, used, onShown }: DetailsProps) {
  const { scope } = useObject();
  useLayoutEffect(onShown, [onShown]);
  if (place.kind === "link") {
    return <LinkGrid link={scope.links.find(({ key }) => key === place.link)!} />;
  }
  const table = tableOf(scope, place.table)!;
  switch (place.kind) {
    case "table":
      return table.kind === "list" ? (
        <Values table={table} place={place} onShown={onShown} />
      ) : (
        <TableGrid table={table} />
      );
    case "field": {
      const native = nativeFields(scope, table).find(({ field }) => field.key === place.field);
      if (native) return <NativeFieldGrid table={table} {...native} />;
      const field = addedField(scope, table, place.field);
      if (!field) return <UnknownPage />;
      return <AddedFieldGrid table={table} field={field} used={used.includes(field.id)} />;
    }
    case "newField": {
      const group = place.group ? addedField(scope, table, place.group) : undefined;
      if (!table.target || (place.group && !group?.nested_schema_id)) return <UnknownPage />;
      return <NewFieldGrid table={table} group={group} />;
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
    const scope = scopeOf(structure, schemas, table.object, () => true)!;
    const field = addedField(scope, table, id);
    if (field) {
      const place: Place = { kind: "field", table: table.key, field: id };
      return <Navigate to={path(pathTo(table.object, place))} replace />;
    }
  }
  return <UnknownPage />;
}
