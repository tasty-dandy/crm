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
import { Icon } from "../../../ui/Icon.tsx";
import { GuardChoice } from "../../guards/GuardChoice.tsx";
import {
  Grid,
  nameProperties,
  nameValues,
  renamed,
  translations,
} from "../../schemas/objects/Grid.tsx";
import { nameOf } from "./Canvas.tsx";
import { type GuardPlace, withGuard } from "./draft.ts";
import { type Editor, sorted, useEditor } from "./editor.ts";
import {
  arrange,
  canAddSection,
  edit,
  each,
  type Element,
  find,
  type Found,
  inside,
  nudge,
  placesFor,
  type Supplied,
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
export function ScreenGrid() {
  const editor = useEditor();
  const name = named(editor.data.screen.names);
  return (
    <Grid
      subject="screen"
      kind={t.arrange.screen}
      title={name}
      groups={[
        { key: "general", label: t.objects.general, help: t.arrange.pick },
        contentGroup(editor, null, t.arrange.content),
      ]}
      properties={[]}
      values={{}}
      footer={
        <Button onClick={() => editor.addSection(null)}>
          <Icon name="plus" size={18} /> {t.arrange.section}
        </Button>
      }
    />
  );
}

/** Up, down, and away. `side`: the tabs are side by side. */
export function Moves({ of, side = false }: { of: string; side?: boolean }) {
  const { draft, nudge: go, remove } = useEditor();
  const { up, down, before, after } = t.arrange;
  const ways = [
    { by: -1, label: side ? before : up, icon: side ? "left" : "arrowUp" },
    { by: 1, label: side ? after : down, icon: side ? "right" : "arrowDown" },
  ] as const;
  return (
    <>
      {ways.map(({ by, label, icon }) => (
        <Button key={by} idle={nudge(draft.sections, of, by) === null} onClick={() => go(of, by)}>
          <Icon name={icon} size={16} /> {label}
        </Button>
      ))}
      <Button onClick={() => remove(of)}>{side ? t.common.delete : t.arrange.remove}</Button>
    </>
  );
}

/** What it is in, to move it far away at once. */
export function withinProperty(editor: Editor, key: string): Property {
  const { sections } = editor.draft;
  const places = placesFor(sections, key).map((place) => ({
    value: place ?? "",
    label: place === null ? t.arrange.directly : placeName(editor, place),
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

/** The guard of a tab, or of where a widget is placed. */
export function guardProperty(
  editor: Editor,
  key: string,
  options: {
    place: GuardPlace;
    /** Key and group of the property. */
    property: string;
    group: string;
    label: string;
    object: string;
    value: string | undefined;
    none: string;
    status?: string | undefined;
  },
): Property {
  const { data, draft } = editor;
  const { place, property, group, label, object, value, none, status } = options;
  const from = nameOf(find(draft.sections, key)!.element, editor);
  return {
    key: property,
    label,
    group,
    type: "custom",
    status: status ? { tone: "success", text: status } : undefined,
    render: (control) => (
      <GuardChoice
        control={control}
        value={value}
        guards={data.guards}
        none={none}
        trip={{ object, back: editor.back, from }}
        onChange={(guard) =>
          editor.setDraft(withGuard(draft, data.widgets, key, place, guard))
        }
        onLeave={(path) => editor.toGuard(path, key, place)}
      />
    ),
  };
}

export const whenGroup = () => ({ key: "when", label: t.arrange.whenShown });

/** Only a screen about a record has something to check. */
export function whenProperty(editor: Editor, key: string, value: string | undefined): Property[] {
  const { object } = editor.data.screen;
  if (object === null) return [];
  return [
    guardProperty(editor, key, {
      place: { type: "element" },
      property: "guard",
      group: "when",
      label: t.arrange.ifRecord,
      object,
      value,
      none: t.arrange.always,
    }),
  ];
}

export function SectionGrid({ section, found }: { section: Section; found: Found }) {
  const editor = useEditor();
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
    {
      key: "name",
      label: t.arrange.name,
      group: "general",
      type: "text",
      help: t.arrange.nameHelp,
    },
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
        title={section.name || t.arrange.unnamed}
        groups={[
          { key: "general", label: t.objects.general },
          { key: "arrangement", label: t.arrange.arrangement },
          contentGroup(editor, key, inTabs ? t.widgets.tabs : t.arrange.content),
          { key: "position", label: t.arrange.position },
        ]}
        properties={properties}
        values={{
          name: section.name ?? null,
          arrangement: section.arrangement,
          width: section.width,
          within: found.within ?? "",
        }}
        errors={placed}
        onChange={(name, value) => {
          setTooDeep(false);
          if (name === "name") change({ name: String(value ?? "") });
          else if (name === "width") change({ width: value as SectionWidth });
          else if (name === "within") moveInto(editor, key, value);
          else if (inTabs && value !== "tabs") setLeaving(value as SectionArrangement);
          else rearrange(value as SectionArrangement);
        }}
        footer={
          <>
            <Others texts={others} />
            {inTabs ? (
              <Button onClick={() => editor.addTab(key)}>
                <Icon name="plus" size={18} /> {t.arrange.tab}
              </Button>
            ) : (
              <>
                <Button
                  onClick={() => editor.setPanel({ type: "form", container: key, choice: null })}
                >
                  <Icon name="plus" size={18} /> Widget
                </Button>
                {canAddSection(draft.sections, key) && (
                  <Button onClick={() => editor.addSection(key)}>
                    <Icon name="plus" size={18} /> {t.arrange.section}
                  </Button>
                )}
              </>
            )}
            <Moves of={key} />
          </>
        }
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
      footer={
        <>
          <Others texts={others} />
          {canAddSection(draft.sections, key) && (
            <Button onClick={() => editor.addSection(key)}>
              <Icon name="plus" size={18} /> {t.arrange.section}
            </Button>
          )}
          <Moves of={key} side />
        </>
      }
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

export function SuppliedGrid({ supplied, found }: { supplied: Supplied; found: Found }) {
  const editor = useEditor();
  const { key, size } = supplied;
  return (
    <Grid
      subject={key}
      kind={t.arrange.supplied}
      title={nameOf({ type: "supplied", supplied }, editor)}
      groups={[{ key: "position", label: t.arrange.position, help: t.arrange.suppliedHelp }]}
      properties={[...sizeProperty(editor, found), withinProperty(editor, key)]}
      values={{ size, within: found.within ?? "" }}
      onChange={(name, value) => {
        if (name === "within") moveInto(editor, key, value);
        else resize(editor, key, value as WidgetSize);
      }}
      footer={<Moves of={key} />}
    />
  );
}

/** What is wrong and has no property here. */
export const Others = ({ texts }: { texts: string[] }): ReactNode =>
  texts.length > 0 && (
    <p role="alert" className="error arrange-others">
      {[...new Set(texts)].join(" ")}
    </p>
  );

/** The names of what is in an element, for a question. */
export function namesInside(editor: Pick<Editor, "data" | "draft">, key: string): string[] {
  return [
    ...new Set(
      inside(editor.draft.sections, key).map((element: Element) => nameOf(element, editor)),
    ),
  ];
}

