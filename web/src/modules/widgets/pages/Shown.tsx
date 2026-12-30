import type { OwnPage } from "../../../api/types/OwnPage.ts";
import { t } from "../../../i18n/index.ts";
import { Screen } from "../Screen.tsx";

const NOTHING = {};

/** What a page shows to this person. */
export const Shown = ({ page }: { page: OwnPage }) => (
  <Screen
    screen={page.screen}
    record={null}
    supplied={NOTHING}
    empty={(placed) => (
      <p className="card">{placed ? t.pages.nothingForYou : t.pages.empty}</p>
    )}
  />
);
