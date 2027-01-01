import type { WorkflowRefused } from "../../api/types/WorkflowRefused.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";

/** Why an event of the company had nothing start. It names no other record. */
export function whyText(why: WorkflowRefused): string {
  const texts = t.workflows.refused;
  switch (why.reason) {
    case "not_foreseen":
      return texts.not_foreseen(named(why.object));
    case "no_linked":
      return texts.no_linked(named(why.link));
    case "no_match":
      return texts.no_match(named(why.field));
    case "archived":
      return why.link ? texts.linkedArchived(named(why.link)) : texts.archived;
    default:
      return texts[why.reason];
  }
}
