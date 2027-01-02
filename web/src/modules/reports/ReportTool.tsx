import { useMutation, useQuery } from "@tanstack/react-query";
import type { ReportTool as Told } from "../../api/types/ReportTool.ts";
import type { ReportToolEntry } from "../../api/types/ReportToolEntry.ts";
import type { ReportToolInput } from "../../api/types/ReportToolInput.ts";
import { useTenant } from "../../core/tenant.ts";
import { culture, languageOf } from "../../i18n/index.ts";
import { ownName } from "../../i18n/names.ts";
import { Button, ErrorNote } from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";

/** Opens Superset in another tab, for who may make reports there. */
export function ReportTool() {
  const { tenant, api, perform } = useTenant();
  const told = useQuery({
    queryKey: [tenant.id, "report-tool"],
    queryFn: () => api<Told>("GET", "/report-tool"),
  });
  const open = useMutation({
    mutationFn: async (action: NonNullable<Told["open"]>) => {
      // Before the answer: a browser only lets a click open a tab.
      const page = window.open("about:blank", "_blank");
      if (page) page.opener = null;
      try {
        const input: ReportToolInput = { tenant_id: tenant.id, language: languageOf(culture) };
        const { url } = await perform<ReportToolEntry>(action, "POST", "/auth/report-tool", input);
        (page ?? window).location.assign(url);
      } catch (error) {
        page?.close();
        throw error;
      }
    },
  });
  const action = told.data?.open;
  if (!action) return null;
  return (
    <>
      <Button busy={open.isPending} onClick={() => open.mutate(action)}>
        <Icon name="external" /> {ownName(action.names)}
      </Button>
      <ErrorNote error={open.error} />
    </>
  );
}
