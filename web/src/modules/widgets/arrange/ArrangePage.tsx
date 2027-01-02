import { type ReactNode, useContext, useEffect, useRef, useState } from "react";
import { Link, Navigate, useLocation, useParams, useSearchParams } from "react-router";
import { ApiError } from "../../../api/error.ts";
import type { GuardRecord } from "../../../api/types/GuardRecord.ts";
import type { OwnPage } from "../../../api/types/OwnPage.ts";
import type { OwnPageUpdate } from "../../../api/types/OwnPageUpdate.ts";
import type { ScreenAction } from "../../../api/types/ScreenAction.ts";
import type { ScreenLayoutInput } from "../../../api/types/ScreenLayoutInput.ts";
import type { Section } from "../../../api/types/Section.ts";
import { languagesOf } from "../../../core/languages.ts";
import { Modules, useSupplied } from "../../../core/module.ts";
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
  SaveButton,
  usePageTitle,
  useUnsavedChanges,
  SavingButton,
} from "../../../ui/controls.tsx";
import { useTyping } from "../../../ui/typing.ts";
import type { Returned } from "../../guards/roundTrip.ts";
import { Layout } from "../../schemas/objects/Layout.tsx";
import { type Lock, useScreenLock } from "../../schemas/objects/ModuleGrid.tsx";
import { pathTo, pathToModule } from "../../schemas/objects/place.ts";
import { arrangePath, pageAt, REPORTS, REPORTS_PATH } from "../address.ts";
import { blockOf } from "../blocks.ts";
import { type GuardPlace, problemsOf, problemText } from "../definition.ts";
import { ExampleChoice, useExample } from "../Examples.tsx";
import { ModuleSide } from "../../schemas/objects/ModuleSide.tsx";
import { Screen } from "../Screen.tsx";
import { type Made, newWidgetPath, widgetPath } from "../roundTrip.ts";
import { openedFrom } from "../../../core/addresses.ts";
import { useOrigin } from "../../../core/origin.ts";
import { addressWith, forget, keep, kept, RESUMED } from "../../../core/stash.ts";
import { AddLinkGrid, addingTo, RefusedGrid, PathGrid, withPlaced } from "./AddGrids.tsx";
import { Canvas, nameOf } from "./Canvas.tsx";
import {
  type Draft,
  changedIn,
  drafted,
  draftOf,
  inputOf,
  isChanged,
  withGuard,
  withoutSaved,
  withWidget,
  withWidgetGuard,
} from "./draft.ts";
import { type Editor, EditorContext, type Panel, textsOf } from "./editor.ts";
import {
  askedBy,
  type History,
  type Moment,
  NOTHING,
  recorded,
  stepped,
  undoesAlone,
  writtenIn,
} from "./history.ts";
import { LinkGrid, namesInside, SectionGrid, TabGrid, WholeGrid } from "./grids.tsx";
import { ListedGrid } from "./ListedGrid.tsx";
import {
  type Arrangement,
  layoutPath,
  useArrangement,
  useSavedArrangement,
  useWidgetChange,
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
import { actionOf, isPageChanged, type PageDraft, pageDraftOf } from "./pageDraft.ts";
import { PageGrid } from "./PageGrid.tsx";
import { PlacedGrid } from "./PlacedGrid.tsx";
import { ScreenGrid, usePageTexts } from "./ScreenGrid.tsx";
import { SuppliedGrid } from "./SuppliedGrid.tsx";
import "../settings.css";
import "./arrange.css";

/** Arranges a screen, whatever it shows. The record of the address is only an example. */
export function ArrangePage() {
  const { screen = "", record = null } = useParams();
  const { tenant, path, can } = useTenant();
  usePageTitle(screen === REPORTS ? t.reports.customize : t.arrange.customize);
  const reading = useArrangement(screen);
  const lock = useScreenLock();
  // Someone else's version replaces what was there.
  const [round, setRound] = useState<{ count: number; done: string | null }>({
    count: 0,
    done: null,
  });
  if (!can("schemas.write")) {
    return (
      <LockNote title={t.common.readOnly}>
        {t.common.askAccess(t.arrange.toArrange, tenant.name)}
      </LockNote>
    );
  }
  if (reading.unknown) {
    return (
      <div className="card centered">
        <h1>{t.arrange.unknown}</h1>
      </div>
    );
  }
  // One that the tenant made is composed in its module.
  if (reading.data?.screen.module) {
    return <Navigate to={path(arrangePath(screen, null))} replace />;
  }
  if (!reading.data || !reading.fresh) {
    if (!reading.error) return <Loading />;
    return <LoadFailure error={reading.error} retry={() => void reading.refetch()} />;
  }
  if (lock) return <ReadScreen data={reading.data} record={record} lock={lock} />;
  return (
    <Arranging
      key={round.count}
      data={reading.data}
      record={record}
      justDone={round.done}
      again={async (done) => {
        await reading.refetch();
        setRound(({ count }) => ({ count: count + 1, done: done ?? null }));
      }}
    />
  );
}

/** What is in the module that has it, beside the page of a record. */
function besides(data: Arrangement): ReactNode {
  const { object } = data.screen;
  const block = object !== null && blockOf(data.structure, object);
  return block ? (
    <ModuleSide structure={data.structure} modules={data.modules} module={block} />
  ) : null;
}

/** As people see it, where it cannot be composed. */
function ReadScreen({
  data,
  record,
  lock,
}: {
  data: Arrangement;
  record: string | null;
  lock: Lock;
}) {
  const { screen } = data;
  const [example, setExample] = useState(record);
  const { record: shown, first } = useExample(screen.object, example);
  const side = besides(data);
  return (
    <Layout
      {...(side && { side })}
      path={screen.key}
      grid={() => <ScreenGrid data={data} lock={lock} />}
    >
      <div className="arrange">
        <div className="arrange-screen stack">
          <SeenWith data={data} record={shown} first={first} onChange={setExample} />
          {shown && (
            <WithSupplied object={screen.object ?? ""} record={shown}>
              {(supplied) => <Screen screen={screen.key} record={shown.id} supplied={supplied} />}
            </WithSupplied>
          )}
        </div>
      </div>
    </Layout>
  );
}

/** The record that the page is seen with, then its top, that nobody changes. */
function SeenWith({
  data,
  record,
  first,
  onChange,
}: {
  data: Arrangement;
  record: GuardRecord | null;
  first: GuardRecord[] | undefined;
  onChange: (id: string) => void;
}) {
  const { screen, objects } = data;
  const texts = usePageTexts(data);
  const { object, names } = screen;
  if (object === null) return null;
  const sees = objects.some((one) => one.object === object);
  const none = sees && first?.length === 0 ? texts.createFirst : t.arrange.noRecord;
  return (
    <>
      <div className="row">
        <ExampleChoice
          label={t.arrange.seenWith}
          object={object}
          record={record}
          first={first}
          onChange={onChange}
        />
      </div>
      <div className="arrange-top">
        <strong>{record?.name ?? named(names)}</strong>
        <span>{record || !first ? t.arrange.fixed : none}</span>
      </div>
    </>
  );
}

/** What asks something before it goes on. */
type Question =
  | { type: "reset" }
  /** `widget`: it is one of its widgets that changed. */
  | { type: "conflict"; by: string | null; widget: boolean }
  | { type: "remove"; key: string };

/** What is kept while someone is on another page. */
interface Kept {
  draft: Draft;
  panel: Panel;
  /** Record that the screen was seen with. */
  example: string | null;
  tabs: Record<string, string>;
  page: PageDraft | null;
  changes: History;
  /** Element that gets the guard, or section that gets the widget. */
  target: string | null;
  /** When the guard is for what the widget of this element shows. */
  place?: GuardPlace;
}

export interface Own {
  page: OwnPage;
  /** Name of its module. */
  module: string;
  /** What else can be opened in this module. */
  side: ReactNode;
}

interface Failure {
  key: string | null;
  /** What is wrong, by path on the server. */
  fields: Record<string, string>;
}

export function Arranging({
  data: given,
  record,
  justDone,
  again,
  own,
}: {
  data: Arrangement;
  record: string | null;
  /** Starts again from what is saved now. */
  again: (done?: string) => Promise<void>;
  justDone: string | null;
  /** When it is a page that the tenant made. */
  own?: Own;
}) {
  const { tenant, path, can } = useTenant();
  const modules = useContext(Modules);
  const { screen } = given;
  const [params] = useSearchParams();
  const origin = useOrigin();
  const returned = useLocation().state as (Returned & Made) | null;
  const languages = languagesOf(tenant);
  const [language] = languages;
  const [first, setFirst] = useState(() => draftOf(given.layout, screen));
  /** Back from the page of a guard, or from « Modules ». */
  const [resumed] = useState(() =>
    params.has(RESUMED) ? kept<Kept>(tenant.id, screen.key) : null,
  );
  /** The widget that was made there. */
  const [added] = useState(() =>
    resumed?.target && returned?.widget
      ? withPlaced(given, resumed.draft, resumed.target, returned.widget)
      : null,
  );
  const [draft, setDraft] = useState<Draft>(() => {
    if (!resumed) return first;
    if (added) return added.draft;
    const { draft, target, place } = resumed;
    const { guard } = returned ?? {};
    if (!target || !guard) return draft;
    return place
      ? withWidgetGuard(draft, given.widgets, target, place, guard)
      : withGuard(draft, target, guard);
  });
  // With what is changed here.
  const data = { ...given, widgets: drafted(given.widgets, draft) };
  const texts = textsOf(data);
  const [page, setPage] = useState<PageDraft | null>(
    () => resumed?.page ?? (own ? pageDraftOf(own.page) : null),
  );
  const [changes, setChanges] = useState<History>(() => {
    if (!resumed) return NOTHING;
    const before: Moment = { draft: resumed.draft, page: resumed.page };
    // What was made on the way is one more change.
    return draft === resumed.draft ? resumed.changes : recorded(resumed.changes, before);
  });
  /** The field where the last change was written. */
  const written = useRef<Element | null>(null);
  const [panel, setPanel] = useState<Panel>(() =>
    added
      ? { type: "element", key: added.key }
      : (resumed?.panel ?? { type: "element", key: null }),
  );
  const [tabs, setTabs] = useState<Record<string, string>>(() => resumed?.tabs ?? {});
  const [example, setExample] = useState(() => resumed?.example ?? record);
  const [question, setQuestion] = useState<Question | null>(null);
  const [failure, setFailure] = useState<Failure | null>(null);
  const [announced, setAnnounced] = useState("");
  const [done, setDone] = useState(() => {
    if (!added) return justDone;
    const { element, within } = find(added.draft.sections, added.key)!;
    const section = nameOf(find(added.draft.sections, within)!.element, { data });
    return t.building.added(nameOf(element, { data }), section);
  });
  const handle = useRef<string | null>(null);

  // Another draft starts from here: this one is only taken back once.
  useEffect(() => {
    if (!resumed) return;
    const query = new URLSearchParams(location.search);
    query.delete(RESUMED);
    history.replaceState(
      { ...history.state, usr: null },
      "",
      addressWith(location.pathname, query),
    );
    forget(tenant.id, screen.key);
  }, [resumed, tenant.id, screen.key]);

  const { record: shownRecord, first: examples } = useExample(screen.object, example);
  const recordId = screen.object === null ? null : (shownRecord?.id ?? example);

  const look = modules.map(({ objects }) => objects?.[screen.object ?? ""]).find(Boolean);
  /** Whoever comes from « Modules » stays there. */
  const stays = own !== undefined || (record === null && screen.object !== null);
  const back = path(
    origin ??
      (own
        ? pathToModule(own.page.module)
        : screen.key === REPORTS
          ? REPORTS_PATH
          : record === null
          ? pathTo(screen.object ?? "")
          : look?.path?.(record) || look?.list || ""),
  );
  const changed =
    isChanged(draft, first) || (own !== undefined && page !== null && isPageChanged(page, own.page));
  const unsaved = useUnsavedChanges(changed, send, {
    loses: texts.leavingLoses,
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
    show(draft.sections, key);
  };
  const change = (next: Draft) => {
    remember();
    setDraft(next);
    touched();
  };
  /** What is there before something changes. */
  const remember = () => {
    const field = writtenIn(document.activeElement);
    if (field === null || field !== written.current) {
      setChanges((before) => recorded(before, { draft, page }));
    }
    written.current = field;
  };
  const touched = () => {
    setFailure(null);
    setDone(null);
    if (save.error) save.reset();
  };
  const changePage = (next: PageDraft) => {
    remember();
    setPage(next);
    touched();
  };
  const arranged = (sections: Section[]) => change({ ...draft, sections });

  const announce = (sections: Section[], key: string) => {
    const found = find(sections, key);
    if (!found) return;
    const name = nameOf(found.element, { data });
    const around = found.within === null ? null : find(sections, found.within);
    setAnnounced(
      around
        ? t.arrange.moved(name, found.index + 1, found.count, nameOf(around.element, { data }))
        : texts.movedOnScreen(name, found.index + 1, found.count),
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
    change({ ...draft, sections: next, removed: [...draft.removed, ...supplied] });
    setQuestion(null);
    show(next, found.within);
  }

  const put = (layout: ScreenLayoutInput, perform: ReturnType<typeof useTenant>["perform"]) => {
    if (!own || !page) {
      // Only the pages of the tenant have none.
      const customize = data.layout.customize!;
      return perform(customize, "PUT", layoutPath(screen.key), layout);
    }
    const { module, key, version } = own.page;
    const input: OwnPageUpdate = { ...page, version, layout };
    const update = actionOf(own.page, "update");
    return perform(update, "PUT", `/widgets/pages/${module}/${key}`, input);
  };
  const drafts = useTyping(draft, setDraft, setFirst);
  const pages = useTyping(page, setPage);
  const savedNow = useSavedArrangement(screen.key, own?.page.id);
  /** What was typed while it was being saved is still to save. */
  const shows = (sent: Draft) => {
    const saved = savedNow();
    const { layout, widgets } = saved;
    const all = [
      layout ? drafts.keeps(draftOf(layout, screen)) : true,
      saved.page ? pages.keeps(pageDraftOf(saved.page)) : true,
    ].every(Boolean);
    setDraft((now) => withoutSaved(now, sent, widgets));
    setChanges(NOTHING);
    written.current = null;
    setFailure(null);
    // Back to the whole page, unless something is still being typed.
    if (all) setPanel({ type: "element", key: null });
    setDone(all ? t.objects.saved : null);
  };
  const save = useWidgetChange(
    async (_, { layout, sent }: { layout: ScreenLayoutInput; sent: Draft }, perform) => {
      drafts.sends(sent);
      pages.sends(page);
      await put(layout, perform);
      return sent;
    },
    {
      onSaved: () => {
        forget(tenant.id, screen.key);
        // The page is read again.
        if (stays) unsaved.kept();
        else unsaved.release();
      },
      onDone: (sent) => (stays ? shows(sent) : unsaved.leave(back)),
    },
  );
  const reset = useWidgetChange(
    (_, { version, action }: { version: string; action: ScreenAction }, perform) => {
      const query = new URLSearchParams({ version }).toString();
      return perform(action, "DELETE", `${layoutPath(screen.key)}?${query}`);
    },
    { onDone: () => void again(t.arrange.resetDone) },
  );
  const step = (way: "undo" | "redo") => {
    const next = stepped(changes, { draft, page }, way);
    if (!next) return setAnnounced(way === "undo" ? t.arrange.nothingToUndo : t.arrange.nothingToRedo);
    const { sections } = next.moment.draft;
    setChanges(next.history);
    setDraft(next.moment.draft);
    setPage(next.moment.page);
    written.current = null;
    touched();
    // What it is about may be gone, or not be there yet.
    const about = "key" in panel ? panel.key : panel.container;
    if (about !== null && !find(sections, about)) setPanel({ type: "element", key: null });
    setAnnounced(way === "undo" ? t.arrange.undone : t.arrange.redone);
  };
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      const way = askedBy(event);
      if (!way || event.defaultPrevented || document.querySelector("dialog[open]")) return;
      const alone = undoesAlone(document.activeElement);
      // Reloading by mistake would lose the work, even from a field that undoes by itself.
      if (!alone || event.key.toLowerCase() === "r") event.preventDefault();
      if (!alone && !save.isPending) step(way);
    };
    addEventListener("keydown", onKeyDown);
    return () => removeEventListener("keydown", onKeyDown);
  });

  /** Someone else saved meanwhile. */
  const conflict = (error: unknown) => {
    const reason = error instanceof ApiError ? error.reason : null;
    if (reason?.reason !== "layout_changed" && reason?.reason !== "widget_changed") return false;
    setQuestion({ type: "conflict", by: reason.by, widget: reason.reason === "widget_changed" });
    return true;
  };

  /** The first element that has this widget, and what is wrong with it. */
  const inWidget = (key: string | undefined, fields: Record<string, string>): Failure => {
    const placed = placedIn(draft.sections).find(({ widget }) => widget === key);
    return { key: placed?.key ?? null, fields };
  };
  const fail = (next: Failure) => {
    setFailure(next);
    if (next.key !== null || own) show(draft.sections, next.key);
  };

  function send() {
    setDone(null);
    for (const key of changedIn(draft)) {
      const widget = data.widgets.find((one) => one.key === key)!;
      const component = data.components.find((one) => one.key === widget.component);
      const problems = Object.entries(component ? problemsOf(widget, component, language) : {});
      if (problems.length === 0) continue;
      return fail(
        inWidget(
          key,
          Object.fromEntries(problems.map(([path, one]) => [path, problemText(path, one)])),
        ),
      );
    }
    const input = inputOf(draft, data.widgets);
    save.mutate({ layout: input, sent: draft }, {
      onError: (error) => {
        if (!(error instanceof ApiError) || conflict(error)) return;
        const field = (error.field ?? "").replace(/^layout\./, "");
        const text = messageOf(error);
        const [, index, path] = /^widgets\[(\d+)\]\.widget\.?(.*)$/.exec(field) ?? [];
        if (index !== undefined) {
          return fail(inWidget(changedIn(draft)[Number(index)], { [path ?? ""]: text }));
        }
        const place = elementAt(input.sections, field) ?? { key: null, field };
        fail({ key: place.key, fields: { [place.field]: text } });
      },
    });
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

  const nameIn = (key: string) => nameOf(find(draft.sections, key)!.element, { data });
  const resuming = openedFrom(`?${RESUMED}=1`, origin);
  const backHere = arrangePath(screen.key, record) + resuming;
  /** Goes to another page, which leads back to all that is here. */
  const leaveFor = (to: string, target: string | null, place?: GuardPlace) => {
    const here = { draft, panel, example, tabs, page, changes, target, ...(place && { place }) };
    keep(tenant.id, screen.key, here satisfies Kept);
    // For whoever comes back with the button of the browser.
    history.replaceState(history.state, "", location.pathname + resuming);
    unsaved.release();
    unsaved.leave(path(to));
  };
  const editor: Editor = {
    data,
    draft,
    shown: { screen: screen.key, record: recordId },
    languages,
    language,
    example: shownRecord?.name ?? null,
    panel,
    setPanel,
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
    toGuard: (to, key) => leaveFor(to, key),
    toWidgetGuard: leaveFor,
    setWidget: (key, settings) => change(withWidget(draft, given.widgets, key, settings)),
    toNewWidget: (container, into) => {
      const from = named(screen.names);
      const trip = { screen: screen.key, back: backHere, from, into };
      leaveFor(newWidgetPath(trip), container);
    },
    toWidget: (id) => {
      const from = named(screen.names);
      leaveFor(widgetPath(id, { screen: screen.key, back: backHere, from }), null);
    },
    back: backHere,
    page: own && page ? { page: own.page, draft: page, setDraft: changePage } : null,
    errors: failure && failure.key === selected && (selected !== null || own)
      ? failure.fields
      : {},
  };

  const side = own ? own.side : besides(data);
  // Those of a page are told in its grid.
  const general = failure && (failure.key !== selected || (failure.key === null && !own));
  return (
    <EditorContext value={editor}>
      <Layout
        {...(side && { side })}
        path={about}
        grid={() => (
          <Panels own={own} leaving={unsaved} onReset={() => setQuestion({ type: "reset" })} />
        )}
      >
        <div className="arrange">
          <div className="arrange-bar">
            <p>
              {own && page ? (
                <strong>{t.pages.titled(named(page.labels) || named(own.page.labels))}</strong>
              ) : (
                <>
                  <strong>{t.arrange.arranging(named(screen.names))}</strong>{" "}
                  {t.arrange.forEveryone}
                </>
              )}
            </p>
            <div className="row">
              <LinkButton to={back}>{t.common.cancel}</LinkButton>
              {stays ? (
                <SaveButton changed={changed} busy={save.isPending} onClick={send} />
              ) : (
                <SavingButton busy={save.isPending} onClick={send}>
                  {t.common.save}
                </SavingButton>
              )}
            </div>
          </div>
          <div className="arrange-screen stack">
            {(general || (save.error && !failure && question === null)) && (
              <p role="alert" className="banner alert">
                {failure ? Object.values(failure.fields)[0] : messageOf(save.error)}
              </p>
            )}
            <output className="arrange-done">
              {done && <span className="banner good">{done}</span>}
            </output>
            <output className="visually-hidden" aria-live="assertive">
              {announced}
            </output>
            <SeenWith data={data} record={shownRecord} first={examples} onChange={setExample} />
            {own && can(own.page.read) && (
              <div className="row">
                <Link to={path(pageAt(own.page.module, own.page.key))}>{t.pages.see}</Link>
              </div>
            )}
            <WithSupplied object={screen.object ?? ""} record={shownRecord}>
              {(supplied) => (
                <Canvas
                  {...editor}
                  supplied={supplied}
                  selected={selected}
                  addingTo={(container) => addingTo(editor, container)}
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
                const { version, reset: action } = data.layout;
                if (version !== null && action) {
                  return reset.mutate({ version, action }, { onError: conflict });
                }
                // Nobody arranged it: only what is not saved goes.
                change(first);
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
        <Dialog title={question.widget ? t.building.changedBy(question.by) : texts.changedBy(question.by)} onClose={() => setQuestion(null)}>
          <p>{t.arrange.changedHelp}</p>
          <div className="row">
            <Button primary onClick={() => void again()}>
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
          help={texts.removingHelp}
          tab={find(draft.sections, question.key)?.element.type === "tab"}
          onConfirm={() => takeAway(question.key)}
          onClose={() => setQuestion(null)}
        />
      )}
      {unsaved.dialog}
    </EditorContext>
  );
}

/** The settings of what is selected, or a step of what is added. */
function Panels({
  own,
  leaving,
  onReset,
}: {
  own: Own | undefined;
  leaving: ReturnType<typeof useUnsavedChanges>;
  onReset: () => void;
}) {
  const editor = useContext(EditorContext)!;
  const { panel, draft } = editor;
  if (panel.type === "refused") return <RefusedGrid panel={panel} />;
  if (panel.type === "link") return <AddLinkGrid panel={panel} />;
  if (panel.type === "path") return <PathGrid key={panel.key} panel={panel} />;
  const found = find(draft.sections, panel.key);
  const { page } = editor;
  if (!found && own && page) {
    return (
      <PageGrid
        page={own.page}
        draft={page.draft}
        module={own.module}
        onChange={page.setDraft}
        errors={editor.errors}
        leaving={leaving}
      />
    );
  }
  if (!found) return <WholeGrid onReset={onReset} />;
  const { element } = found;
  switch (element.type) {
    case "section":
      return <SectionGrid section={element.section} found={found} />;
    case "tab":
      return <TabGrid tab={element.tab} />;
    case "widget":
      return <PlacedGrid placed={element.placed} found={found} />;
    case "supplied":
      return <SuppliedGrid supplied={element.supplied} found={found} />;
    case "link":
      return <LinkGrid link={element.link} found={found} />;
    case "list":
      return <ListedGrid list={element.list} found={found} />;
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
  const supplied = useSupplied({ object, id, name, frozen: true, at: null });
  return children(record ? supplied : {});
}

function Removal({
  name,
  names,
  help,
  tab,
  onConfirm,
  onClose,
}: {
  name: string;
  names: string[];
  help: typeof t.arrange.removingHelp;
  tab: boolean;
  onConfirm: () => void;
  onClose: () => void;
}) {
  return (
    <Dialog title={t.arrange.removing(name)} onClose={onClose}>
      <p>{help(enumeration(names), names.length)}</p>
      <div className="row">
        <Button primary onClick={onConfirm}>
          {tab ? t.arrange.removeTab : t.arrange.removeSection}
        </Button>
        <Button onClick={onClose}>{t.common.cancel}</Button>
      </div>
    </Dialog>
  );
}
