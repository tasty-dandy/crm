import { t } from "../../../i18n/index.ts";
import type { Property } from "../../../property-grid/index.ts";
import { columnsOf, shownOf } from "../../own/columns.ts";
import { useKinds } from "../../own/queries.ts";
import { Grid } from "../../schemas/objects/Grid.tsx";
import { useSchemas } from "../../schemas/queries.ts";
import { Several } from "../Several.tsx";
import { nameOf } from "./Canvas.tsx";
import { sorted, useEditor } from "./editor.ts";
import { choices, Moves, moveInto, Others, withinProperty } from "./grids.tsx";
import { edit, type Found, type Listing } from "./sections.ts";

/** The list of a type of record: its columns on this page, and its place. */
export function ListedGrid({ list, found }: { list: Listing; found: Found }) {
  const editor = useEditor();
  const kinds = useKinds().data;
  const schemas = useSchemas().data;
  const { key, columns } = list;
  const kind = kinds?.find(({ name }) => name === list.object);
  const all = kind && schemas ? columnsOf(kind, schemas) : null;
  const choose = (next: string[] | undefined) => {
    const sections = edit(editor.draft.sections, key, (element) => {
      if (element.type !== "list") return;
      if (next) element.list.columns = next;
      else delete element.list.columns;
    });
    editor.setDraft({ ...editor.draft, sections });
  };
  const usual = all ? shownOf(all, undefined) : [];
  const chosen: Property[] = columns
    ? [
        {
          key: "columns",
          label: t.pages.afterName,
          group: "columns",
          type: "custom",
          render: (control) => (
            <Several
              control={control}
              list={columns}
              codeOf={(one) => one}
              nameOf={(one) => all?.find((column) => column.key === one)?.label ?? one}
              add={t.pages.addColumn}
              offered={usual.map(({ key: value, label }) => ({ value, label }))}
              onAdd={(one) => choose([...columns, one])}
              onChange={choose}
            />
          ),
        },
      ]
    : [];
  const properties: Property[] = [
    ...(all
      ? [
          {
            key: "which",
            label: t.pages.whichColumns,
            group: "columns",
            type: "choice" as const,
            required: true,
            choices: choices(t.pages.columnChoices),
          },
          ...chosen,
        ]
      : []),
    withinProperty(editor, key),
  ];
  const { placed, others } = sorted(editor.errors, properties);
  return (
    <Grid
      subject={key}
      kind={t.pages.list}
      title={nameOf({ type: "list", list }, editor)}
      groups={[
        ...(all ? [{ key: "columns", label: t.pages.columns, help: t.pages.columnsHelp }] : []),
        { key: "position", label: t.arrange.position, help: t.pages.listHelp },
      ]}
      properties={properties}
      values={{ which: columns ? "chosen" : "all", within: found.within ?? "" }}
      errors={placed}
      onChange={(name, value) => {
        if (name === "within") moveInto(editor, key, value);
        // From what is shown already: it is shorter to take some away.
        else choose(value === "chosen" ? usual.map((column) => column.key) : undefined);
      }}
      footer={
        <>
          <Others texts={others} />
          <Moves of={key} />
        </>
      }
    />
  );
}
