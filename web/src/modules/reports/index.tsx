import type { ScreenModule } from "../../core/module.ts";
import { t } from "../../i18n/index.ts";
import { REPORTS_PATH } from "../widgets/address.ts";
import { ReportsPage } from "./ReportsPage.tsx";

/** The tables that an administrator placed on the page of the reports. */
export const reports: ScreenModule = {
  // Without a name: no page of the tenant goes under it, nor after it.
  menu: () => [{ path: REPORTS_PATH, label: t.reports.title, icon: "table", color: "teal" }],
  routes: [{ path: REPORTS_PATH, element: <ReportsPage /> }],
};
