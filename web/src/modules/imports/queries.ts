import { useQuery, useQueryClient } from "@tanstack/react-query";
import type { ImportDetail } from "../../api/types/ImportDetail.ts";
import type { ImportFollowed } from "../../api/types/ImportFollowed.ts";
import type { ImportObject } from "../../api/types/ImportObject.ts";
import type { ImportRefusals } from "../../api/types/ImportRefusals.ts";
import type { ImportRun } from "../../api/types/ImportRun.ts";
import type { ImportRunPage } from "../../api/types/ImportRunPage.ts";
import type { Imports } from "../../api/types/Imports.ts";
import type { ImportSummary } from "../../api/types/ImportSummary.ts";
import type { ImportUndoing } from "../../api/types/ImportUndoing.ts";
import { useTenant } from "../../core/tenant.ts";

export const IMPORTS = "/imports";
/** Where programs send their files, and the screens too. */
export const ADDRESS = "/v1/imports";

const KEY = "imports";
const SOON = 1000;
/** Rows shown at once. */
export const PAGE = 50;

export const isUnderway = ({ state }: Pick<ImportRun, "state">) =>
  state === "running" || state === "undoing";

export function useImports() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, KEY, "list"],
    queryFn: () => api<Imports>("GET", IMPORTS),
    refetchInterval: ({ state }) =>
      state.data?.imports.some(({ last }) => last && isUnderway(last)) ? SOON : false,
  });
}

export function useImport(id: string) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, KEY, "one", id],
    queryFn: () => api<ImportDetail>("GET", `${IMPORTS}/${id}`),
    refetchInterval: ({ state }) => (state.data?.runs.some(isUnderway) ? SOON : false),
  });
}

/** Those that the person can fill. */
export function useImportObjects() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, KEY, "objects"],
    queryFn: () => api<ImportObject[]>("GET", `${IMPORTS}/objects`),
  });
}

export function useRun(id: string) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, KEY, "run", id],
    queryFn: () => api<ImportRunPage>("GET", `${IMPORTS}/runs/${id}`),
    refetchInterval: ({ state }) => (state.data && isUnderway(state.data) ? SOON : false),
  });
}

/** `state`: a trial that is imported has others. */
export function useRefusals({ id, trial, state }: ImportRun, page: number) {
  const { tenant, api } = useTenant();
  const query = new URLSearchParams({ limit: String(PAGE), offset: String(page * PAGE) });
  return useQuery({
    queryKey: [tenant.id, KEY, "run", id, "refusals", trial, state, page],
    queryFn: () => api<ImportRefusals>("GET", `${IMPORTS}/runs/${id}/refusals?${query}`),
  });
}

export function useUndoing(id: string) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, KEY, "run", id, "undoing"],
    queryFn: () => api<ImportUndoing>("GET", `${IMPORTS}/runs/${id}/undo`),
    gcTime: 0,
  });
}

/** After any change, all that shows imports is read again. */
export function useRefreshImports() {
  const { tenant } = useTenant();
  const client = useQueryClient();
  return () => client.invalidateQueries({ queryKey: [tenant.id, KEY] });
}

/** Tries a file: nothing is saved. Gives what to follow it with. */
export function useTrial() {
  const { perform } = useTenant();
  return (one: Pick<ImportSummary, "key" | "actions">, file: File) => {
    const query = new URLSearchParams({ trial: "true", file: file.name });
    const run = one.actions.find(({ key }) => key === "run")!;
    return perform<ImportFollowed>(run, "POST", `${ADDRESS}/${one.key}?${query}`, file);
  };
}
