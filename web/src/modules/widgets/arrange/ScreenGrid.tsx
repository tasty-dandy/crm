/** The settings of the page of a record: what it is, who sees it, and who arranged it. */
import { type ReactNode, useContext } from "react";
import { Modules } from "../../../core/module.ts";
import { t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";
import { capital } from "../../../i18n/words.ts";
import type { Group, Property } from "../../../property-grid/index.ts";
import { moment } from "../../../ui/format.ts";
import { Grid } from "../../schemas/objects/Grid.tsx";
import { READ_ONLY } from "../../schemas/objects/ListGrid.tsx";
import type { Lock } from "../../schemas/objects/ModuleGrid.tsx";
import { REPORTS } from "../address.ts";
import { homeOf, objectOf, textsOf } from "./editor.ts";
import type { Arrangement } from "./queries.ts";

/** What to say of the page of a record, in the words of its module if it has some. */
export function usePageTexts({ screen, objects }: Pick<Arrangement, "screen" | "objects">) {
  const modules = useContext(Modules);
  const { object } = screen;
  if (screen.key === REPORTS) return { from: "", seenBy: t.reports.seenBy, createFirst: "" };
  const look = modules.map(({ objects: looks }) => looks?.[object ?? ""]).find(Boolean);
  const known = object === null ? undefined : objectOf({ objects }, { object });
  return (
    look?.page?.() ?? {
      from: known ? capital(named(known.one)) : "",
      seenBy: known ? t.arrange.seenByRoles(named(known.names)) : "",
      createFirst: t.arrange.createFirst,
    }
  );
}

export function ScreenGrid({
  data,
  lock,
  more = [],
  footer,
}: {
  data: Arrangement;
  /** Why nothing can be changed. */
  lock?: Lock;
  /** What else can be done with it. */
  more?: Group[];
  footer?: ReactNode;
}) {
  const { screen, layout, modules } = data;
  const texts = usePageTexts(data);
  const words = textsOf(data);
  // That of an object that the company made.
  const home = homeOf(data);
  const module = modules.find(({ key }) => key === home);
  const { changed, version } = layout;
  const facts: [group: string, key: string, label: string, value: string | null][] = [
    ["general", "from", t.arrange.startsFrom, texts.from || null],
    ["general", "supplied", t.arrange.suppliedBy, home === null ? t.arrange.byCrm : null],
    ["layout", "by", t.arrange.changedByLabel, changed?.by ?? null],
    ["layout", "at", t.arrange.changedAt, changed && moment(changed.at)],
  ];
  const known = facts.filter(([, , , value]) => value !== null);
  const properties = known.map(
    ([group, key, label]): Property => ({ ...READ_ONLY, group, key, label, multiline: true }),
  );
  return (
    <Grid
      subject={lock ? "screen locked" : "screen"}
      kind={module ? t.pages.of(named(module.labels)) : t.arrange.ofBase}
      title={named(screen.names)}
      lock={lock?.why}
      {...(home !== null && { about: t.building.screenOfModule })}
      groups={[
        { key: "general", label: t.objects.general, ...(!lock && { help: t.arrange.pick }) },
        ...more,
        {
          key: "seen",
          label: t.pages.seenBy,
          help: `${texts.seenBy} ${t.arrange.sameForAll}`.trim(),
        },
        {
          key: "layout",
          label: t.arrange.layout,
          ...(version === null
            ? { help: words.asItCame }
            : !changed && { help: words.noLongerAsItCame }),
        },
      ]}
      properties={properties}
      values={Object.fromEntries(known.map(([, key, , value]) => [key, value]))}
      footer={lock ? lock.action : footer}
    />
  );
}
