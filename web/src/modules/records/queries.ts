import {
  keepPreviousData,
  queryOptions,
  useInfiniteQuery,
  useQuery,
  useQueryClient,
} from "@tanstack/react-query";
import { useState } from "react";
import { ApiError, isRefused } from "../../api/error.ts";
import type { Event } from "../../api/types/Event.ts";
import type { RecordSources } from "../../api/types/RecordSources.ts";
import type { ScreenAction } from "../../api/types/ScreenAction.ts";
import { useAction } from "../../api/useAction.ts";
import { useTenant } from "../../core/tenant.ts";
import type { LinkNames } from "../schemas/linkNames.ts";
import { APPROVALS, FILE, LINKS } from "../schemas/queries.ts";
import { actionOf, useRecordActions } from "./actions.tsx";
import { type AnyRecord, apiOf, type RecordKind, targetOf } from "./kind.ts";

type Kind = RecordKind<string>;

/** What the widgets show depends on any record: they are read again after each change. */
export const WIDGETS = "widgets";

/** Who leaves soon: any change of a record has it stay. */
export const RETENTION = "retention";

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
  kind: Pick<Kind, "name" | "made">,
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

/** `sources`: with that of the records that it comes from. */
export function useHistory(kind: Kind, id: string, sources = false) {
  const { tenant, api } = useTenant();
  return useInfiniteQuery({
    queryKey: [tenant.id, kind.name, id, "history", sources],
    queryFn: ({ pageParam }) => {
      const query = new URLSearchParams({ limit: String(HISTORY_PAGE) });
      if (sources) query.set("sources", "true");
      if (pageParam !== null) query.set("before", String(pageParam));
      return api<Event[]>("GET", `${apiOf(kind)}/${id}/history?${query}`);
    },
    initialPageParam: null as number | null,
    getNextPageParam: (page) => (page.length === HISTORY_PAGE ? page.at(-1)!.id : null),
  });
}

/** The records that one comes from and tells the history of, and those that came from it. */
export function useSources(kind: RecordKind<string>, id: string) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, kind.name, id, "sources"],
    queryFn: () => api<RecordSources>("GET", `/schemas/sources/${targetOf(kind)}/${id}`),
  });
}

/** Whether the fields are not those of the form any more: the settings changed meanwhile. */
const hasOtherFields = (error: unknown) =>
  isRefused(error, "unknown_property") ||
  (isRefused(error, "required") &&
    /^(extended|specializations)\./.test((error as ApiError).field ?? ""));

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
      void queryClient.invalidateQueries({ queryKey: [tenant.id, APPROVALS] });
      void queryClient.invalidateQueries({ queryKey: [tenant.id, RETENTION] });
      // Its name may have changed where others lead to it.
      for (const key of [[LINKS], [LINKS, FILE]]) {
        queryClient.getQueryData<LinkNames>([tenant.id, ...key])?.expire();
      }
      return queryClient.invalidateQueries({ queryKey: [tenant.id, kind.name] });
    },
    onError: (error) => {
      if (hasOtherFields(error)) {
        void queryClient.invalidateQueries({ queryKey: [tenant.id, "schemas"] });
      }
    },
    onDone,
  });
}

const given = <Input,>(input: Input | (() => Promise<Input>)) =>
  typeof input === "function" ? (input as () => Promise<Input>)() : input;

/**
 * Saves the fields of a record, on top of the version that was read. `as`: the button that
 * does it, when it is not « Edit ».
 */
export function useSave<Input>(
  kind: Kind,
  id: string,
  onDone?: () => void,
  onSaved?: () => void,
) {
  const { perform } = useTenant();
  const now = actionOf(useRecordActions(kind, id).data, "edit");
  // Once someone else has archived it, what this person typed can still be merged.
  const [edit, setEdit] = useState(now);
  if (now && now !== edit) setEdit(now);
  return useRecordChange(
    kind,
    async ({
      version,
      input,
      as = edit,
    }: {
      version: number;
      /** Or what makes it, when something must be asked first. */
      input: Input | (() => Promise<Input>);
      as?: ScreenAction;
    }) => {
      if (!as) throw new ApiError(409, "conflict", null, { reason: "record_changed" });
      const body = { version, [kind.made?.body ?? kind.one]: await given(input) };
      return perform(as, "PUT", `${apiOf(kind)}/${id}`, body);
    },
    onDone,
    onSaved,
  );
}

/** « Archive » or « Restore ». */
export function useArchive(kind: Kind, id: string) {
  const { perform } = useTenant();
  return useRecordChange(kind, (action: ScreenAction) =>
    perform(action, "POST", `${apiOf(kind)}/${id}/${action.key}`),
  );
}
