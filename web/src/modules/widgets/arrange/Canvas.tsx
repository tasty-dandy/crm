import {
  createContext,
  type DragEvent,
  type KeyboardEvent,
  type MouseEvent,
  type ReactNode,
  useContext,
  useEffect,
  useRef,
  useState,
} from "react";
import type { PlacedWidget } from "../../../api/types/PlacedWidget.ts";
import type { Section } from "../../../api/types/Section.ts";
import type { SectionWidth } from "../../../api/types/SectionWidth.ts";
import type { SectionTab } from "../../../api/types/SectionTab.ts";
import { BlockContext } from "../../../core/block.ts";
import { languageOf, reference, t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";
import { Icon } from "../../../ui/Icon.tsx";
import { Menu, type MenuItem, placeFor } from "../../../ui/Menu.tsx";
import { useSorting } from "../../../ui/sorting.ts";
import { type Shown } from "../queries.ts";
import { PageLinkText } from "../PageLinkText.tsx";
import { ListOnPage } from "../ListOnPage.tsx";
import { WidgetPreview } from "../Preview.tsx";
import type { Draft } from "./draft.ts";
import { componentOf, textsOf } from "./editor.ts";
import type { Arrangement } from "./queries.ts";
import {
  canAddSection,
  canGo,
  edit,
  type Container,
  type Direction,
  type Element,
  find,
  type Linking,
  type Listing,
  type Supplied,
} from "./sections.ts";

export interface Adding {
  title: string;
  items: MenuItem[];
  note?: string | undefined;
}

export interface Mode {
  data: Arrangement;
  draft: Draft;
  shown: Shown;
  /** What the modules supply, drawn for the record that is shown. */
  supplied: Record<string, ReactNode>;
  selected: string | null;
  select: (key: string) => void;
  /** With the arrows. */
  nudge: (key: string, by: Direction) => void;
  move: (key: string, container: Container, index: number) => void;
  addSection: (container: Container) => void;
  /** What can be added in a section. */
  addingTo: (section: string) => Adding;
  /** Asks first when something would leave with it. */
  remove: (key: string) => void;
  setDraft: (draft: Draft) => void;
  addTab: (section: string) => void;
  /** The one that is open in each section, by key of these. */
  tabs: Record<string, string>;
  openTab: (section: string, tab: string) => void;
}

/** Id of the text that tells how to move. */
const HELP = "arrange-moving";

const Whole = createContext<Mode | null>(null);
const useMode = () => useContext(Whole)!;

/** Opens the menu of an element, where it was clicked. */
const Asking = createContext<(key: string, event: MouseEvent) => void>(() => {});

/** An element that leaves the page, but that the « + » still offers. */
export const isKept = ({ type }: Element) => type === "widget" || type === "supplied" || type === "list";

/** What moves, and where it would go. */
interface Dragging {
  key: string | null;
  setKey: (key: string | null) => void;
  over: { container: Container; index: number } | null;
  setOver: (over: Dragging["over"]) => void;
}
const Drag = createContext<Dragging | null>(null);
const useDrag = () => useContext(Drag)!;

/** How people know an element. */
export function nameOf(element: Element, { data }: Pick<Mode, "data">): string {
  switch (element.type) {
    case "section":
      return named(element.section.labels ?? {}) || t.arrange.unnamed;
    case "tab":
      return named(element.tab.labels) || t.arrange.tab;
    case "widget": {
      const { widget: key } = element.placed;
      const widget = data.widgets.find((one) => one.key === key);
      if (!widget) return key;
      // While its name is being written again.
      return named(widget.labels) || named(componentOf(data, widget.component).names);
    }
    case "supplied": {
      const { key, labels = {} } = element.supplied;
      if (named(labels)) return named(labels);
      const names = data.screen.supplied.find((one) => one.key === key)?.names;
      return names ? named(names) : key;
    }
    case "link": {
      const { labels, page } = element.link;
      const names = labels ?? data.screens.find(({ key }) => key === page)?.names;
      return names ? named(names) : page;
    }
    case "list": {
      const { object } = element.list;
      const names = data.objects.find((one) => one.object === object)?.names;
      return names ? t.pages.listOf(named(names)) : object;
    }
  }
}

/** The screen as it will be, with frames around what can be set. */
export function Canvas(mode: Mode) {
  const [key, setKey] = useState<string | null>(null);
  const [over, setOver] = useState<Dragging["over"]>(null);
  const { sections } = mode.draft;
  const [asked, setAsked] = useState<
    { key: string; x: number; y: number; from: globalThis.Element | null } | null
  >(null);
  const about = asked && find(sections, asked.key)?.element;
  return (
    <Whole value={mode}>
      <Asking
        value={(key, event) => {
          event.preventDefault();
          event.stopPropagation();
          const from = document.activeElement;
          setAsked({ key, ...placeFor(event, event.target as globalThis.Element), from });
        }}
      >
        <Drag value={{ key, setKey, over, setOver }}>
          <p id={HELP} hidden>
            {t.arrange.moveHelp}
          </p>
          <Sections sections={sections} container={null} />
        </Drag>
      </Asking>
      {asked && about && (
        <Menu
          key={`${asked.key} ${asked.x} ${asked.y}`}
          title={nameOf(about, mode)}
          items={[
            {
              key: "delete",
              label: t.common.delete,
              danger: true,
              onSelect: () => mode.remove(asked.key),
            },
          ]}
          note={isKept(about) && t.arrange.staysOffered}
          x={asked.x}
          y={asked.y}
          onClose={(chosen) => {
            setAsked(null);
            if (!chosen && asked.from instanceof HTMLElement) {
              asked.from.focus({ preventScroll: true });
            }
          }}
        />
      )}
    </Whole>
  );
}

function Sections({ sections, container }: { sections: Section[]; container: Container }) {
  const { data, draft, addSection } = useMode();
  const texts = textsOf(data);
  return (
    <div className="stack">
      {container === null && sections.length === 0 && data.screen.module !== null && (
        <p className="arrange-empty">{t.pages.empty}</p>
      )}
      {sections.length > 0 && (
        <div className="arranged">
          <div className="top">
            {sections.map((section, index) => (
              <Slot
                key={section.key}
                of={section.key}
                container={container}
                index={index}
                className={`arranged width-${section.width}`}
              >
                <SectionFrame section={section} />
              </Slot>
            ))}
          </div>
        </div>
      )}
      {container !== null && sections.length === 0 && (
        <Empty container={container}>{texts.emptyTab}</Empty>
      )}
      {canAddSection(draft.sections, container) && (
        <button type="button" className="arrange-add" onClick={() => addSection(container)}>
          <Icon name="plus" size={18} /> {t.arrange.addSection}
        </button>
      )}
    </div>
  );
}

/** Where an element is. Another one can be dropped before or after it. */
function Slot({
  of,
  container,
  index,
  className,
  children,
}: {
  of: string;
  container: Container;
  index: number;
  className: string;
  children: ReactNode;
}) {
  const { draft } = useMode();
  const drag = useDrag();
  const at = (event: DragEvent) => {
    if (!drag.key || drag.key === of || !canGo(draft.sections, drag.key, container)) return null;
    const { left, top, width, height } = event.currentTarget.getBoundingClientRect();
    const beside = className.includes("size-") || !className.includes("width-full");
    const after = beside
      ? event.clientX > left + width / 2
      : event.clientY > top + height / 2;
    return { container, index: index + (after ? 1 : 0) };
  };
  const { over } = drag;
  const mark =
    drag.key && over?.container === container
      ? over.index === index
        ? " drop-before"
        : over.index === index + 1
          ? " drop-after"
          : ""
      : "";
  return (
    // Only for the mouse: the handle does the same with the keyboard.
    // oxlint-disable-next-line jsx-a11y/no-static-element-interactions
    <div
      className={`arrange-slot ${className}${mark}${drag.key === of ? " dragged" : ""}`}
      {...dropping(drag, useMode(), at)}
    >
      {children}
    </div>
  );
}

/** What a place where something can be dropped answers to. */
function dropping(
  { key, setKey, setOver }: Dragging,
  { move, draft }: Mode,
  at: (event: DragEvent) => Dragging["over"],
) {
  return {
    onDragOver: (event: DragEvent) => {
      const place = at(event);
      if (!place) return;
      // The closest place that takes it.
      event.stopPropagation();
      event.preventDefault();
      setOver(place);
    },
    onDrop: (event: DragEvent) => {
      const place = at(event);
      if (!place || !key) return;
      event.stopPropagation();
      event.preventDefault();
      const from = find(draft.sections, key);
      // It is counted among the others until it goes.
      const before = from?.within === place.container && from.index < place.index;
      move(key, place.container, place.index - (before ? 1 : 0));
      setKey(null);
      setOver(null);
    },
  };
}

function Empty({ container, children }: { container: Container; children: string }) {
  const mode = useMode();
  const drag = useDrag();
  const at = () =>
    drag.key && canGo(mode.draft.sections, drag.key, container) ? { container, index: 0 } : null;
  const reached = drag.key && drag.over?.container === container;
  return (
    // oxlint-disable-next-line jsx-a11y/no-static-element-interactions
    <p className={`arrange-empty${reached ? " reached" : ""}`} {...dropping(drag, mode, at)}>
      {children}
    </p>
  );
}

/** The name of an element: selects it, and moves it with the arrows. */
function Handle({
  of,
  name,
  title,
  onDoubleClick,
  children,
}: {
  of: string;
  name: string;
  title?: string;
  onDoubleClick?: () => void;
  /** What is seen beside the handle. */
  children: ReactNode;
}) {
  const { selected, select, nudge } = useMode();
  const onKeyDown = (event: KeyboardEvent) => {
    const by = { ArrowUp: -1, ArrowLeft: -1, ArrowDown: 1, ArrowRight: 1 }[event.key];
    if (!by) return;
    event.preventDefault();
    nudge(of, by as Direction);
  };
  return (
    <span className="arrange-handle">
      <button
        type="button"
        className="arrange-grip"
        aria-label={t.arrange.moveThis(name)}
        aria-describedby={HELP}
        title={t.arrange.moveHelp}
        data-handle={of}
        onKeyDown={onKeyDown}
        onClick={() => select(of)}
      >
        ⠿
      </button>
      <button
        type="button"
        className="arrange-select"
        aria-label={t.arrange.setThis(name)}
        aria-pressed={selected === of}
        title={title}
        onClick={() => select(of)}
        onDoubleClick={onDoubleClick}
      >
        {children}
      </button>
    </span>
  );
}

/**
 * Anywhere on an element: a click selects it, as its button does, the mouse drags it, and the right
 * button opens its menu. What is inside goes first.
 */
function useHeld(key: string, name: string) {
  const { select } = useMode();
  const drag = useDrag();
  const ask = useContext(Asking);
  return {
    draggable: true,
    onClick: (event: MouseEvent) => {
      event.stopPropagation();
      if (!(event.target as HTMLElement).closest("button")) select(key);
    },
    onContextMenu: (event: MouseEvent) => {
      // What is typed has the menu of the browser, to paste.
      if ((event.target as HTMLElement).closest("input")) event.stopPropagation();
      else ask(key, event);
    },
    onDragStart: (event: DragEvent) => {
      event.stopPropagation();
      event.dataTransfer.effectAllowed = "move";
      // Some browsers drag nothing without it.
      event.dataTransfer.setData("text/plain", name);
      drag.setKey(key);
    },
    onDragEnd: () => {
      drag.setKey(null);
      drag.setOver(null);
    },
  };
}

/** Its name, written in its place. */
function NameInput({ section, onDone }: { section: Section; onDone: () => void }) {
  const { draft, setDraft } = useMode();
  const { key, labels = {} } = section;
  // That of the company: the other languages are in the grid.
  const language = languageOf(reference);
  const name = labels[language] ?? "";
  const [text, setText] = useState(name);
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => input.current?.select(), []);
  /** Leaving the field after Enter or Escape must not write it again. */
  const over = useRef(false);
  const finish = (kept: boolean) => {
    if (over.current) return;
    over.current = true;
    const next = text.trim();
    if (kept && next !== name) {
      const sections = edit(draft.sections, key, (element) => {
        if (element.type === "section") element.section.labels = { ...labels, [language]: next };
      });
      setDraft({ ...draft, sections });
    }
    onDone();
  };
  return (
    <input
      ref={input}
      className="arrange-name"
      aria-label={t.arrange.name}
      data-undoes-alone
      value={text}
      onChange={({ target }) => setText(target.value)}
      onClick={(event) => event.stopPropagation()}
      onBlur={() => finish(true)}
      onKeyDown={(event) => {
        // Enter may only choose a word, in some languages.
        if (event.nativeEvent.isComposing) return;
        if (event.key === "Enter" || event.key === "Escape") finish(event.key === "Enter");
      }}
    />
  );
}

/** On the right of a section: its width, then what goes in it. */
function SectionTools({ section }: { section: Section }) {
  const { draft, setDraft, select } = useMode();
  const { key, width, arrangement } = section;
  const name = named(section.labels ?? {}) || t.arrange.unnamed;
  return (
    // What is pressed here is not the section itself.
    // oxlint-disable-next-line jsx-a11y/no-static-element-interactions, jsx-a11y/click-events-have-key-events
    <span className="arrange-tools" onClick={(event) => event.stopPropagation()}>
      <span className="arrange-tool" title={t.arrange.width}>
        <Icon name="pen" size={16} />
        <select
          aria-label={t.arrange.widthOf(name)}
          value={width}
          onChange={({ target }) => {
            const sections = edit(draft.sections, key, (element) => {
              if (element.type === "section") element.section.width = target.value as SectionWidth;
            });
            setDraft({ ...draft, sections });
            select(key);
          }}
        >
          {Object.entries(t.arrange.widths).map(([value, label]) => (
            <option key={value} value={value}>
              {label}
            </option>
          ))}
        </select>
      </span>
      {arrangement !== "tabs" && (
        <AddButton section={key} name={name} />
      )}
    </span>
  );
}

/** « + »: a section, or what the page can show. */
function AddButton({ section, name }: { section: string; name: string }) {
  const { addingTo } = useMode();
  const button = useRef<HTMLButtonElement>(null);
  const [place, setPlace] = useState<{ x: number; y: number } | null>(null);
  return (
    <>
      <button
        ref={button}
        type="button"
        className="arrange-tool"
        aria-label={t.arrange.addInside(name)}
        // Under it, the menu would be hidden.
        title={place ? undefined : t.common.add}
        aria-haspopup="menu"
        aria-expanded={place !== null}
        onClick={({ currentTarget }) => {
          if (place) return setPlace(null);
          const { left, bottom } = currentTarget.getBoundingClientRect();
          setPlace({ x: left, y: bottom + 4 });
        }}
      >
        <Icon name="plus" size={16} />
      </button>
      {place && (
        <Menu
          {...addingTo(section)}
          {...place}
          onClose={(chosen) => {
            setPlace(null);
            // What was chosen shows its settings.
            if (!chosen) button.current?.focus({ preventScroll: true });
          }}
        />
      )}
    </>
  );
}

function SectionFrame({ section }: { section: Section }) {
  const { data, selected } = useMode();
  const [naming, setNaming] = useState(false);
  const { key, arrangement, labels = {}, content = [] } = section;
  const name = named(labels);
  const chosen = selected === key;
  const held = useHeld(key, name);
  return (
    // While its name is typed, the mouse selects its letters.
    <div className={`arrange-frame${chosen ? " selected" : ""}`} {...held} draggable={!naming}>
      <div className="arrange-head">
        {naming ? (
          <NameInput section={section} onDone={() => setNaming(false)} />
        ) : (
          <Handle
            of={key}
            name={name || t.arrange.unnamed}
            title={t.arrange.renameHelp}
            onDoubleClick={() => setNaming(true)}
          >
            {name || <em>{t.arrange.unnamed}</em>}
          </Handle>
        )}
        <SectionTools section={section} />
      </div>
      {arrangement === "tabs" ? (
        <Tabs section={section} />
      ) : content.length === 0 ? (
        <Empty container={key}>{textsOf(data).emptySection}</Empty>
      ) : (
        <div className="arranged">
          <div className={arrangement}>
            {content.map((item, index) =>
              item.type === "section" ? (
                <Slot
                  key={item.key}
                  of={item.key}
                  container={key}
                  index={index}
                  className={`arranged width-${item.width}`}
                >
                  <SectionFrame section={item} />
                </Slot>
              ) : (
                <Slot
                  key={item.key}
                  of={item.key}
                  container={key}
                  index={index}
                  className={
                    item.type === "list"
                      ? "width-full"
                      : `${arrangement === "left" ? "" : "width-full "}size-${item.type === "link" ? "small" : item.size}`
                  }
                >
                  {item.type === "widget" ? (
                    <PlacedFrame placed={item} />
                  ) : item.type === "link" ? (
                    <LinkFrame link={item} />
                  ) : item.type === "list" ? (
                    <ListFrame list={item} />
                  ) : (
                    <SuppliedFrame supplied={item} />
                  )}
                </Slot>
              ),
            )}
          </div>
        </div>
      )}
    </div>
  );
}

/** The one shown: the tab chosen, or the first one. */
export const shownTab = ({ key, tabs = [] }: Section, open: Record<string, string>) =>
  tabs.find((tab) => tab.key === open[key]) ?? tabs[0];

function Tabs({ section }: { section: Section }) {
  const { selected, select, tabs: open, openTab, addTab, draft, setDraft } = useMode();
  const drag = useDrag();
  const ask = useContext(Asking);
  const tabs: SectionTab[] = section.tabs ?? [];
  const shown = shownTab(section, open);
  const sorting = useSorting(
    tabs,
    (next) => {
      const sections = edit(draft.sections, section.key, (element) => {
        if (element.type === "section") element.section.tabs = next;
      });
      setDraft({ ...draft, sections });
    },
    "x",
  );
  return (
    <div className="stack">
      <nav className="tabs arrange-tabs" aria-label={t.widgets.tabs}>
        {tabs.map((tab, index) => {
          const current = tab === shown;
          const name = named(tab.labels) || t.arrange.tab;
          return (
            <span
              key={tab.key}
              className={selected === tab.key ? "selected" : undefined}
              data-current={current || undefined}
              {...sorting(index)}
              onContextMenu={(event) => ask(tab.key, event)}
              // What is dragged over a closed tab can go inside.
              onDragEnter={() => drag.key && openTab(section.key, tab.key)}
            >
              {current ? (
                <TabHandle tab={tab} name={name} />
              ) : (
                <button
                  type="button"
                  aria-label={t.arrange.setThis(name)}
                  onClick={() => {
                    openTab(section.key, tab.key);
                    select(tab.key);
                  }}
                >
                  {name}
                </button>
              )}
            </span>
          );
        })}
        <button type="button" className="arrange-more" onClick={() => addTab(section.key)}>
          <Icon name="plus" size={16} /> {t.arrange.tab}
        </button>
      </nav>
      {shown && <Sections key={shown.key} sections={shown.sections} container={shown.key} />}
    </div>
  );
}

/** Before or after the other tabs, with the arrows. */
function TabHandle({ tab, name }: { tab: SectionTab; name: string }) {
  const { selected, select, nudge } = useMode();
  return (
    <button
      type="button"
      aria-label={t.arrange.setThis(name)}
      aria-describedby={HELP}
      aria-pressed={selected === tab.key}
      data-handle={tab.key}
      onClick={() => select(tab.key)}
      onKeyDown={(event) => {
        const by = { ArrowLeft: -1, ArrowRight: 1 }[event.key];
        if (!by) return;
        event.preventDefault();
        nudge(tab.key, by as Direction);
      }}
    >
      {name}
    </button>
  );
}

function SuppliedFrame({ supplied }: { supplied: Supplied }) {
  const { selected, supplied: drawn, data } = useMode();
  const { key } = supplied;
  const name = nameOf({ type: "supplied", supplied }, { data });
  const held = useHeld(key, name);
  return (
    <div
      className={`arrange-widget${selected === key ? " selected" : ""}`}
      {...held}
    >
      <Handle of={key} name={name}>
        <Icon name="pen" size={16} />
      </Handle>
      <div inert>
        <BlockContext value={supplied}>{drawn[key]}</BlockContext>
        {/* Only seen when it shows nothing: it must still be there to click on. */}
        <section className="card stack arrange-nothing">
          <h2>{name}</h2>
          <p className="muted">{t.arrange.nothingToShow}</p>
        </section>
      </div>
    </div>
  );
}

function LinkFrame({ link }: { link: Linking }) {
  const mode = useMode();
  const { data, selected } = mode;
  const { key, page } = link;
  const name = nameOf({ type: "link", link }, mode);
  const held = useHeld(key, name);
  const known = data.screens.some((screen) => screen.key === page);
  return (
    <div
      className={`arrange-widget${selected === key ? " selected" : ""}`}
      {...held}
    >
      <Handle of={key} name={name}>
        <Icon name="pen" size={16} />
      </Handle>
      <div className="card page-link">
        {known ? <PageLinkText name={name} /> : t.pages.goneTarget}
      </div>
    </div>
  );
}

function ListFrame({ list }: { list: Listing }) {
  const mode = useMode();
  const { data, selected } = mode;
  const { key, object } = list;
  const name = nameOf({ type: "list", list }, mode);
  const held = useHeld(key, name);
  const known = data.objects.some((one) => one.object === object);
  return (
    <div
      className={`arrange-widget${selected === key ? " selected" : ""}`}
      {...held}
    >
      <Handle of={key} name={name}>
        <Icon name="pen" size={16} />
      </Handle>
      {known ? (
        <div className="arrange-list" inert>
          <ListOnPage list={list} page={named(data.screen.names)} arranged />
        </div>
      ) : (
        <section className="card stack">
          <h2>{name}</h2>
          <p className="muted">{t.arrange.hiddenObject}</p>
        </section>
      )}
    </div>
  );
}

function PlacedFrame({ placed }: { placed: PlacedWidget }) {
  const mode = useMode();
  const { key } = placed;
  const name = nameOf({ type: "widget", placed }, mode);
  const held = useHeld(key, name);
  const { data, shown, selected } = mode;
  const widget = data.widgets.find((one) => one.key === placed.widget);
  const nobody = data.screen.object !== null && shown.record === null;
  const seen = widget && data.objects.some(({ object }) => object === widget.object);
  const note = !widget ? t.arrange.goneWidget : seen ? null : t.arrange.hiddenObject;
  return (
    <div
      className={`arrange-widget${selected === key ? " selected" : ""}`}
      {...held}
    >
      <Handle of={key} name={name}>
        <Icon name="pen" size={16} />
      </Handle>
      {note || !widget ? (
        <section className="card stack">
          <h2>{name}</h2>
          <p className="muted">{note}</p>
        </section>
      ) : (
        <WidgetPreview
          settings={widget}
          component={componentOf(data, widget.component)}
          name={name}
          shown={nobody ? null : shown}
          place={placed}
          size={placed.size}
        />
      )}
    </div>
  );
}
