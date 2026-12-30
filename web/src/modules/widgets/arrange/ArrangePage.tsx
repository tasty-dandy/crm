import { type ReactNode, useContext, useEffect, useRef, useState } from "react";
import { useLocation, useParams, useSearchParams } from "react-router";
import { ApiError } from "../../../api/error.ts";
import type { GuardRecord } from "../../../api/types/GuardRecord.ts";
import type { Section } from "../../../api/types/Section.ts";
import { languagesOf } from "../../../core/languages.ts";
import { Modules, useSupplied } from "../../../core/module.ts";
import { SettingsLockNote } from "../../../core/SettingsLock.tsx";
import { useTenant } from "../../../core/tenant.ts";
import { t } from "../../../i18n/index.ts";
import { messageOf } from "../../../i18n/messages.ts";
import { named } from "../../../i18n/names.ts";
import { enumeration } from "../../../i18n/words.ts";
import {
  Button,
  Dialog,
  ErrorNote,
  LinkButton,
  LoadFailure,
  Loading,
  LockNote,
  usePageTitle,
  useUnsavedChanges,
} from "../../../ui/controls.tsx";
import { SearchBox } from "../../records/SearchBox.tsx";
import type { Returned } from "../../guards/roundTrip.ts";
import { Layout } from "../../schemas/objects/Layout.tsx";
import { arrangePath } from "../address.ts";
import { DataGrid, FormGrid } from "./AddGrids.tsx";
import { Canvas, nameOf } from "./Canvas.tsx";
import {
  type Draft,
  draftOf,
  inputOf,
  isChanged,
  problemsOf,
  touched,
  widgetOf,
  withGuard,
  withoutUnfinished,
} from "./draft.ts";
import { componentOf, type Editor, EditorContext, elsewhere, type Panel } from "./editor.ts";
import { namesInside, ScreenGrid, SectionGrid, SuppliedGrid, TabGrid } from "./grids.tsx";
import {
  type Arrangement,
  layoutPath,
  useArrangement,
  useExamples,
  useSaveScreen,
  useScreenChange,
} from "./queries.ts";
import {
  addTab,
  elementAt,
  find,
  freeKey,
  insert,
  move,
  nudge,
  placedIn,
  remove,
  suppliedIn,
} from "./sections.ts";
import { forget, keep, kept, RESUMED } from "./stash.ts";
import { WidgetGrid } from "./WidgetGrid.tsx";
import "./arrange.css";

/** Arranges a screen, whatever it shows. The record of the address is only an example. */
export function ArrangePage() {
  const { screen = "", record = null } = useParams();
  const { tenant, can } = useTenant();
  usePageTitle(t.arrange.customize);
  const reading = useArrangement(screen);
  // Someone else's version replaces what was there. Widgets that nobody saved outlive a reset.
  const [round, setRound] = useState<{
    count: number;
    widgets: Draft["widgets"];
    done: string | null;
  }>({ count: 0, widgets: {}, done: null });
  if (!can("schemas.write")) {
    return (
      <LockNote title={t.common.readOnly}>
        {t.common.askAccess(t.arrange.toArrange, tenant.name)}
      </LockNote>
    );
  }
  if (tenant.settings_locked) return <SettingsLockNote />;
  if (reading.unknown) {
    return (
      <div className="card centered">
        <h1>{t.arrange.unknown}</h1>
      </div>
    );
  }
  if (!reading.data || !reading.fresh) {
    if (!reading.error) return <Loading />;
    return <LoadFailure error={reading.error} retry={() => void reading.refetch()} />;
  }
  return (
    <Arranging
      key={round.count}
      data={reading.data}
      record={record}
      widgets={round.widgets}
      justDone={round.done}
      again={async (widgets, done) => {
        await reading.refetch();
        setRound(({ count }) => ({ count: count + 1, widgets, done: done ?? null }));
      }}
    />
  );
}

/** What asks something before it goes on. */
type Question =
  | { type: "reset" }
  | { type: "conflict"; by: string | null }
  | { type: "remove"; key: string }
  | { type: "everywhere"; widgets: string[] }
  | { type: "example" };

interface Failure {
  key: string | null;
  field: string;
  text: string;
}

function Arranging({
  data,
  record,
  widgets,
  justDone,
  again,
}: {
  data: Arrangement;
  record: string | null;
  widgets: Draft["widgets"];
  /** Starts again from what is saved now, with these widgets. */
  again: (widgets: Draft["widgets"], done?: string) => Promise<void>;
  justDone: string | null;
}) {
  const { tenant, path } = useTenant();
  const modules = useContext(Modules);
  const { screen } = data;
  const [params] = useSearchParams();
  const returned = useLocation().state as Returned | null;
  const languages = languagesOf(tenant);
  const [language] = languages;
  const [first] = useState(() => draftOf(data.layout, screen));
  /** Back from the page of a guard. */
  const [resumed] = useState(() => (params.has(RESUMED) ? kept(tenant.id, screen.key) : null));
  const [draft, setDraft] = useState<Draft>(() => {
    if (!resumed) return { ...first, widgets };
    const { target } = resumed;
    if (!returned?.guard) return resumed.draft;
    return withGuard(resumed.draft, data.widgets, target.key, target.place, returned.guard);
  });
  const [panel, setPanel] = useState<Panel>(
    () => resumed?.panel ?? { type: "element", key: null },
  );
  const [tabs, setTabs] = useState<Record<string, string>>(() => resumed?.tabs ?? {});
  const [example, setExample] = useState(() => resumed?.example ?? record);
  const [question, setQuestion] = useState<Question | null>(null);
  const [failure, setFailure] = useState<Failure | null>(null);
  const [told, setTold] = useState(false);
  const [announced, setAnnounced] = useState("");
  const [done, setDone] = useState(justDone);
  const handle = useRef<string | null>(null);

  // Another draft starts from here: this one is only taken back once.
  useEffect(() => {
    if (!resumed) return;
    history.replaceState({ ...history.state, usr: null }, "", location.pathname);
    forget(tenant.id, screen.key);
  }, [resumed, tenant.id, screen.key]);

  const examples = useExamples(screen.object, {});
  const chosen = useExamples(screen.object, { id: example ?? "" });
  const shownRecord: GuardRecord | null =
    (example === null ? examples.data?.[0] : chosen.data?.find(({ id }) => id === example)) ??
    null;
  const recordId = screen.object === null ? null : (shownRecord?.id ?? example);

  const look = modules.map(({ objects }) => objects?.[screen.object ?? ""]).find(Boolean);
  const back = path((record !== null && look?.path?.(record)) || look?.list || "");
  const changed = isChanged(draft, first, data.widgets);
  const unsaved = useUnsavedChanges(changed, {
    loses: t.arrange.leavingLoses,
    stay: t.arrange.keepArranging,
    leave: t.arrange.leave,
  });

  const selected = panel.type === "element" ? panel.key : panel.type === "path" ? panel.key : null;
  /** Opens the tabs around, so that it is in sight. */
  const reveal = (sections: Section[], key: string) => {
    const found = find(sections, key);
    const keys = [...(found?.around ?? []), key];
    const open = keys.flatMap((one) => {
      const around = find(sections, one);
      return around?.element.type === "tab" && around.within ? [[around.within, one]] : [];
    });
    if (open.length > 0) setTabs((before) => ({ ...before, ...Object.fromEntries(open) }));
  };
  const show = (sections: Section[], key: string | null) => {
    setPanel({ type: "element", key });
    if (key !== null) reveal(sections, key);
  };
  const select = (key: string | null) => {
    setTold(false);
    show(draft.sections, key);
  };
  const change = (next: Draft) => {
    setDraft(next);
    setFailure(null);
    setDone(null);
    if (save.error) save.reset();
  };
  const arranged = (sections: Section[]) => change({ ...draft, sections });

  const announce = (sections: Section[], key: string) => {
    const found = find(sections, key);
    if (!found) return;
    const mode = { data, draft: { ...draft, sections } };
    const name = nameOf(found.element, mode);
    const around = found.within === null ? null : find(sections, found.within);
    setAnnounced(
      around
        ? t.arrange.moved(name, found.index + 1, found.count, nameOf(around.element, mode))
        : t.arrange.movedOnScreen(name, found.index + 1, found.count),
    );
  };
  const relocate = (sections: Section[] | null, key: string) => {
    if (!sections) return setAnnounced(t.arrange.noFurther);
    arranged(sections);
    reveal(sections, key);
    announce(sections, key);
  };

  // It may have gone to another section: the handle that had the focus is another one.
  useEffect(() => {
    const key = handle.current;
    if (!key) return;
    handle.current = null;
    const found = document.querySelector<HTMLElement>(`[data-handle="${CSS.escape(key)}"]`);
    if (document.activeElement !== found) found?.focus();
  });

  // The button that was pressed is gone with the former settings.
  const about = JSON.stringify([panel.type, "key" in panel ? panel.key : panel.container]);
  const known = useRef(about);
  useEffect(() => {
    if (known.current === about) return;
    known.current = about;
    if (document.activeElement === document.body) {
      document.querySelector<HTMLElement>(".pg-title")?.focus({ preventScroll: true });
    }
  }, [about]);

  function takeAway(key: string) {
    const { sections } = draft;
    const found = find(sections, key)!;
    const next = remove(sections, key);
    const supplied = suppliedIn(sections).filter((one) => !suppliedIn(next).includes(one));
    change(
      withoutUnfinished(
        { ...draft, sections: next, removed: [...draft.removed, ...supplied] },
        data.components,
        language,
      ),
    );
    setQuestion(null);
    show(next, found.within);
  }

  const save = useSaveScreen(screen.key, {
    onSaved: () => {
      forget(tenant.id, screen.key);
      unsaved.release();
    },
    onDone: () => unsaved.leave(back),
  });
  const reset = useScreenChange<string>(
    (api, version) => {
      const query = new URLSearchParams({ version }).toString();
      return api("DELETE", `${layoutPath(screen.key)}?${query}`);
    },
    { onDone: () => void again(draft.widgets, t.arrange.resetDone) },
  );
  /** Someone else saved meanwhile. */
  const conflict = (error: unknown) => {
    const reason = error instanceof ApiError ? error.reason : null;
    if (reason?.reason !== "layout_changed" && reason?.reason !== "widget_changed") return false;
    setQuestion({ type: "conflict", by: reason.by });
    return true;
  };

  function send() {
    setQuestion(null);
    const { input, keys, sections } = inputOf(draft, data.widgets, language);
    save.mutate(input, {
      onError: (error) => {
        if (!(error instanceof ApiError) || conflict(error)) return;
        const place = placeOf(error.field ?? "", keys, draft.sections, sections);
        setFailure({ ...place, text: messageOf(error) });
        if (place.key !== null) show(draft.sections, place.key);
      },
    });
  }

  function submit() {
    setDone(null);
    // Those that are placed first: they are in sight.
    const placed = placedIn(draft.sections);
    const wrong = placed.find(({ widget }) => {
      const state = draft.widgets[widget];
      if (!state) return false;
      const component = componentOf(data, state.component);
      return Object.keys(problemsOf(state, component, language)).length > 0;
    });
    if (wrong) {
      setTold(true);
      show(draft.sections, wrong.key);
      return setFailure({ key: null, field: "", text: t.arrange.toFix });
    }
    const shared = touched(draft, data.widgets).filter((key) => elsewhere(data, key).length > 0);
    if (shared.length > 0) return setQuestion({ type: "everywhere", widgets: shared });
    send();
  }

  const addSection = (container: string | null) => {
    const key = freeKey(draft.sections, "section");
    const section: Section = { key, width: "full", arrangement: "top", content: [] };
    const sections = insert(draft.sections, container, { type: "section", section });
    arranged(sections);
    show(sections, key);
  };
  const newTab = (section: string) => {
    const key = freeKey(draft.sections, "tab");
    const labels = { [language]: t.arrange.newTab };
    const sections = addTab(draft.sections, section, { key, labels, sections: [] });
    arranged(sections);
    show(sections, key);
  };

  const nameIn = (key: string) => nameOf(find(draft.sections, key)!.element, { data, draft });
  const editor: Editor = {
    data,
    draft,
    shown: { screen: screen.key, record: recordId },
    languages,
    language,
    example: shownRecord?.name ?? null,
    panel,
    setPanel: (next) => {
      setTold(false);
      setPanel(next);
    },
    select,
    setDraft: change,
    move: (key, container, index) => {
      relocate(move(draft.sections, key, container, index), key);
    },
    nudge: (key, by) => {
      if (document.activeElement?.closest("[data-handle]")) handle.current = key;
      relocate(nudge(draft.sections, key, by), key);
    },
    addSection,
    addTab: newTab,
    remove: (key) => {
      const element = find(draft.sections, key)!.element;
      const holds = element.type === "section" || element.type === "tab";
      if (holds && namesInside({ data, draft }, key).length > 0) {
        setQuestion({ type: "remove", key });
      } else takeAway(key);
    },
    toGuard: (to, key, place) => {
      keep(tenant.id, screen.key, { draft, panel, example, tabs, target: { key, place } });
      // For whoever comes back with the button of the browser.
      history.replaceState(history.state, "", `${location.pathname}?${RESUMED}=1`);
      unsaved.release();
      unsaved.leave(path(to));
    },
    back: `${arrangePath(screen.key, record)}?${RESUMED}=1`,
    errors: failure && failure.key === selected && selected !== null
      ? { [failure.field]: failure.text }
      : {},
    told,
    tell: () => setTold(true),
  };

  const general = failure && (failure.key === null || failure.key !== selected);
  return (
    <EditorContext value={editor}>
      <Layout path={about} grid={() => <Panels />}>
        <div className="arrange">
          <div className="arrange-bar">
            <p>
              <strong>{t.arrange.arranging(named(screen.names))}</strong> {t.arrange.forEveryone}
            </p>
            <div className="row">
              <LinkButton to={back}>{t.common.cancel}</LinkButton>
              <Button primary writes busy={save.isPending} onClick={submit}>
                {t.common.save}
              </Button>
            </div>
          </div>
          <div className="arrange-screen stack">
            {(general || (save.error && !failure && question === null)) && (
              <p role="alert" className="banner alert">
                {failure?.text ?? messageOf(save.error)}
              </p>
            )}
            <output className="arrange-done">
              {done && <span className="banner good">{done}</span>}
            </output>
            <output className="visually-hidden" aria-live="assertive">
              {announced}
            </output>
            <div className="row apart">
              {screen.object !== null && (
                <SeenWith
                  current={shownRecord}
                  first={examples.data ?? []}
                  onChange={setExample}
                  onOther={() => setQuestion({ type: "example" })}
                />
              )}
              <button
                type="button"
                className="link"
                onClick={() => setQuestion({ type: "reset" })}
              >
                {t.arrange.reset}
              </button>
            </div>
            {screen.object !== null && (
              <div className="arrange-top">
                <strong>{shownRecord?.name ?? named(screen.names)}</strong>
                <span>{shownRecord || !examples.data ? t.arrange.fixed : t.arrange.noRecord}</span>
              </div>
            )}
            <WithSupplied object={screen.object ?? ""} record={shownRecord}>
              {(supplied) => (
                <Canvas
                  {...editor}
                  supplied={supplied}
                  selected={selected}
                  tabs={tabs}
                  openTab={(section, tab) => setTabs({ ...tabs, [section]: tab })}
                />
              )}
            </WithSupplied>
          </div>
        </div>
      </Layout>
      {question?.type === "reset" && (
        <Dialog title={t.arrange.resetTitle} onClose={() => setQuestion(null)}>
          <p>{t.arrange.resetHelp}</p>
          <ErrorNote error={reset.error} />
          <div className="row">
            <Button
              primary
              writes
              busy={reset.isPending}
              onClick={() => {
                const { version } = data.layout;
                if (version !== null) return reset.mutate(version, { onError: conflict });
                // Nobody arranged it: only what is not saved goes.
                change({ ...first, widgets: draft.widgets });
                show(first.sections, null);
                setQuestion(null);
              }}
            >
              {t.arrange.reset}
            </Button>
            <Button onClick={() => setQuestion(null)}>{t.common.cancel}</Button>
          </div>
        </Dialog>
      )}
      {question?.type === "conflict" && (
        <Dialog title={t.arrange.changedBy(question.by)} onClose={() => setQuestion(null)}>
          <p>{t.arrange.changedHelp}</p>
          <div className="row">
            <Button primary onClick={() => void again({})}>
              {t.arrange.seeTheirs}
            </Button>
            <Button onClick={() => setQuestion(null)}>{t.arrange.stay}</Button>
          </div>
        </Dialog>
      )}
      {question?.type === "remove" && (
        <Removal
          name={nameIn(question.key)}
          names={namesInside({ data, draft }, question.key)}
          tab={find(draft.sections, question.key)?.element.type === "tab"}
          onConfirm={() => takeAway(question.key)}
          onClose={() => setQuestion(null)}
        />
      )}
      {question?.type === "everywhere" && (
        <Everywhere
          widgets={question.widgets.map((key) => ({
            name: named(widgetOf(draft, data.widgets, key)!.labels),
            screens: elsewhere(data, key),
          }))}
          onConfirm={send}
          onClose={() => setQuestion(null)}
        />
      )}
      {question?.type === "example" && (
        <OtherRecord
          object={screen.object}
          onChoose={(id) => {
            setExample(id);
            setQuestion(null);
          }}
          onClose={() => setQuestion(null)}
        />
      )}
      {unsaved.dialog}
    </EditorContext>
  );
}

/** Where the server found something wrong, among what is on the screen. */
function placeOf(
  field: string,
  keys: string[],
  sections: Section[],
  sent: Section[],
): Pick<Failure, "key" | "field"> {
  const widget = /^widgets\[(\d+)\]\.(?:widget\.)?(.*)$/.exec(field);
  if (widget) {
    const key = keys[Number(widget[1])];
    const placed = placedIn(sections).find((one) => one.widget === key);
    return { key: placed?.key ?? null, field: widget[2]! };
  }
  return elementAt(sent, field) ?? { key: null, field };
}

/** The settings of what is selected, or a step of what is added. */
function Panels() {
  const editor = useContext(EditorContext)!;
  const { panel, draft } = editor;
  if (panel.type === "form") return <FormGrid panel={panel} />;
  if (panel.type === "data" || panel.type === "path") return <DataGrid panel={panel} />;
  const found = find(draft.sections, panel.key);
  if (!found) return <ScreenGrid />;
  const { element } = found;
  switch (element.type) {
    case "section":
      return <SectionGrid section={element.section} found={found} />;
    case "tab":
      return <TabGrid tab={element.tab} />;
    case "widget":
      return <WidgetGrid placed={element.placed} found={found} />;
    case "supplied":
      return <SuppliedGrid supplied={element.supplied} found={found} />;
  }
}

/** What the modules supply, for the record of the example. It can only be seen. */
function WithSupplied({
  object,
  record,
  children,
}: {
  object: string;
  record: GuardRecord | null;
  children: (supplied: Record<string, ReactNode>) => ReactNode;
}) {
  const { id = "", name = "" } = record ?? {};
  const supplied = useSupplied({ object, id, name, frozen: true });
  return children(record ? supplied : {});
}

const OTHER = "other";

function SeenWith({
  current,
  first,
  onChange,
  onOther,
}: {
  current: GuardRecord | null;
  first: GuardRecord[];
  onChange: (id: string) => void;
  onOther: () => void;
}) {
  const records = [
    ...(current && !first.some(({ id }) => id === current.id) ? [current] : []),
    ...first,
  ];
  return (
    <label className="arrange-with">
      {t.arrange.seenWith}
      <select
        value={current?.id ?? ""}
        onChange={({ target }) => (target.value === OTHER ? onOther() : onChange(target.value))}
      >
        {!current && <option value="">{t.objects.choose}</option>}
        {records.map(({ id, name }) => (
          <option key={id} value={id}>
            {name}
          </option>
        ))}
        <option value={OTHER}>{t.arrange.otherRecord}</option>
      </select>
    </label>
  );
}

function OtherRecord({
  object,
  onChoose,
  onClose,
}: {
  object: string | null;
  onChoose: (id: string) => void;
  onClose: () => void;
}) {
  const [search, setSearch] = useState("");
  const found = useExamples(object, { search });
  return (
    <Dialog title={t.arrange.otherRecord} onClose={onClose}>
      <SearchBox label={t.arrange.findRecord} value={search} onChange={setSearch} />
      <ErrorNote error={found.error} />
      {found.data?.length === 0 && <p className="muted">{t.arrange.noRecordMatch}</p>}
      <ul className="stack tight arrange-records">
        {found.data?.map(({ id, name }) => (
          <li key={id}>
            <button type="button" className="link" onClick={() => onChoose(id)}>
              {name}
            </button>
          </li>
        ))}
      </ul>
      <div className="row">
        <Button onClick={onClose}>{t.common.cancel}</Button>
      </div>
    </Dialog>
  );
}

function Removal({
  name,
  names,
  tab,
  onConfirm,
  onClose,
}: {
  name: string;
  names: string[];
  tab: boolean;
  onConfirm: () => void;
  onClose: () => void;
}) {
  return (
    <Dialog title={t.arrange.removing(name)} onClose={onClose}>
      <p>{t.arrange.removingHelp(enumeration(names), names.length)}</p>
      <div className="row">
        <Button primary onClick={onConfirm}>
          {tab ? t.arrange.removeTab : t.arrange.removeSection}
        </Button>
        <Button onClick={onClose}>{t.common.cancel}</Button>
      </div>
    </Dialog>
  );
}

/** Some widgets are on other screens too, which will follow. */
function Everywhere({
  widgets,
  onConfirm,
  onClose,
}: {
  widgets: { name: string; screens: string[] }[];
  onConfirm: () => void;
  onClose: () => void;
}) {
  return (
    <Dialog
      title={t.arrange.everywhere(enumeration(widgets.map(({ name }) => t.arrange.quoted(name))))}
      onClose={onClose}
    >
      <ul className="stack tight">
        {widgets.map(({ name, screens }) => (
          <li key={name}>{t.arrange.alsoOn(name, enumeration(screens))}</li>
        ))}
      </ul>
      <div className="row">
        <Button primary onClick={onConfirm}>
          {t.arrange.changeEverywhere}
        </Button>
        <Button onClick={onClose}>{t.common.cancel}</Button>
      </div>
    </Dialog>
  );
}

