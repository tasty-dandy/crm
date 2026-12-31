import type { OwnPage } from "../../../api/types/OwnPage.ts";
import { t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";
import { Screen } from "../Screen.tsx";

const NOTHING = {};

/** What a page shows to this person. */
export const Shown = ({ page }: { page: OwnPage }) => (
  <Screen
    screen={page.screen}
    record={null}
    name={named(page.labels)}
    supplied={NOTHING}
    empty={(placed) => (
      <p className="card">{placed ? t.pages.nothingForYou : t.pages.empty}</p>
    )}
  />
);
