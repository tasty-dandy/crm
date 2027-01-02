/** What the pages of the objects and those of the modules have in common. */
import {
  type CSSProperties,
  type ReactNode,
  useCallback,
  useEffect,
  useId,
  useRef,
  useState,
} from "react";
import { Link, useLocation, useNavigate } from "react-router";
import type { ModuleArchive } from "../../../api/types/ModuleArchive.ts";
import type { OwnModule } from "../../../api/types/OwnModule.ts";
import type { Structure } from "../../../api/types/Structure.ts";
import { useTenant } from "../../../core/tenant.ts";
import { culture, t } from "../../../i18n/index.ts";
import { named, ownName } from "../../../i18n/names.ts";
import { capital } from "../../../i18n/words.ts";
import { Select } from "../../../ui/controls.tsx";
import { FoldButton, useFold } from "../../../ui/Fold.tsx";
import { Icon } from "../../../ui/Icon.tsx";
import { RevealProvider, SavesOnTop } from "../../../ui/Saving.tsx";
import { Splitter, useWidth } from "../../../ui/Splitter.tsx";
import { useArchives } from "../queries.ts";
import { pathToArchive } from "./archives.ts";
import { Family } from "./Family.tsx";
import { objectsOf, specializationsIn } from "./model.ts";
import { NEW_OBJECT, newModulePath, pathTo, pathToModule, pathToNewObject } from "./place.ts";
import { useModuleActions } from "./queries.ts";
import type { Arrival } from "./scope.ts";
import "./objects.css";

/** What can be opened, something in the middle, and the grid if there is one. */
export function Layout({
  side,
  path,
  grid,
  wide = false,
  children,
}: {
  /** What can be opened. Nothing on a page about a single thing. */
  side?: ReactNode;
  /** Of what is in the grid. */
  path: string;
  grid?: PanelProps["children"];
  /** There is much to set in it. */
  wide?: boolean;
  children: ReactNode;
}) {
  const width = useWidth(wide ? "crm.objects.grid.wide" : "crm.objects.grid", {
    usual: wide ? 400 : 300,
    min: 260,
    max: 800,
  });
  const { tenant, production } = useTenant();
  return (
    // A copy has its band, and where everything is locked there is nothing to save.
    <SavesOnTop bar={!production && !tenant.settings_locked}>
      <div
        className={`objects${grid ? "" : " gridless"}${side ? "" : " sideless"}`}
        style={{ "--grid-width": `${width.width}px` } as CSSProperties}
      >
        {side}
        {children}
        {grid && (
          <Panel path={path} edge={<Splitter label={t.objects.gridWidth} {...width} />}>
            {grid}
          </Panel>
        )}
      </div>
    </SavesOnTop>
  );
}

const CHOICES = "objects-choices";

/** On the left: the module, and what is in it. */
export function Side({
  structure,
  modules,
  module,
  archived,
  children,
}: {
  structure: Structure;
  modules: OwnModule[];
  /** Key of the one on the screen, `null` for a new one. */
  module: string | null;
  /** The one on the screen, if it is archived. */
  archived?: ModuleArchive | undefined;
  children: ReactNode;
}) {
  const { can, path } = useTenant();
  const navigate = useNavigate();
  const { pathname } = useLocation();
  const fold = useFold("crm.objects.choices");
  /** On a phone: whether someone opened it or closed it, and where. */
  const [revealed, setRevealed] = useState<{ on: string; open: boolean }>();
  const own = modules
    .map(({ key, labels }) => ({ value: pathToModule(key), label: named(labels), key }))
    .toSorted((a, b) => a.label.localeCompare(b.label, culture));
  // Their value is where they lead.
  const blocks = structure.blocks.flatMap(({ key, names }) => {
    const first = objectsOf(structure).find(({ block }) => block === key);
    return first ? [{ value: pathTo(first.object), label: ownName(names), key }] : [];
  });
  const aside = (useArchives().data ?? [])
    .filter(({ kind }) => kind === "module")
    .map((one) => ({ value: pathToArchive(one), label: named(one.labels), key: `- ${one.key}` }))
    .toSorted((a, b) => a.label.localeCompare(b.label, culture));
  const shown = archived ? `- ${archived.key}` : module;
  const options = [
    ...blocks,
    ...own,
    ...aside.map((one) => ({ ...one, group: t.removal.archives })),
    ...((module === null && !archived) || can("schemas.create_modules")
      ? [{ value: newModulePath, label: `＋ ${t.modules.add}`, key: null }]
      : []),
  ];
  const chosen = options.find(({ key }) => key === shown);
  // On a phone all of it is above the rest: only the page of the module shows it at once.
  const home = shown !== null && chosen !== undefined && path(chosen.value) === pathname;
  const open = revealed?.on === pathname ? revealed.open : home;
  return (
    <div className="objects-side">
      <button
        type="button"
        className="objects-reveal"
        aria-expanded={open}
        aria-controls={CHOICES}
        onClick={() => setRevealed({ on: pathname, open: !open })}
      >
        <Icon name={open ? "down" : "right"} size={16} />
        <span>
          {t.objects.title}
          {chosen && ` · ${chosen.label}`}
        </span>
      </button>
      <div
        id={CHOICES}
        hidden={fold.folded}
        className={`objects-choices stack${open ? "" : " away"}`}
      >
        <h1>{t.objects.title}</h1>
        <Select
          label={t.objects.module}
          value={chosen?.value ?? ""}
          options={options}
          onChange={(to) => void navigate(path(to))}
        />
        {children}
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

/** Shows the whole diagram, not only what is chosen in it. */
export const OPENING: Arrival = { opening: true };

/** The objects of a module, and what makes another one in those of the tenant. */
export function ItsObjects({
  structure,
  modules,
  module,
  current,
}: {
  structure: Structure;
  modules: OwnModule[];
  module: string;
  /** The one on the screen: the name of an object, `NEW_OBJECT`, or where an archived one is. */
  current: string | null;
}) {
  const { can, path } = useTenant();
  const archived = useId();
  const own = modules.some(({ key }) => key === module);
  const archives = (useArchives().data ?? []).filter(
    (one) => one.kind !== "module" && one.module === module,
  );
  const specialized = specializationsIn(structure);
  const { tables = {} } = useModuleActions(module).data ?? {};
  const canDelete = (table: string) => tables[table]?.some(({ key, off }) => key === "delete" && !off) ?? false;
  return (
    <Family
      id="objects"
      title={t.objects.objects}
      intro={t.modules.emptyHelp}
      usual
      items={objectsOf(structure)
        .filter(({ block }) => block === module)
        .flatMap(({ key, object, one }) => [
          {
            key,
            label: capital(ownName(one)),
            to: pathTo(object),
            state: OPENING,
            current: object === current,
            deletable: canDelete(key),
          },
          // Those of its linked tables too.
          ...structure.tables
            .filter((table) => table.object === object && specialized.has(table.key))
            .map(({ key: table, names }) => ({
              key: table,
              label: ownName(names),
              to: pathTo(object, { kind: "table", table }),
              state: OPENING,
              current: table === current,
              under: true,
              deletable: canDelete(table),
            })),
        ])}
      add={
        own &&
        can("schemas.create_modules") && {
          label: t.modules.newObject,
          to: pathToNewObject(module),
          current: current === NEW_OBJECT,
        }
      }
      active={archives.some((one) => pathToArchive(one) === current)}
    >
      {archives.length > 0 && (
        <>
          <h4 id={archived}>{t.removal.archives}</h4>
          <ul aria-labelledby={archived}>
            {archives.map((one) => {
              const to = pathToArchive(one);
              return (
                <li key={to}>
                  <Link to={path(to)} aria-current={to === current ? "true" : undefined}>
                    {capital(named(one.labels))}
                  </Link>
                </li>
              );
            })}
          </ul>
        </>
      )}
    </Family>
  );
}

interface PanelProps {
  path: string;
  /** To change its width. */
  edge: ReactNode;
  /** `onShown`: to call once it is there, and not only loading. */
  children: (onShown: () => void) => ReactNode;
}

const GRID = "objects-grid";

/** Where the grid is. On a phone it is below the diagram: goes to it. */
function Panel({ path, edge, children }: PanelProps) {
  const panel = useRef<HTMLDivElement>(null);
  const inside = useRef(false);
  const shown = useRef(path);
  const fold = useFold("crm.objects.gridHidden");
  const reveal = () => fold.folded && fold.toggle();
  const { state, key } = useLocation();
  // The question is in the grid: it would not be seen.
  useEffect(() => {
    if ((state as Arrival | null)?.deleting) reveal();
    // oxlint-disable-next-line react/exhaustive-deps -- once for each time it is asked
  }, [key]);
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
    <div className="objects-panel">
      <FoldButton
        {...fold}
        side="right"
        controls={GRID}
        hide={t.objects.hideGrid}
        show={t.objects.showGrid}
      />
      {/* Only watches where the focus is. */}
      {/* oxlint-disable-next-line jsx-a11y/no-static-element-interactions */}
      <div
        ref={panel}
        id={GRID}
        hidden={fold.folded}
        className="objects-grid"
        onFocus={() => {
          inside.current = true;
        }}
        onBlur={({ relatedTarget, currentTarget }) => {
          if (relatedTarget && !currentTarget.contains(relatedTarget)) inside.current = false;
        }}
      >
        {edge}
        {/* Nothing typed for something is kept for something else. */}
        <RevealProvider value={reveal}>
          <Content key={path} grid={children} onShown={takeFocus} />
        </RevealProvider>
      </div>
    </div>
  );
}

const Content = ({ grid, onShown }: { grid: PanelProps["children"]; onShown: () => void }) =>
  grid(onShown);
