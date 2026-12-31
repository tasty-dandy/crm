import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { Link, Navigate, NavLink, useLocation, useNavigate, useParams, useSearchParams } from "react-router";
import type { ExtendedSchema } from "../schema.ts";
import type { OwnModule } from "../../../api/types/OwnModule.ts";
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
import {
  Button,
  Dialog,
  ErrorNote,
  LoadFailure,
  Loading,
  usePageTitle,
} from "../../../ui/controls.tsx";
import { Icon } from "../../../ui/Icon.tsx";
import { ItsWidgets } from "../../widgets/build/ItsWidgets.tsx";
import { ItsServices } from "../../services/ItsServices.tsx";
import { eventsPath } from "../../events/address.ts";
import { ItsEvents } from "../../events/ItsEvents.tsx";
import { ItsWorkflows } from "../../workflows/ItsWorkflows.tsx";
import { ItsForms } from "../../widgets/forms/ItsForms.tsx";
import { ItsPages } from "../../widgets/pages/ItsPages.tsx";
import { ownObjectName, ownTableName } from "../keys.ts";
import { useLinkedTables, useLists, useNorms, useOwnModules, useOwnObjects, useSchemas, useUsedFields } from "../queries.ts";
import { ArchivePage } from "./Archives.tsx";
import { AddedFieldGrid, NativeFieldGrid, NewFieldGrid } from "./FieldGrid.tsx";
import { LinkedGrid, NewLinkedGrid } from "./LinkedGrid.tsx";
import { LinkGrid } from "./LinkGrid.tsx";
import { ItsObjects, Layout, Side } from "./Layout.tsx";
import { ListGrid, NewValueGrid, ValueGrid } from "./ListGrid.tsx";
import { ModulePage, NewModulePage } from "./ModulePages.tsx";
import { NewNormGrid, NormGrid } from "./NormGrid.tsx";
import {
  addedField,
  isElsewhere,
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
  objectsOf,
  withTargets,
} from "./model.ts";
import { isOwn } from "./ownLists.ts";
import { ObjectGrid } from "./ObjectGrid.tsx";
import { ARCHIVES, NEW_MODULE, OWN_MODULES, pathTo, type Place, placeOf } from "./place.ts";
import { References, ReferenceOf, Tabs } from "./References.tsx";
import { useArrange, useLayouts, useStructure, useValues } from "./queries.ts";
import { type Arrival, CurrentObject, type Picking, useObject } from "./scope.ts";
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
  const modules = useOwnModules();
  if (modules.data && structure.data && schemas.data && lists.data && norms.data && used.data && layouts.data) {
    return {
      data: {
        structure: structure.data,
        modules: modules.data,
        schemas: schemas.data,
        lists: lists.data,
        norms: norms.data.filter(({ module }) => !module),
        used: used.data,
        layouts: layouts.data,
      },
    };
  }
  const failed = [structure, modules, schemas, lists, norms, used, layouts].find((query) => query.error);
  return {
    waiting: failed ? (
      <LoadFailure error={failed.error} retry={() => void failed.refetch()} />
    ) : (
      <Loading />
    ),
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
  if (object === NEW_MODULE) return <NewModulePage {...data} />;
  if (object === ARCHIVES) return <ArchivePage {...data} />;
  if (object === OWN_MODULES) return <ModulePage {...data} />;
  return <ObjectPage key={object} object={object} {...data} />;
}

interface Props {
  object: string;
  structure: Structure;
  /** Those that the tenant made. */
  modules: OwnModule[];
  schemas: ExtendedSchema[];
  lists: ValueList[];
  /** Those that the tenant made. */
  norms: Norm[];
  used: string[];
  /** Where the tables were moved to, by object. */
  layouts: Record<string, Record<string, TablePlace>>;
}

function ObjectPage({ object, structure, modules, schemas, lists, norms, used, layouts }: Props) {
  const { tenant, path, can } = useTenant();
  const navigate = useNavigate();
  const arrange = useArrange(object);
  // Already read, for the menu.
  const own = useOwnObjects().data?.find((one) => ownObjectName(one) === object);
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
  const [asking, setAsking] = useState<Picking & { path: string }>();
  // Given up with the field that asked for it.
  const picking = asking?.path === pathname ? asking : undefined;
  const pick = useCallback(
    (picking: Picking | null) =>
      setAsking(picking ? { ...picking, path: pathname } : undefined),
    [pathname],
  );
  const diagram = useMemo(
    () => scope && diagramOf(picking ? withTargets(scope, picking.targets) : scope),
    [scope, picking],
  );
  const pointed = useMemo(
    () =>
      scope && picking && {
        tables: objectsOf(scope.structure)
          .filter(({ target }) => target && picking.targets.includes(target))
          .map(({ key }) => key),
        onPick(key: string) {
          const table = scope.structure.tables.find((one) => one.key === key);
          setAsking(undefined);
          picking.onPick(table!.target!);
        },
      },
    [scope, picking],
  );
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
    () => scope && { scope, open, pick, arrival: (state ?? {}) as Arrival },
    [scope, open, pick, state],
  );
  const place = whole && placeOf(rest, whole.main.key);
  if (!whole || !scope || !diagram || !context || !place || !exists(place)) return <UnknownPage />;
  // The address of a list may be that of another object, which used it before.
  const home = scope !== whole ? objectOf(whole, shown) : object;
  if (home !== object) return <Navigate to={path(pathTo(home, place))} state={state} replace />;

  // Alone, a list has nothing to be arranged with. On a touch screen, a finger that only goes
  // through the diagram often takes a table: nothing is changed for everyone.
  const kept = scope === whole;
  const inReference = ["references", "reference", "newReference"].includes(place.kind);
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
      case "newTable":
        return whole!.main.target !== null && can("schemas.create_modules");
      case "references":
      case "reference":
      case "newReference":
        return own !== undefined && can("schemas.write");
      default:
        return tableOf(scope!, place.table) !== undefined;
    }
  }
  return (
    <CurrentObject value={context}>
      <Layout
        side={
          <Choices
            scope={whole}
            modules={modules}
            shown={tableOf(scope, shown)}
            norms={norms}
            place={place}
          />
        }
        path={pathname}
        {...(place.kind !== "references" && {
          grid: (onShown) => (
            <Details modules={modules} place={place} norms={norms} used={used} onShown={onShown} />
          ),
        })}
      >
        <div className="objects-middle">
          {own && allowed && <Tabs object={own} inReference={inReference} />}
          {own && inReference ? (
            <References object={own} selected={place.kind === "reference" ? place.reference : null} />
          ) : (
            <div className="objects-diagram">
              <ErrorNote error={arrange.error} />
              {picking && <PickNote onCancel={() => setAsking(undefined)} />}
              {!picking && unkept === object && kept && !shared && (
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
                picking={pointed ?? undefined}
                opening={opening}
                {...(kept && layouts[object] && { places: layouts[object] })}
                onMove={shared ? arrange.mutate : () => setUnkept(object)}
                {...(shared && { onTidy: () => setTidying(true) })}
                legend={<Legend />}
                texts={texts}
                locale={culture}
              />
            </div>
          )}
        </div>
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
      </Layout>
    </CurrentObject>
  );
}

/** Tells what to do in the diagram. The focus comes here, then goes back to the field. */
function PickNote({ onCancel }: { onCancel: () => void }) {
  const note = useRef<HTMLDivElement>(null);
  const cancel = useRef(onCancel);
  useEffect(() => {
    cancel.current = onCancel;
  });
  useEffect(() => {
    const from = document.activeElement;
    // On a phone, the diagram is above the field.
    note.current!.scrollIntoView({ block: "nearest" });
    note.current!.querySelector("button")!.focus();
    const onKey = ({ key }: KeyboardEvent) => {
      if (key === "Escape") cancel.current();
    };
    document.addEventListener("keydown", onKey, true);
    return () => {
      document.removeEventListener("keydown", onKey, true);
      // Not away from the list, for whoever chose there after all.
      if (from instanceof HTMLElement && !(document.activeElement instanceof HTMLSelectElement)) {
        from.focus();
      }
    };
  }, []);
  return (
    <div ref={note} className="banner objects-pick">
      <output>
        <strong>{t.links.picking}</strong>
      </output>
      <Button onClick={onCancel}>{t.common.cancel}</Button>
    </div>
  );
}

function titleOf({ main, tables }: Scope) {
  const [first] = tables;
  return first!.kind === "list"
    ? t.objects.diagramOfList(ownName(first!.names))
    : t.objects.diagramOf(ownName(main.one));
}

const OPENING: Arrival = { opening: true };

interface ChoicesProps {
  scope: Scope;
  /** The table in the grid. */
  shown?: StructureTable | undefined;
  modules: OwnModule[];
  norms: Norm[];
  /** `null`: the guards, the presets or a widget are shown instead of an object. */
  place: Place | null;
}

/** What can be opened. */
export function Choices({ scope, shown, modules, norms, place }: ChoicesProps) {
  const { tenant, production, path, can } = useTenant();
  const { structure, main } = scope;
  const list = shown && isOwn(shown) ? shown.key : null;
  /** Its lists: those that nothing says the module of are with the objects of the CRM. */
  const ownModule = modules.some(({ key }) => key === main.block) ? main.block : null;
  const norm = place?.kind === "norm" ? place.norm : null;
  const newNorm = place?.kind === "newNorm";
  // A copy is one of the same company.
  const { name: company } = production ?? tenant;
  return (
    <Side structure={structure} modules={modules} module={main.block}>
        <ItsObjects
          structure={structure}
          modules={modules}
          module={main.block}
          current={place && !list && !norm && !newNorm ? main.object : null}
        />
        <ItsWidgets structure={structure} module={main.block} />
        {ownModule !== null && (
          <>
            <ItsForms module={ownModule} />
            <ItsServices module={ownModule} />
            <ItsWorkflows module={ownModule} />
            <ItsEvents module={ownModule} />
          </>
        )}
        <ItsPages structure={structure} module={main.block} />
        <nav aria-label={`${t.guards.title}, ${t.presets.title}`} className="objects-lists">
          <ul>
            <li>
              <NavLink to={path("objets/guards")}>{t.guards.title}</NavLink>
            </li>
            {ownModule === null && (
              <li>
                <NavLink to={path(eventsPath)}>{t.events.seeAll}</NavLink>
              </li>
            )}
            <li>
              <NavLink to={path("objets/presets")}>{t.presets.title}</NavLink>
            </li>
          </ul>
        </nav>
        <Made
          title={t.objects.ownLists(company)}
          items={scope.ownLists.filter(({ module }) => module === ownModule).map(({ key, labels }) => ({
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
          {...(can("schemas.write") &&
            !tenant.settings_locked && {
              add: {
                label: t.norms.add,
                to: pathTo(main.object, { kind: "newNorm" }),
                current: newNorm,
              },
            })}
        />
    </Side>
  );
}

interface MadeProps {
  title: string;
  items: { key: string; name: string; to: string; used: boolean }[];
  /** Key of the one in the grid. */
  current: string | null;
  /** To make another one. */
  add?: { label: string; to: string; current: boolean };
}

/** What the tenant made for its fields. */
function Made({ title, items, current, add }: MadeProps) {
  const { path } = useTenant();
  if (items.length === 0 && !add) return null;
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
        {add && (
          <li key="+">
            <Link
              className="objects-add"
              to={path(add.to)}
              state={OPENING}
              aria-current={add.current ? "true" : undefined}
            >
              <Icon name="plus" size={16} /> {add.label}
            </Link>
          </li>
        )}
      </ul>
    </nav>
  );
}

function Legend() {
  const { tenant } = useTenant();
  const { scope } = useObject();
  return (
    <>
      <span className="dg-key">{t.objects.object}</span>
      {scope.tables.some((table) => isElsewhere(scope, table)) && (
        <span className="dg-key dg-dotted">{t.links.elsewhereShort}</span>
      )}
      <span className="dg-key dg-linked">{t.objects.part}</span>
      <span className="dg-key dg-list">{t.objects.list}</span>
      <span className="dg-added">{t.objects.addedBy(tenant.name)}</span>
    </>
  );
}

interface DetailsProps {
  modules: OwnModule[];
  place: Place;
  norms: Norm[];
  used: string[];
  /** Once it is there, and not only loading. */
  onShown: () => void;
}

function Details({ modules, place, norms, used, onShown }: DetailsProps) {
  const { scope } = useObject();
  useLayoutEffect(onShown, [onShown]);
  if (place.kind === "link") {
    return <LinkGrid link={scope.links.find(({ key }) => key === place.link)!} />;
  }
  if (place.kind === "norm") {
    return <NormGrid norm={norms.find(({ key }) => key === place.norm)!} />;
  }
  if (place.kind === "newNorm") return <NewNormGrid />;
  if (place.kind === "newTable") return <NewLinkedGrid modules={modules} />;
  if (place.kind === "references") return null;
  if (place.kind === "reference") return <ReferenceOf id={place.reference} />;
  if (place.kind === "newReference") return <ReferenceOf id={null} />;
  const table = tableOf(scope, place.table)!;
  switch (place.kind) {
    case "table":
      if (table.kind === "relation") return <LinkGrid link={linkOf(scope, table)!} />;
      return table.kind === "list" ? (
        <Values table={table} place={place} onShown={onShown} />
      ) : (
        <OwnOr table={table} modules={modules} />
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

/** An object can be named again when the tenant made it, and so can a table that it linked. */
function OwnOr({ table, modules }: { table: StructureTable; modules: OwnModule[] }) {
  const { scope } = useObject();
  const object = useOwnObjects().data?.find((one) => ownTableName(one) === table.key);
  const linked = useLinkedTables().data?.find((one) => one.table === table.key);
  const module = modules.find(({ key }) => key === (object ?? linked)?.module);
  if (isElsewhere(scope, table)) return <TableGrid table={table} />;
  if (module && object) return <ObjectGrid table={table} object={object} module={module} />;
  if (module && linked) return <LinkedGrid table={table} linked={linked} module={module} />;
  return <TableGrid table={table} />;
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
