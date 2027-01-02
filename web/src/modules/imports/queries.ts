import { keepPreviousData, useQuery, useQueryClient } from "@tanstack/react-query";
import type { ImportAlikePage } from "../../api/types/ImportAlikePage.ts";
import type { ImportAlikeRows } from "../../api/types/ImportAlikeRows.ts";
import type { ImportDetail } from "../../api/types/ImportDetail.ts";
import type { ImportFollowed } from "../../api/types/ImportFollowed.ts";
import type { ImportObject } from "../../api/types/ImportObject.ts";
import type { ImportRefusalGroup } from "../../api/types/ImportRefusalGroup.ts";
import type { ImportRefusals } from "../../api/types/ImportRefusals.ts";
import type { ImportRowPage } from "../../api/types/ImportRowPage.ts";
import type { ImportRun } from "../../api/types/ImportRun.ts";
import type { ImportRunPage } from "../../api/types/ImportRunPage.ts";
import type { Imports } from "../../api/types/Imports.ts";
import type { ImportSummary } from "../../api/types/ImportSummary.ts";
import type { ImportFileAgain } from "../../api/types/ImportFileAgain.ts";
import type { ImportTriedChange } from "../../api/types/ImportTriedChange.ts";
import type { ImportTriedRow } from "../../api/types/ImportTriedRow.ts";
import type { ImportTriedRows } from "../../api/types/ImportTriedRows.ts";
import type { ImportUndoing } from "../../api/types/ImportUndoing.ts";
import { useTenant } from "../../core/tenant.ts";
import type { Reason } from "../../i18n/words.ts";
import type { Previewed } from "./told.ts";

export const IMPORTS = "/imports";
/** Where programs send their files, and the screens too. */
export const ADDRESS = "/v1/imports";

const KEY = "imports";
const SOON = 1000;
/** Rows shown at once. */
export const PAGE = 50;

export const isUnderway = ({ state, retrying }: Pick<ImportRun, "state" | "retrying">) =>
  state === "running" || state === "undoing" || retrying;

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
    refetchInterval: ({ state: { data } }) =>
      data && (isUnderway(data) || waits(data.actions)) ? SOON : false,
  });
}

/** Another file of the same import is being read: what can be done comes back by itself. */
const waits = (actions: { off?: unknown }[]) =>
  actions.some(({ off }) => (off as Reason | null)?.reason === "import_running");

export const refusalsOf = ({ id }: Pick<ImportRun, "id">) => `${IMPORTS}/runs/${id}/refusals`;

/** A trial that is imported has others, and so does a run that is undone or tried again. */
const keyOf = ({ id, trial, state, retried_at: retried }: ImportRun) => [
  KEY, "run", id, "refusals", trial, state, retried,
];

/** Which of the refused rows are looked at. */
export interface Looked {
  /** Key of what is wrong with them. */
  group: string | null;
  search: string;
  abandoned: boolean;
  page: number;
}

export function useRefusals(run: ImportRun, { group, search, abandoned, page }: Looked) {
  const { tenant, api } = useTenant();
  const query = new URLSearchParams({ limit: String(PAGE), offset: String(page * PAGE) });
  if (group) query.set("group", group);
  if (search) query.set("search", search);
  if (abandoned) query.set("abandoned", "true");
  return useQuery({
    queryKey: [tenant.id, ...keyOf(run), "rows", query.toString()],
    queryFn: () => api<ImportRefusals>("GET", `${refusalsOf(run)}?${query}`),
    placeholderData: keepPreviousData,
  });
}

export const alikeOf = ({ id }: Pick<ImportRun, "id">) => `${IMPORTS}/runs/${id}/alike`;
const keyOfAlike = ({ id, trial, state, at, retried_at: retried }: ImportRun) => [
  KEY, "run", id, "alike", trial, state, at, retried,
];

/** The rows that look like records: those that wait for someone, or the others. */
export function useAlikeRows(
  run: ImportRun,
  { waiting, search, page }: { waiting: boolean; search: string; page: number },
) {
  const { tenant, api } = useTenant();
  const query = new URLSearchParams({
    waiting: String(waiting), limit: String(PAGE), offset: String(page * PAGE),
  });
  if (search) query.set("search", search);
  return useQuery({
    queryKey: [tenant.id, ...keyOfAlike(run), "rows", query.toString()],
    queryFn: () => api<ImportAlikeRows>("GET", `${alikeOf(run)}?${query}`),
    placeholderData: keepPreviousData,
  });
}

export function useAlikeRow(run: ImportRun, number: number) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, ...keyOfAlike(run), "row", number],
    queryFn: () => api<ImportAlikePage>("GET", `${alikeOf(run)}/rows/${number}`),
    refetchInterval: ({ state }) => (state.data && waits(state.data.actions) ? SOON : false),
  });
}

/** The same file tried again has others. */
const triedOf = ({ id, at }: ImportRun) => [KEY, "run", id, "preview", at];
/** While the file is tried, its first rows can already be looked at. */
const grows = (run: ImportRun) => ({ refetchInterval: isUnderway(run) ? 2 * SOON : false }) as const;
const previewOf = ({ id }: ImportRun) => `${IMPORTS}/runs/${id}/preview`;

/** Which of the rows that were tried are looked at. */
interface LookedTried {
  shown: Previewed;
  /** Key of a field that changes. */
  field: string | null;
  search: string;
  page: number;
}

/** What a trial would make of the records. */
export function useTriedRows(run: ImportRun, { shown, field, search, page }: LookedTried) {
  const { tenant, api } = useTenant();
  const query = new URLSearchParams({ limit: String(PAGE), offset: String(page * PAGE) });
  if (shown !== "all") query.set("state", shown);
  if (field) query.set("field", field);
  if (search) query.set("search", search);
  return useQuery({
    queryKey: [tenant.id, ...triedOf(run), "rows", run.state, query.toString()],
    queryFn: () => api<ImportTriedRows>("GET", `${previewOf(run)}?${query}`),
    placeholderData: keepPreviousData,
    ...grows(run),
  });
}

/** The fields that it would change. */
export function useTriedChanges(run: ImportRun) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, ...triedOf(run), "changes", run.state],
    queryFn: () => api<ImportTriedChange[]>("GET", `${previewOf(run)}/changes`),
    placeholderData: keepPreviousData,
    ...grows(run),
  });
}

export function useTriedRow(run: ImportRun, number: number) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, ...triedOf(run), "row", number],
    queryFn: () => api<ImportTriedRow>("GET", `${previewOf(run)}/rows/${number}`),
  });
}

/** The file of a trial, to settle its import again without sending it. */
export function useFileAgain(run: string | null) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, KEY, "file", run],
    queryFn: () => api<ImportFileAgain>("GET", `${IMPORTS}/runs/${run}/file`),
    enabled: run !== null,
    // Read when the page opens: what is being settled does not move.
    gcTime: 0,
    staleTime: Infinity,
  });
}

/** What is wrong with them, once for all those that are wrong in the same way. */
export function useRefusalGroups(run: ImportRun) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, ...keyOf(run), "groups"],
    queryFn: () => api<ImportRefusalGroup[]>("GET", `${refusalsOf(run)}/groups`),
  });
}

export function useRefusedRow(run: ImportRun, number: number) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, ...keyOf(run), "row", number],
    queryFn: () => api<ImportRowPage>("GET", `${refusalsOf(run)}/rows/${number}`),
    refetchInterval: ({ state }) => (state.data && waits(state.data.actions) ? SOON : false),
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
