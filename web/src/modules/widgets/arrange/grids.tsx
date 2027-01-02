/** The settings of what is selected, except those of a widget. */
import { type ReactNode, useState } from "react";
import type { Section } from "../../../api/types/Section.ts";
import type { SectionArrangement } from "../../../api/types/SectionArrangement.ts";
import type { SectionTab } from "../../../api/types/SectionTab.ts";
import type { SectionWidth } from "../../../api/types/SectionWidth.ts";
import type { WidgetSize } from "../../../api/types/WidgetSize.ts";
import { useTenant } from "../../../core/tenant.ts";
import { t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";
import type { Choice, Property, Row } from "../../../property-grid/index.ts";
import { Button, Dialog } from "../../../ui/controls.tsx";
import { MenuButton, type MenuItem } from "../../../ui/Menu.tsx";
import { useReveal } from "../../../ui/Saving.tsx";
import {
  Grid,
  nameProperties,
  nameValues,
  renamed,
  translations,
} from "../../schemas/objects/Grid.tsx";
import { isKept, nameOf } from "./Canvas.tsx";
import { type GuardSource, guardProperty } from "../../guards/guardProperty.tsx";
import { withGuard } from "./draft.ts";
import { type Editor, pagesFrom, sorted, textsOf, useEditor } from "./editor.ts";
import { ScreenGrid } from "./ScreenGrid.tsx";
import {
  arrange,
  type Direction,
  edit,
  each,
  type Element,
  find,
  type Found,
  inside,
  type Linking,
  nudge,
  placesFor,
} from "./sections.ts";

export const choices = <T extends string>(texts: Record<T, string>): Choice[] =>
  Object.entries<string>(texts).map(([value, label]) => ({ value, label }));

/** What is inside, each with its place. */
function rowsOf(editor: Editor, within: string | null): Row[] {
  const rows: Row[] = [];
  each(editor.draft.sections, (key, { element, within: around, index }) => {
    if (around !== within) return;
    const kind = {
      section: t.arrange.section,
      tab: t.arrange.tab,
      widget: "",
      supplied: "",
      link: t.pages.link,
      list: t.pages.list,
    }[element.type];
    rows.push({ key, label: `${index + 1}. ${nameOf(element, editor)}`, detail: kind });
  });
  return rows;
}

const contentGroup = (editor: Editor, within: string | null, label: string) => ({
  key: "content",
  label,
  rows: { items: rowsOf(editor, within), empty: t.arrange.nothingHere, onOpen: editor.select },
});

/** Before anything is selected. */
export function WholeGrid({ onReset }: { onReset: () => void }) {
  const editor = useEditor();
  return (
    <ScreenGrid
      data={editor.data}
      more={[contentGroup(editor, null, t.arrange.content)]}
      footer={
        // Only the page of a record came with something to go back to.
        editor.data.screen.object !== null && (
          <Button onClick={onReset}>{t.arrange.reset}</Button>
        )
      }
    />
  );
}

/**
 * At the top of its grid: the same as its menu on the page. Moving it is there too, for whoever
 * cannot drag it. `side`: the tabs are side by side.
 */
export function Actions({
  of,
  side = false,
  more = [],
}: {
  of: string;
  side?: boolean;
  more?: MenuItem[];
}) {
  const editor = useEditor();
  const { draft, nudge: go, remove } = editor;
  const { up, down, before, after } = t.arrange;
  const { element } = find(draft.sections, of)!;
  const way = (key: string, by: Direction, label: string): MenuItem => ({
    key,
    label,
    disabled: nudge(draft.sections, of, by) === null,
    onSelect: () => go(of, by),
  });
  return (
    <MenuButton
      title={nameOf(element, editor)}
      items={[
        ...more,
        way("up", -1, side ? before : up),
        way("down", 1, side ? after : down),
        {
          key: "delete",
          label: t.common.delete,
          danger: true,
          apart: true,
          onSelect: () => remove(of),
        },
      ]}
      note={isKept(element) && t.arrange.staysOffered}
    />
  );
}

/** What it is in, to move it far away at once. */
export function withinProperty(editor: Editor, key: string): Property {
  const { sections } = editor.draft;
  const places = placesFor(sections, key).map((place) => ({
    value: place ?? "",
    label: place === null ? textsOf(editor.data).directly : placeName(editor, place),
  }));
  return {
    key: "within",
    label: t.arrange.within,
    group: "position",
    type: "choice",
    required: true,
    choices: places,
  };
}

/** « Détail › Général ». */
export function placeName(editor: Editor, key: string): string {
  const found = find(editor.draft.sections, key)!;
  const around = [...found.around, key].map(
    (one) => nameOf(find(editor.draft.sections, one)!.element, editor),
  );
  return around.join(" › ");
}

export function moveInto(editor: Editor, key: string, value: unknown) {
  const container = value === "" || value === null ? null : String(value);
  const found = container === null ? null : find(editor.draft.sections, container)?.element;
  const count =
    container === null
      ? editor.draft.sections.length
      : found?.type === "tab"
        ? found.tab.sections.length
        : found?.type === "section"
          ? (found.section.content?.length ?? 0)
          : 0;
  editor.move(key, container, count);
}

export const whenGroup = () => ({ key: "when", label: t.arrange.whenShown });

/** What choosing a guard of something there needs. */
export const withGuardOf = (
  editor: Editor,
  key: string,
  onChange: GuardSource["onChange"],
): GuardSource => ({
  guards: editor.data.guards,
  back: editor.back,
  from: nameOf(find(editor.draft.sections, key)!.element, editor),
  onChange,
  onLeave: (path) => editor.toGuard(path, key),
});

/** Only a screen about a record has something to check. */
export function whenProperty(editor: Editor, key: string, value: string | undefined): Property[] {
  const { object } = editor.data.screen;
  if (object === null) return [];
  const source = withGuardOf(editor, key, (guard) =>
    editor.setDraft(withGuard(editor.draft, key, guard)),
  );
  const { ifRecord: label, always: none } = t.arrange;
  return [guardProperty(source, { property: "guard", group: "when", label, object, value, none })];
}

export function SectionGrid({ section, found }: { section: Section; found: Found }) {
  const editor = useEditor();
  const { tenant } = useTenant();
  const { draft, setDraft, errors } = editor;
  const [leaving, setLeaving] = useState<SectionArrangement | null>(null);
  const [tooDeep, setTooDeep] = useState(false);
  const { key } = section;
  const set = (sections: Section[]) => setDraft({ ...draft, sections });
  const change = (more: Partial<Section>) =>
    set(
      edit(draft.sections, key, (element) => {
        if (element.type === "section") Object.assign(element.section, more);
      }),
    );
  const rearrange = (to: SectionArrangement) => {
    const { firstTab } = t.arrange;
    const next = arrange(draft.sections, key, to, { [editor.language]: firstTab });
    setTooDeep(next === null);
    setLeaving(null);
    if (next) set(next);
  };
  const inTabs = section.arrangement === "tabs";
  const properties: Property[] = [
    // None at all shows nothing.
    ...nameProperties(tenant, false, t.arrange.nameHelp).map((one) => ({ ...one, required: false })),
    {
      key: "arrangement",
      label: t.arrange.content,
      group: "arrangement",
      type: "choice",
      required: true,
      choices: choices(t.arrange.arrangements),
    },
    {
      key: "width",
      label: t.arrange.width,
      group: "arrangement",
      type: "choice",
      required: true,
      choices: choices(t.arrange.widths),
    },
    withinProperty(editor, key),
  ];
  const { placed, others } = sorted(errors, properties);
  if (tooDeep) placed["arrangement"] = t.arrange.tooDeep;
  return (
    <>
      <Grid
        subject={key}
        kind={t.arrange.section}
        title={nameOf({ type: "section", section }, editor)}
        groups={[
          { key: "general", label: t.objects.general },
          ...translations(tenant),
          { key: "arrangement", label: t.arrange.arrangement },
          contentGroup(editor, key, inTabs ? t.widgets.tabs : t.arrange.content),
          { key: "position", label: t.arrange.position },
        ]}
        properties={properties}
        values={{
          ...nameValues(section.labels ?? {}),
          arrangement: section.arrangement,
          width: section.width,
          within: found.within ?? "",
        }}
        errors={placed}
        onChange={(name, value) => {
          setTooDeep(false);
          const labels = renamed(section.labels ?? {}, name, value);
          if (labels) change({ labels });
          else if (name === "width") change({ width: value as SectionWidth });
          else if (name === "within") moveInto(editor, key, value);
          else if (inTabs && value !== "tabs") setLeaving(value as SectionArrangement);
          else rearrange(value as SectionArrangement);
        }}
        actions={<Actions of={key} />}
        footer={others.length > 0 && <Others texts={others} />}
      />
      {leaving && (
        <Dialog title={t.arrange.leaveTabs} onClose={() => setLeaving(null)}>
          <p>{t.arrange.leaveTabsHelp}</p>
          <div className="row">
            <Button primary onClick={() => rearrange(leaving)}>
              {t.arrange.leaveTabsConfirm}
            </Button>
            <Button onClick={() => setLeaving(null)}>{t.common.cancel}</Button>
          </div>
        </Dialog>
      )}
    </>
  );
}

export function TabGrid({ tab }: { tab: SectionTab }) {
  const editor = useEditor();
  const { tenant } = useTenant();
  const { draft, errors } = editor;
  const { key } = tab;
  const properties: Property[] = [
    ...nameProperties(tenant, false),
    ...whenProperty(editor, key, tab.guard),
  ];
  const { placed, others } = sorted(errors, properties);
  return (
    <Grid
      subject={key}
      kind={t.arrange.tab}
      title={named(tab.labels) || t.arrange.tab}
      groups={[
        { key: "general", label: t.objects.general },
        ...translations(tenant),
        ...(editor.data.screen.object === null ? [] : [whenGroup()]),
        contentGroup(editor, key, t.arrange.content),
      ]}
      properties={properties}
      values={nameValues(tab.labels)}
      errors={placed}
      onChange={(name, value) => {
        const labels = renamed(tab.labels, name, value);
        if (!labels) return;
        const sections = edit(draft.sections, key, (element) => {
          if (element.type === "tab") element.tab.labels = labels;
        });
        editor.setDraft({ ...draft, sections });
      }}
      actions={<Actions of={key} side />}
      footer={others.length > 0 && <Others texts={others} />}
    />
  );
}

/** The size only counts among others side by side. */
export function sizeProperty(editor: Editor, found: Found): Property[] {
  const around = find(editor.draft.sections, found.within)?.element;
  if (around?.type !== "section" || around.section.arrangement !== "left") return [];
  return [
    {
      key: "size",
      label: t.arrange.size,
      group: "position",
      type: "segmented",
      choices: choices(t.arrange.sizes),
    },
  ];
}

export function resize(editor: Editor, key: string, size: WidgetSize) {
  const sections = edit(editor.draft.sections, key, (element) => {
    if (element.type === "widget") element.placed.size = size;
    if (element.type === "supplied") element.supplied.size = size;
  });
  editor.setDraft({ ...editor.draft, sections });
}

/** Its own text only counts when there is one. */
export function LinkGrid({ link, found }: { link: Linking; found: Found }) {
  const editor = useEditor();
  const { tenant } = useTenant();
  const { data, draft, errors } = editor;
  const { key, page, labels = {} } = link;
  const pages = pagesFrom(data);
  // One that is gone, or out of reach since.
  const offered = pages.some(({ value }) => value === page);
  const target = data.screens.find((screen) => screen.key === page);
  const properties: Property[] = [
    {
      key: "page",
      label: t.pages.target,
      group: "general",
      type: "choice",
      required: true,
      choices: offered
        ? pages
        : [...pages, { value: page, label: target ? named(target.names) : page }],
    },
    ...nameProperties(tenant, false, t.pages.linkTextHelp).map((one, index) =>
      index === 0 ? ({ ...one, label: t.pages.linkText, required: false } as Property) : one,
    ),
    withinProperty(editor, key),
  ];
  const { placed, others } = sorted(errors, properties);
  function change(name: string, value: unknown) {
    if (name === "within") return moveInto(editor, key, value);
    const texts = renamed(labels, name, value as string | null);
    const sections = edit(draft.sections, key, (element) => {
      if (element.type !== "link") return;
      if (name === "page") element.link.page = String(value);
      if (!texts) return;
      delete element.link.labels;
      if (Object.values(texts).some((text) => text?.trim())) element.link.labels = texts;
    });
    editor.setDraft({ ...draft, sections });
  }
  return (
    <Grid
      subject={key}
      kind={t.pages.link}
      title={nameOf({ type: "link", link }, editor)}
      warning={target ? undefined : t.pages.goneTarget}
      groups={[
        { key: "general", label: t.objects.general },
        ...translations(tenant),
        { key: "position", label: t.arrange.position },
      ]}
      properties={properties}
      values={{ page, ...nameValues(labels), within: found.within ?? "" }}
      errors={placed}
      onChange={change}
      actions={<Actions of={key} />}
      footer={others.length > 0 && <Others texts={others} />}
    />
  );
}

/** What is wrong and has no property here. */
export function Others({ texts }: { texts: string[] }): ReactNode {
  useReveal(texts.length > 0);
  return (
    texts.length > 0 && (
      <p role="alert" className="error arrange-others">
        {[...new Set(texts)].join(" ")}
      </p>
    )
  );
}

/** The names of what is in an element, for a question. */
export function namesInside(editor: Pick<Editor, "data" | "draft">, key: string): string[] {
  return [
    ...new Set(
      inside(editor.draft.sections, key).map((element: Element) => nameOf(element, editor)),
    ),
  ];
}

