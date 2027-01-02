/** The reports of a page, and what the address says of the one that is shown. */
import type { Labels } from "../../api/types/Labels.ts";
import type { SectionView } from "../../api/types/SectionView.ts";
import type { WidgetSort } from "../../api/types/WidgetSort.ts";
import type { WidgetView } from "../../api/types/WidgetView.ts";

export interface ReportGroup {
  key: string;
  /** Name of the closest section or tab that has one. */
  labels: Labels | null;
  reports: WidgetView[];
}

/** Whatever the sections are in: here they only put the reports together. */
export function groupsOf(sections: SectionView[], around: Labels | null = null): ReportGroup[] {
  return sections.flatMap(({ key, labels, content, tabs }) => {
    const name = labels ?? around;
    const reports = content.flatMap((item) => (item.type === "widget" ? [item] : []));
    const inner = content.flatMap((item) => (item.type === "section" ? [item] : []));
    return [
      ...(reports.length > 0 ? [{ key, labels: name, reports }] : []),
      ...groupsOf(inner, name),
      ...tabs.flatMap((tab) => groupsOf(tab.sections, tab.labels)),
    ];
  });
}

/**
 * What a click on the title of a column asks for: this column, or the other direction when it is
 * already the order. As the server reads it: a « - » puts the last ones first.
 */
export const nextSort = (column: string, current: WidgetSort | null) =>
  current?.information === column && !current.descending ? `-${column}` : column;
