/** What the pages of the objects and those of the modules have in common. */
import {
  type CSSProperties,
  type ReactNode,
  useCallback,
  useEffect,
  useRef,
} from "react";
import { Link, useNavigate } from "react-router";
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
import { Splitter, useWidth } from "../../../ui/Splitter.tsx";
import { useArchives } from "../queries.ts";
import { pathToArchive } from "./archives.ts";
import { objectsOf } from "./model.ts";
import { NEW_OBJECT, newModulePath, pathTo, pathToModule, pathToNewObject } from "./place.ts";
import type { Arrival } from "./scope.ts";
import "./objects.css";

/** What can be opened, something in the middle, and the grid if there is one. */
export function Layout({
  side,
  path,
  grid,
  children,
}: {
  /** What can be opened. Nothing on a page about a single thing. */
  side?: ReactNode;
  /** Of what is in the grid. */
  path: string;
  grid?: PanelProps["children"];
  children: ReactNode;
}) {
  const width = useWidth("crm.objects.grid", { usual: 300, min: 260, max: 800 });
  return (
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
  const fold = useFold("crm.objects.choices");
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
  return (
    <div className="objects-side">
      <div id={CHOICES} hidden={fold.folded} className="objects-choices stack">
        <h1>{t.objects.title}</h1>
        <Select
          label={t.objects.module}
          value={options.find(({ key }) => key === shown)?.value ?? ""}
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

const ARCHIVED = "objects-archived";
const OPENING: Arrival = { opening: true };

/** The objects of a module, and what makes another one in those of the tenant. */
export function ItsObjects({
  structure,
  modules,
  module,
  current,
}: {
  structure: Structure;
  modules: OwnModule[];
  module: string | null;
  /** The one on the screen: the name of an object, `NEW_OBJECT`, or where an archived one is. */
  current: string | null;
}) {
  const { can, path } = useTenant();
  const objects = objectsOf(structure).filter(({ block }) => block === module);
  const own = module !== null && modules.some(({ key }) => key === module);
  const archives = (useArchives().data ?? []).filter(
    (one) => one.kind !== "module" && one.module === module,
  );
  return (
    <nav aria-label={t.objects.itsObjects}>
      <h2>{t.objects.itsObjects}</h2>
      {objects.length === 0 && <p className="muted">{t.modules.noObjectYet}</p>}
      <ul>
        {objects.map(({ key, object, one }) => (
          <li key={key}>
            <Link
              to={path(pathTo(object))}
              state={OPENING}
              aria-current={object === current ? "true" : undefined}
            >
              {capital(ownName(one))}
            </Link>
          </li>
        ))}
        {own && can("schemas.create_modules") && (
          <li>
            <Link
              className="objects-add"
              to={path(pathToNewObject(module))}
              aria-current={current === NEW_OBJECT ? "true" : undefined}
            >
              <Icon name="plus" size={16} /> {t.modules.newObject}
            </Link>
          </li>
        )}
      </ul>
      {archives.length > 0 && (
        <>
          <h2 id={ARCHIVED} className="objects-archived">
            {t.removal.archives}
          </h2>
          <ul aria-labelledby={ARCHIVED}>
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
    </nav>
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
        <Content key={path} grid={children} onShown={takeFocus} />
      </div>
    </div>
  );
}

const Content = ({ grid, onShown }: { grid: PanelProps["children"]; onShown: () => void }) =>
  grid(onShown);
