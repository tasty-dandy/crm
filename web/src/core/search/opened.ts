import { useQueryClient } from "@tanstack/react-query";
import { useEffect } from "react";
import { useLocation } from "react-router";
import { request } from "../../api/client.ts";
import type { ScreenModule } from "../module.ts";
import { useTenant } from "../tenant.ts";
import { opening } from "./opening.ts";

/** Notes each record that someone opens: the search shows the last ones, on all their devices. */
export function useOpenedNoted(modules: ScreenModule[]) {
  const { path, tenant } = useTenant();
  const { pathname } = useLocation();
  const queryClient = useQueryClient();
  const { object, id } = opening(pathname.slice(path("").length), modules) ?? {};
  useEffect(() => {
    if (!object) return;
    request<void>("POST", `/search/opened/${object}/${id}`, { tenant: tenant.id }).then(
      () => queryClient.invalidateQueries({ queryKey: [tenant.id, "search"] }),
      // The page itself says when the record cannot be read.
      () => undefined,
    );
  }, [object, id, tenant.id, queryClient]);
}
