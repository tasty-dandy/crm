import {
  keepPreviousData,
  queryOptions,
  useInfiniteQuery,
  useQuery,
  useQueryClient,
} from "@tanstack/react-query";
import type { Event } from "../../api/types/Event.ts";
import { useAction } from "../../api/useAction.ts";
import { useTenant } from "../../core/tenant.ts";
import type { LinkNames } from "../schemas/linkNames.ts";
import { LINKS } from "../schemas/queries.ts";
import { type AnyRecord, apiOf, type RecordKind } from "./kind.ts";

type Kind = RecordKind<string>;

/** What the widgets show depends on any record: they are read again after each change. */
export const WIDGETS = "widgets";

/** `query` holds the filters and the page, as sent to the server. */
export function useRecords<Page>(kind: Kind, query: string, enabled = true) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, kind.name, "list", query],
    queryFn: () => api<Page>("GET", `${apiOf(kind)}?${query}`),
    placeholderData: keepPreviousData,
    enabled,
  });
}

type Access = Pick<ReturnType<typeof useTenant>, "tenant" | "api">;

export function recordQuery<Detail>(
  kind: Kind,
  id: string,
  at: string | null,
  { tenant, api }: Access,
) {
  const query = at ? `?${new URLSearchParams({ at })}` : "";
  return queryOptions({
    queryKey: [tenant.id, kind.name, id, "at", at],
    queryFn: () => api<Detail>("GET", `${apiOf(kind)}/${id}${query}`),
  });
}

/** A record as it is, or as it was at some time. */
/** Without an id, nothing is read. */
export function useRecord<Detail extends AnyRecord>(
  kind: Kind,
  id: string,
  at: string | null = null,
) {
  return useQuery({ ...recordQuery<Detail>(kind, id, at, useTenant()), enabled: id !== "" });
}

const HISTORY_PAGE = 20;

export function useHistory(kind: Kind, id: string) {
  const { tenant, api } = useTenant();
  return useInfiniteQuery({
    queryKey: [tenant.id, kind.name, id, "history"],
    queryFn: ({ pageParam }) => {
      const query = new URLSearchParams({ limit: String(HISTORY_PAGE) });
      if (pageParam !== null) query.set("before", String(pageParam));
      return api<Event[]>("GET", `${apiOf(kind)}/${id}/history?${query}`);
    },
    initialPageParam: null as number | null,
    getNextPageParam: (page) => (page.length === HISTORY_PAGE ? page.at(-1)!.id : null),
  });
}

/**
 * A change of a record, after which everything about its type is read again.
 * `onSaved` does not wait for that: leaving no longer loses anything.
 */
export function useRecordChange<Input, Output>(
  kind: Pick<Kind, "name">,
  change: (input: Input) => Promise<Output>,
  onDone?: (output: Output) => void,
  onSaved?: () => void,
) {
  const { tenant } = useTenant();
  const queryClient = useQueryClient();
  return useAction({
    mutationFn: change,
    onSuccess: () => {
      onSaved?.();
      void queryClient.invalidateQueries({ queryKey: [tenant.id, WIDGETS] });
      // Its name may have changed where others lead to it.
      queryClient.getQueryData<LinkNames>([tenant.id, LINKS])?.expire();
      return queryClient.invalidateQueries({ queryKey: [tenant.id, kind.name] });
    },
    onDone,
  });
}

/** Saves the fields of a record, on top of the version that was read. */
export function useSave<Input>(
  kind: Kind,
  id: string,
  onDone?: () => void,
  onSaved?: () => void,
) {
  const { api } = useTenant();
  return useRecordChange(
    kind,
    ({ version, input }: { version: number; input: Input }) =>
      api("PUT", `${apiOf(kind)}/${id}`, { version, [kind.made?.body ?? kind.one]: input }),
    onDone,
    onSaved,
  );
}

export function useArchive(kind: Kind, id: string) {
  const { api } = useTenant();
  return useRecordChange(kind, (archived: boolean) =>
    api("POST", `${apiOf(kind)}/${id}/${archived ? "archive" : "restore"}`),
  );
}
