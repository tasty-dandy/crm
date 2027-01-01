import { type ReactNode, useEffect, useRef, useState } from "react";
import { Link, useLocation } from "react-router";
import { ApiError } from "../../../api/error.ts";
import type { Language } from "../../../api/types/Language.ts";
import type { WidgetDetail } from "../../../api/types/WidgetDetail.ts";
import type { WidgetInput } from "../../../api/types/WidgetInput.ts";
import type { WidgetObject } from "../../../api/types/WidgetObject.ts";
import { languagesOf } from "../../../core/languages.ts";
import { useTenant } from "../../../core/tenant.ts";
import { t } from "../../../i18n/index.ts";
import { messageOf } from "../../../i18n/messages.ts";
import { named, shownLanguage } from "../../../i18n/names.ts";
import type { Property } from "../../../property-grid/index.ts";
import {
  BackLink,
  Button,
  Dialog,
  LinkButton,
  SaveButton,
  usePageTitle,
  useUnsavedChanges,
  SavingButton,
} from "../../../ui/controls.tsx";
import { Menu, type MenuItem, placeFor } from "../../../ui/Menu.tsx";
import type { Returned } from "../../guards/roundTrip.ts";
import { keyFor } from "../../schemas/keys.ts";
import {
  Deletion,
  Grid,
  LABELS,
  nameProperties,
  nameValues,
  newNameProperties,
  newTranslations,
  renamed,
  translations,
} from "../../schemas/objects/Grid.tsx";
import { Layout } from "../../schemas/objects/Layout.tsx";
import { keyOf, namesToSend } from "../../schemas/objects/naming.ts";
import { arrangePath } from "../address.ts";
import { formInReach, sorted } from "../arrange/editor.ts";
import { Others } from "../arrange/grids.tsx";
import { type Building, useRecordCount, useWidgetChange } from "../arrange/queries.ts";
import { blockOf } from "../blocks.ts";
import {
  emptied,
  type GuardPlace,
  isEmptied,
  needsOne,
  problemsOf,
  reshaped,
  same,
  type Settings,
  settingsOf,
  waysFor,
  withGuard,
} from "../definition.ts";
import { ButtonSettings } from "../../buttons/ButtonSettings.tsx";
import { targetOf } from "../../buttons/effect.ts";
import { askedAtFirst } from "../../buttons/given.ts";
import { useApplicationEvents } from "../../events/queries.ts";
import { reachOf } from "../../schemas/objects/needs.ts";
import { useSchemas } from "../../schemas/queries.ts";
import { activeFields } from "../../schemas/values.ts";
import { ExampleChoice, useExample } from "../Examples.tsx";
import type { Arranging } from "../Arranging.tsx";
import { WidgetPreview } from "../Preview.tsx";
import { type Made, WIDGETS_PATH, type WidgetTrip, widgetPath } from "../roundTrip.ts";
import { useOrigin } from "../../../core/origin.ts";
import { addressWith, forget, keep, RESUMED } from "../../../core/stash.ts";
import { type Node, nodesOf, reached, rootOf, told } from "../tree/paths.ts";
import { Changed } from "./Delivered.tsx";
import {
  columnsOf,
  definitionGroups,
  definitionProperties,
  definitionValues,
  type Filling,
  redefined,
  withButton,
} from "./settings.tsx";
import { titleOf } from "./title.ts";

export interface Loaded {
  data: Building;
  /** What can be opened besides it. */
  side: ReactNode;
  refetch: () => Promise<unknown>;
  /** Why nothing can be changed. */
  lock: ReactNode;
}

/** What is kept while someone is on the page of a guard. */
export interface Kept {
  first: Settings;
  settings: Settings;
  example: Example | null;
  /** Where the guard goes. */
  target: GuardPlace;
  start: number | null;
}

/** In the state of the address, for a widget that is made in steps. */
export interface Started {
  /** Where the first step is in the history of the browser. */
  start?: number;
}

export const placeInHistory = () => (history.state as { idx?: number } | null)?.idx ?? 0;

/** Record that the widget is seen with, and its type. */
interface Example {
  object: string;
  id: string;
}

/** Name of what is kept, for a widget. */
export const stashOf = (id: string | null) => `widget.${id ?? "new"}`;

/** In the state of the address, after it was made. */
interface Arrival {
  made?: boolean;
}

interface Props extends Loaded {
  /** As it is saved, `null` for a new one. */
  widget: WidgetDetail | null;
  first: Settings;
  /** Whether it shows several records where it goes, whatever its object or for each. */
  several: boolean | ((object: string) => boolean);
  /** The ways that lead to its records from pages. It is shown from one of them. */
  starts: Node[];
  /** The objects that it can show. */
  choices: WidgetObject[];
  trip: WidgetTrip | null;
  resumed: Kept | null;
  returned: unknown;
}

/** Starts again from what is saved once someone else changed it. */
export function WidgetEditor(props: Props) {
  const [round, setRound] = useState(0);
  return (
    <Editing
      key={round}
      {...props}
      {...(round > 0 && { resumed: null })}
      again={async () => {
        await props.refetch();
        setRound(round + 1);
      }}
    />
  );
}

function Editing({
  data,
  side,
  lock,
  widget,
  first: given,
  several: severalOf,
  starts,
  choices,
  trip,
  resumed,
  returned,
  again,
}: Props & { again: () => Promise<void> }) {
  const { tenant, production, path } = useTenant();
  const { pathname, state } = useLocation();
  const languages = languagesOf(tenant);
  const [own] = languages;
  const readOnly = Boolean(lock);
  // What was saved last: nothing is lost by leaving it.
  const [first, setFirst] = useState<Settings>(() => settingsOf(resumed?.first ?? given));
  const [version, setVersion] = useState(widget?.version ?? "");
  const [settings, setSettings] = useState<Settings>(() => {
    if (!resumed) return first;
    const guard = (returned as Returned | null)?.guard;
    return guard ? withGuard(resumed.settings, resumed.target, guard) : resumed.settings;
  });
  const [example, setExample] = useState(resumed?.example ?? null);
  /** `null` when it was not made in steps. */
  const [start] = useState(() => resumed?.start ?? (state as Started | null)?.start ?? null);
  /** To leave them all behind. */
  const leaving = () => ({
    replace: true,
    steps: start === null ? 0 : Math.max(0, placeInHistory() - start),
  });
  const [asked, setAsked] = useState(false);
  const [naming, setNaming] = useState(false);
  const [menu, setMenu] = useState<{ x: number; y: number; from: Element | null } | null>(null);
  const [question, setQuestion] = useState<Question | null>(null);
  const [done, setDone] = useState(() =>
    (returned as Arrival | null)?.made ? t.building.created : null,
  );
  usePageTitle(named(settings.labels) || t.building.create);

  const formOf = (of: Settings) => data.components.find(({ key }) => key === of.component)!;
  const component = formOf(settings);
  const isButton = component.reading === "button";
  const several = typeof severalOf === "function" ? severalOf(settings.object) : severalOf;
  const object = data.objects.find((one) => one.object === settings.object)!;
  const uses = widget?.used_by ?? [];
  const changed = !same(settings, first);
  const toSave = useRef<HTMLFormElement>(null);
  const unsaved = useUnsavedChanges(changed, toSave);
  /** Where it goes back to: a page of a module, or that of a record. */
  const screen = data.screens.find((one) => one.key === trip?.screen) ?? null;
  const module = screen?.module ?? null;
  const returning = module === null ? t.building : t.pages;
  const key =
    widget?.key ??
    keyOf(
      settings.labels,
      data.widgets.map((one) => one.key),
      keyFor,
    );

  // This one is only taken back once.
  useEffect(() => {
    if (!resumed) return;
    const query = new URLSearchParams(location.search);
    query.delete(RESUMED);
    // For a new one, a reload stays at this step.
    const usr = widget ? null : { step: { type: "settings", settings: given }, start };
    history.replaceState({ ...history.state, usr }, "", addressWith(location.pathname, query));
    forget(tenant.id, stashOf(widget?.id ?? null));
  }, [resumed, tenant.id, widget, given, start]);
  // The button that was pressed is gone with the steps, or with the page that made it.
  useEffect(() => {
    if (readOnly || document.activeElement !== document.body) return;
    document.querySelector<HTMLElement>(".pg-title")?.focus({ preventScroll: true });
  }, [readOnly]);

  const way = startFor(data, settings, starts);
  const seen = useExample(way.from, example?.object === way.from ? example.id : null);
  // Trying what is not saved takes the same right as saving it.
  const { can } = useTenant();
  const tries = can("schemas.write");
  const shown = tries && seen.record ? { from: way.from, record: seen.record.id } : null;
  const { button } = settings.definition;
  const guard = button?.guard ?? settings.definition.guard;
  const asks = guard ? { object: settings.object, path: way.path } : null;
  const total = useRecordCount(shown, asks);
  const met = useRecordCount(shown, asks, guard);

  const change = (next: Settings) => {
    setSettings(next);
    setDone(null);
    if (save.error) save.reset();
  };
  /** As the server wrote it: nothing is left to save. */
  const shows = (saved: WidgetDetail, told: string) => {
    setFirst(settingsOf(saved));
    setSettings(settingsOf(saved));
    setVersion(saved.version);
    setQuestion(null);
    setDone(told);
  };
  const save = useWidgetChange<WidgetInput, WidgetDetail>(
    (api, input) =>
      widget
        ? api("PUT", `/widgets/${widget.id}?${new URLSearchParams({ version })}`, input)
        : api("POST", "/widgets", {
            ...input,
            labels: namesToSend(tenant, input.labels, LABELS),
            ...(key && { key }),
          }),
    {
      onSaved: () => {
        if (trip || !widget) unsaved.release();
      },
      onDone: (saved) => {
        if (trip) {
          const state: Made = widget ? {} : { widget: saved.key };
          return unsaved.leave(path(trip.back), { ...leaving(), state });
        }
        if (!widget) {
          const state: Arrival = { made: true };
          return unsaved.leave(path(widgetPath(saved.id)), { ...leaving(), state });
        }
        shows(saved, t.building.saved);
      },
    },
  );
  const send = () =>
    save.mutate(settings, {
      onError: (error) => {
        const reason = error instanceof ApiError ? error.reason : null;
        setQuestion(
          reason?.reason === "widget_changed" ? { type: "conflict", by: reason.by } : null,
        );
      },
    });
  const problems = problemsOf(settings, component, own);
  const submit = () => {
    setAsked(true);
    setDone(null);
    if (Object.keys(problems).length > 0) return;
    if (trip && widget && !changed) return unsaved.leave(path(trip.back), { replace: true });
    if (uses.length > 1 && changed) return setQuestion({ type: "everywhere" });
    send();
  };

  const origin = useOrigin();
  const { own: sendable = [] } = useApplicationEvents(isButton).data ?? {};
  const block = blockOf(data.structure, settings.object) ?? "";
  const reach = reachOf(data.modules, block);
  // Those of the base object: every module knows it.
  const isOwn = data.modules.some(({ key }) => key === block);
  const events = data.modules
    .filter(({ key }) => !isOwn || reach.includes(key))
    .map(({ key, labels }) => ({
      module: named(labels),
      events: sendable.filter(({ module }) => module === key),
    }));
  const event = sendable.find((one) => targetOf(one) === button?.event);
  const schemas = useSchemas().data;
  const fieldsOf = (of: string | undefined) => {
    const sent = sendable.find((one) => targetOf(one) === of);
    return activeFields(schemas?.find(({ id }) => id === sent?.schema_id));
  };

  const here = `${WIDGETS_PATH}/${widget?.id ?? "nouveau"}`;
  const query = new URLSearchParams(location.search);
  query.set(RESUMED, "1");
  const filling: Filling = {
    settings,
    component,
    information: object.information,
    several,
    languages,
    guards: data.guards,
    events,
    readOnly,
    met: guard && met !== null && total !== null ? t.arrange.met(met, total) : undefined,
    change,
    back: addressWith(here, query),
    from: named(settings.labels) || t.building.create,
    toGuard: (to, target) => {
      const stash: Kept = { first, settings, example, target, start };
      keep(tenant.id, stashOf(widget?.id ?? null), stash);
      // For whoever comes back with the button of the browser.
      history.replaceState(history.state, "", addressWith(location.pathname, query));
      unsaved.release();
      unsaved.leave(path(to));
    },
  };
  const fixed = readOnly || uses.length > 0;
  const properties: Property[] = [
    ...(widget ? nameProperties(tenant, readOnly) : newNameProperties(tenant, false)),
    { key: "key", label: t.objects.key, group: "general", type: "text", readOnly: true },
    {
      key: "component",
      label: t.arrange.form,
      group: "general",
      type: "choice",
      ...(component.form && { help: t.forms.changeCode }),
      required: true,
      readOnly,
      choices: data.components
        .filter(
          (one) =>
            one.key === component.key ||
            (!(several && needsOne(one)) &&
              formInReach({ ...data, screen }, one, settings.object)),
        )
        .map((one) => {
          const module = data.modules.find(({ key }) => key === one.form?.module);
          return {
            value: one.key,
            label: named(one.names),
            // Those of the company come under their module.
            ...(module && { group: named(module.labels) }),
          };
        }),
    },
    {
      key: "object",
      label: t.objects.object,
      group: "data",
      type: "choice",
      required: true,
      readOnly: fixed,
      choices: (fixed
        ? [object]
        : choices.filter((one) => formInReach({ ...data, screen }, component, one.object))
      ).map((one) => ({
        value: one.object,
        label: named(one.one),
      })),
      ...(uses.length > 0 && !readOnly && { help: t.building.keepsObject }),
    },
    ...definitionProperties(filling),
    ...(widget
      ? [
          {
            key: "uses",
            label: t.building.placed,
            group: "uses",
            type: "custom",
            render: () => (
              <div className="wide">
                {uses.length > 0 ? (
                  <Places data={data} uses={uses} linked={!readOnly && !trip} />
                ) : (
                  t.building.nowhere
                )}
              </div>
            ),
          } satisfies Property,
        ]
      : []),
  ];
  const missing = asked
    ? Object.fromEntries(
        Object.entries(problems).map(([path, problem]) => [
          path,
          problem === "place" && path === "definition.places.title"
            ? t.arrange.titleNeeded
            : t.arrange.problems[problem],
        ]),
      )
    : {};
  const { error } = save;
  const refused =
    error && question === null
      ? { [(error instanceof ApiError && error.field) || ""]: messageOf(error) }
      : {};
  const { placed: errors, others } = sorted({ ...missing, ...refused }, [
    ...properties,
    // Told in the middle.
    ...(isButton ? ["values", "question", "roles"] : []).map(
      (key): Property => ({ key: `definition.button.${key}`, label: "", group: "", type: "text" }),
    ),
  ]);
  if (Object.keys(missing).length > 0) others.unshift(t.arrange.toFix);

  const usualNames = (of: WidgetObject) =>
    titleOf(of, !needsOne(component), [...languages, "en"], isButton);
  /** Whether nobody named it yet. */
  const isUsual = (of: WidgetObject) => same(settings.labels, usualNames(of));
  /** About other records: what it read of the former ones means nothing any more. */
  const showOther = (to: string) => {
    const next = data.objects.find((one) => one.object === to)!;
    const many = typeof severalOf === "function" ? severalOf(to) : severalOf;
    change({
      ...settings,
      ...(isUsual(object) && { labels: usualNames(next) }),
      object: to,
      definition: reshaped(emptied(settings.definition), component, next.information, many),
    });
    setQuestion(null);
  };

  const relabel = (labels: Settings["labels"], language: Language) => {
    // The names that it had by itself no longer say the same in other languages.
    const alone = !widget && language === own && isUsual(object);
    change({ ...settings, labels: alone ? { [own]: labels[own] } : labels });
  };
  // The one that is seen, which may be a translation.
  const language = shownLanguage(settings.labels);
  const arranging: Arranging | null = readOnly
    ? null
    : {
        title: settings.labels[language] ?? "",
        onRename: (title) => relabel({ ...settings.labels, [language]: title }, language),
        naming,
        setNaming,
        columns: columnsOf(filling),
      };
  const canDelete = widget !== null && !trip;
  const menuItems: MenuItem[] = [
    // A button has no title: its words are in the grid.
    ...(isButton
      ? []
      : [{ key: "rename", label: t.arrange.rename, onSelect: () => setNaming(true) }]),
    ...(canDelete
      ? [
          {
            key: "delete",
            label: t.arrange.deleteWidget,
            danger: true,
            onSelect: () => setQuestion({ type: "delete" }),
          },
        ]
      : []),
  ];

  const name = named(settings.labels) || t.building.create;
  const company = (production ?? tenant).name;
  /** The one that the company made, which it comes with. */
  const home = data.modules.find(
    ({ key: one }) => one === blockOf(data.structure, settings.object),
  );
  return (
    <>
      <Layout
        side={side}
        path={pathname}
        grid={() => (
          <Grid
            form={toSave}
            subject={widget?.id ?? "new"}
            kind={
              home
                ? t.building.ofModule(named(home.labels))
                : widget
                  ? t.building.addedBy(company)
                  : named(component.names)
            }
            title={widget ? name : t.building.create}
            lock={lock}
            done={done}
            groups={[
              { key: "general", label: t.objects.general },
              ...(widget ? translations(tenant) : newTranslations(tenant)),
              { key: "data", label: t.arrange.data },
              ...definitionGroups(filling),
              ...(widget ? [{ key: "uses", label: t.building.placed }] : []),
            ]}
            properties={properties}
            values={{
              ...nameValues(settings.labels),
              key: key || null,
              component: component.key,
              object: settings.object,
              ...definitionValues(filling),
            }}
            errors={errors}
            onChange={(property, value) => {
              const labels = renamed(settings.labels, property, value);
              if (labels) return relabel(labels, property.slice(LABELS.length) as Language);
              if (property === "component") {
                const form = data.components.find((one) => one.key === value)!;
                const definition = reshaped(
                  settings.definition,
                  form,
                  object.information,
                  several,
                );
                return change({ ...settings, component: form.key, definition });
              }
              if (property === "object") {
                const to = String(value);
                if (isEmptied(settings.definition)) return showOther(to);
                return setQuestion({ type: "object", to });
              }
              const next = redefined(settings, property, value);
              const sends = next.definition.button;
              if (sends && sends.event !== button?.event) {
                return change(withButton(next, { ...sends, values: askedAtFirst(fieldsOf(sends.event)) }));
              }
              change(next);
            }}
            {...(!readOnly && { onSubmit: submit })}
            footer={
              !readOnly && (
                <>
                  <Others texts={others} />
                  {widget && !trip ? (
                    <SaveButton changed={changed} busy={save.isPending} />
                  ) : widget ? (
                    <SavingButton busy={save.isPending}>{returning.saveAndReturn}</SavingButton>
                  ) : (
                    <Button type="submit" primary busy={save.isPending}>
                      {trip ? returning.createAndReturn : t.building.submit}
                    </Button>
                  )}
                  {(trip || !widget) && (
                    <LinkButton to={path(trip?.back ?? origin ?? "objets")}>{t.common.cancel}</LinkButton>
                  )}
                  {canDelete && (
                    <Button danger onClick={() => setQuestion({ type: "delete" })}>
                      {t.common.delete}
                    </Button>
                  )}
                </>
              )
            }
          />
        )}
      >
        <div className="building stack">
          {trip && (
            <Return trip={trip}>
              {widget ? t.guards.waiting(trip.from) : t.building.comeBack(trip.into ?? trip.from)}
            </Return>
          )}
          {widget && home && !readOnly && !trip && (
            <Changed
              widget={{ ...widget, ...first, version }}
              data={data}
              filling={{ ...filling, settings: first, component: formOf(first) }}
              idle={changed || save.isPending}
              onDone={(saved) => shows(saved, t.building.takenBack)}
            />
          )}
          {tries ? (
            <>
              <div className="row apart">
                <ExampleChoice
                  label={t.building.previewWith}
                  object={way.from}
                  record={seen.record}
                  first={seen.first}
                  onChange={(id) => setExample({ object: way.from, id })}
                />
                <span className="muted">
                  {told(nodesOf(data.objects, way, false) ?? [])}
                </span>
              </div>
              {/* Its title and its button have the focus: only the menu is heard here. */}
              {/* oxlint-disable-next-line jsx-a11y/no-static-element-interactions */}
              <div
                className="arrange-widget selected"
                onContextMenu={(event) => {
                  const { target } = event;
                  // What is typed has the menu of the browser, to paste.
                  if (target instanceof Element && target.closest("input, .context-menu")) return;
                  if (readOnly || menuItems.length === 0) return;
                  event.preventDefault();
                  const from = document.activeElement;
                  setMenu({ ...placeFor(event, from), from });
                }}
              >
                <WidgetPreview
                  settings={settings}
                  component={component}
                  name={name}
                  shown={shown}
                  place={{ path: way.path }}
                  arranging={arranging}
                />
              </div>
            </>
          ) : (
            <p className="card muted">{t.building.noPreview}</p>
          )}
          {button && isButton && (
            <ButtonSettings
              button={button}
              object={settings.object}
              objects={data.objects}
              event={event}
              fields={fieldsOf(button.event)}
              readOnly={readOnly}
              problem={(path) => refused[`definition.button.${path}`] ?? null}
              onChange={(more) => change(withButton(settings, { ...button, ...more }))}
            />
          )}
        </div>
      </Layout>
      {menu && (
        <Menu
          title={name}
          items={menuItems}
          x={menu.x}
          y={menu.y}
          onClose={(chosen) => {
            setMenu(null);
            if (!chosen && menu.from instanceof HTMLElement) menu.from.focus({ preventScroll: true });
          }}
        />
      )}
      {question?.type === "everywhere" && (
        <Dialog title={t.building.everywhere(name)} onClose={() => setQuestion(null)}>
          <p>{t.building.allChange(uses.length)}</p>
          <Places data={data} uses={uses} linked={false} />
          <div className="row">
            <Button primary writes busy={save.isPending} onClick={send}>
              {t.building.changeAll(uses.length)}
            </Button>
            <Button onClick={() => setQuestion(null)}>{t.common.cancel}</Button>
          </div>
        </Dialog>
      )}
      {question?.type === "conflict" && (
        <Dialog title={t.building.changedBy(question.by)} onClose={() => setQuestion(null)}>
          <p>{t.arrange.changedHelp}</p>
          <div className="row">
            <Button primary onClick={() => void again()}>
              {t.arrange.seeTheirs}
            </Button>
            <Button onClick={() => setQuestion(null)}>{t.arrange.stay}</Button>
          </div>
        </Dialog>
      )}
      {question?.type === "object" && (
        <Dialog title={t.arrange.changeObject} onClose={() => setQuestion(null)}>
          <p>{t.arrange.changeObjectHelp}</p>
          <div className="row">
            <Button primary onClick={() => showOther(question.to)}>
              {t.arrange.changeObjectConfirm}
            </Button>
            <Button onClick={() => setQuestion(null)}>{t.common.cancel}</Button>
          </div>
        </Dialog>
      )}
      {question?.type === "delete" && widget && (
        <Delete
          data={data}
          widget={widget}
          onClose={() => setQuestion(null)}
          onDeleted={unsaved.release}
          onDone={() => unsaved.leave(path("objets"), { replace: true })}
        />
      )}
      {unsaved.dialog}
    </>
  );
}

/** What asks something before it goes on. */
type Question =
  | { type: "everywhere" }
  | { type: "conflict"; by: string | null }
  | { type: "object"; to: string }
  | { type: "delete" };

/**
 * The way that a widget is shown from: one of those that lead to it, or else that of a page. A
 * widget that no page can show is seen with one of its own records.
 */
function startFor({ screens, objects, components }: Building, settings: Settings, starts: Node[]) {
  const component = components.find(({ key }) => key === settings.component)!;
  const pages = screens.flatMap(({ object }) => {
    const root = object === null ? null : rootOf(objects, object, false);
    return root ? reached(objects, [root]) : [];
  });
  return (
    waysFor(settings, component, starts)[0] ??
    waysFor(settings, component, pages)[0] ?? { from: settings.object, path: [] }
  );
}

/** Where someone comes from, and goes back to. */
export function Return({ trip, children }: { trip: WidgetTrip; children: string }) {
  const { path } = useTenant();
  return (
    <>
      <BackLink to={path(trip.back)}>{trip.from}</BackLink>
      <p className="banner info">{children}</p>
    </>
  );
}

/** The pages that have it. Each one leads to where it is arranged. */
function Places({
  data: { screens },
  uses,
  linked,
}: {
  data: Building;
  uses: WidgetDetail["used_by"];
  linked: boolean;
}) {
  const { path } = useTenant();
  return (
    <ul className="stack tight">
      {uses.map(({ id, labels }) => {
        const screen = screens.find(({ layout }) => layout === id);
        return (
          <li key={id}>
            {screen && linked ? (
              <Link to={path(arrangePath(screen.key, null))}>{named(labels)}</Link>
            ) : (
              named(labels)
            )}
          </li>
        );
      })}
    </ul>
  );
}

/** For good, unlike what leaves a page. Not while one still has it. */
function Delete({
  data,
  widget,
  onClose,
  onDeleted,
  onDone,
}: {
  data: Building;
  widget: WidgetDetail;
  onClose: () => void;
  onDeleted: () => void;
  onDone: () => void;
}) {
  const remove = useWidgetChange<void>((api) => api("DELETE", `/widgets/${widget.id}`), {
    onSaved: onDeleted,
    onDone,
  });
  const name = named(widget.labels);
  if (widget.used_by.length > 0) {
    return (
      <Dialog title={t.guards.kept(name)} onClose={onClose}>
        <p>{t.building.placedOn}</p>
        <Places data={data} uses={widget.used_by} linked />
        <p className="muted">{t.building.removeFirst}</p>
        <div className="row">
          <Button onClick={onClose}>{t.common.close}</Button>
        </div>
      </Dialog>
    );
  }
  return (
    <Deletion
      name={name}
      what={t.arrange.deleteWidget}
      error={remove.error}
      busy={remove.isPending}
      onConfirm={() => remove.mutate()}
      onClose={onClose}
    >
      {t.building.nowhere}
    </Deletion>
  );
}
