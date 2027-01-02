import { keepPreviousData, useInfiniteQuery, useQueries, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useRef } from "react";
import type { TeamSharing } from "../../api/types/TeamSharing.ts";
import type { TeamTurn } from "../../api/types/TeamTurn.ts";
import type { Counted } from "./actions.ts";
import type { Action } from "../../api/types/Action.ts";
import type { AutomationRuns } from "../../api/types/AutomationRuns.ts";
import type { FollowedWorkflows } from "../../api/types/FollowedWorkflows.ts";
import type { ScreenAction } from "../../api/types/ScreenAction.ts";
import type { ServiceField } from "../../api/types/ServiceField.ts";
import type { Workflow } from "../../api/types/Workflow.ts";
import type { WorkflowDeed } from "../../api/types/WorkflowDeed.ts";
import type { WorkflowDetail } from "../../api/types/WorkflowDetail.ts";
import type { WorkflowEvent } from "../../api/types/WorkflowEvent.ts";
import type { WorkflowFollowers } from "../../api/types/WorkflowFollowers.ts";
import type { WorkflowForce } from "../../api/types/WorkflowForce.ts";
import type { WorkflowMove } from "../../api/types/WorkflowMove.ts";
import type { WorkflowMoveChoices } from "../../api/types/WorkflowMoveChoices.ts";
import type { WorkflowPress } from "../../api/types/WorkflowPress.ts";
import type { WorkflowRelation } from "../../api/types/WorkflowRelation.ts";
import type { WorkflowSingle } from "../../api/types/WorkflowSingle.ts";
import type { WorkflowVersion } from "../../api/types/WorkflowVersion.ts";
import type { WorkflowWithGuard } from "../../api/types/WorkflowWithGuard.ts";
import { useAction } from "../../api/useAction.ts";
import { useTenant } from "../../core/tenant.ts";
import type { RecordKind } from "../records/kind.ts";
import { useRecordChange } from "../records/queries.ts";
import { SERVICES } from "../services/queries.ts";

const KEY = "workflows";
export const WORKFLOWS = "/workflows";
export const addressOf = ({ module, key }: Pick<Workflow, "module" | "key">) =>
  `${WORKFLOWS}/${module}/${key}`;

/** Those of all the modules, with the records that follow them. */
export function useWorkflows(enabled = true) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, KEY],
    queryFn: () => api<WorkflowDetail[]>("GET", WORKFLOWS),
    enabled,
    // Records advance without any change of the settings.
    staleTime: 0,
  });
}

/** What can be done with each of them. */
export function useWorkflowActions() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, KEY, "actions"],
    queryFn: () => api<Action<WorkflowDeed>[]>("GET", `${WORKFLOWS}/actions`),
    // Someone else may have started to change the settings.
    staleTime: 0,
  });
}

/** What can start a workflow, or have it advance. */
export function useWorkflowEvents() {
  const { tenant, api } = useTenant();
  return useQuery({
    // With the objects: it is read again when one changes.
    queryKey: [tenant.id, "schemas", "workflow events"],
    queryFn: () => api<WorkflowEvent[]>("GET", `${WORKFLOWS}/events`),
  });
}

/** The single records that those of a type lead to. */
export function useRelations(object: string, enabled: boolean) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "schemas", "workflow relations", object],
    queryFn: () =>
      api<WorkflowRelation[]>("GET", `${WORKFLOWS}/relations/${encodeURIComponent(object)}`),
    enabled,
  });
}

/** What an action can be given of the person who makes the passage. */
export function usePersonFields() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "schemas", "workflow person"],
    queryFn: () => api<ServiceField[]>("GET", `${WORKFLOWS}/person`),
  });
}

/** Who of a team would receive the next record, as these settings are now. */
export function useTurns({ team, way, guard, most }: TeamSharing, { object, field }: Counted) {
  const { tenant, api } = useTenant();
  const query = new URLSearchParams({
    object,
    field,
    way,
    ...(guard && { guard }),
    ...(most && { most: String(most) }),
  });
  return useQuery({
    queryKey: [tenant.id, "schemas", "workflow turns", team, query.toString()],
    queryFn: () => api<TeamTurn[]>("GET", `${WORKFLOWS}/turns/${team}?${query}`),
    // It moves each time that a record arrives.
    staleTime: 0,
    placeholderData: keepPreviousData,
  });
}

/** What no two records of a type can have the same of. */
export function useSingles(object: string, enabled: boolean) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "schemas", "workflow singles", object],
    queryFn: () =>
      api<WorkflowSingle[]>("GET", `${WORKFLOWS}/single/${encodeURIComponent(object)}`),
    enabled,
  });
}

/** What a service has to be given, in each of these contexts. */
export function useServiceFields(
  service: string,
  contexts: Record<string, string>[],
  enabled = true,
  /** Where the services are read. */
  offers = `${SERVICES}/offers`,
) {
  const { tenant, api } = useTenant();
  return useQueries({
    queries: contexts.map((context) => {
      const query = new URLSearchParams(context).toString();
      return {
        // With the objects: they are read again when a field changes.
        queryKey: [tenant.id, "schemas", "service fields", offers, service, query],
        queryFn: () =>
          api<ServiceField[]>(
            "GET",
            `${offers}/${encodeURIComponent(service)}/fields?${query}`,
          ),
        enabled,
      };
    }),
  });
}

/** The workflows whose records in progress look at a guard now. */
export function useWorkflowsWithGuard(guard: string) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, KEY, "guard", guard],
    queryFn: () =>
      api<WorkflowWithGuard[]>("GET", `${WORKFLOWS}/with_guard/${encodeURIComponent(guard)}`),
    staleTime: 0,
  });
}

/** A change of the workflows, after which they are read again. */
export function useWorkflowChange<Input, Output = unknown>(
  change: (
    tenant: Pick<ReturnType<typeof useTenant>, "api" | "perform">,
    input: Input,
  ) => Promise<Output>,
  { onSaved, onDone }: { onSaved?: () => void; onDone?: (output: Output) => void } = {},
) {
  const { tenant, api, perform } = useTenant();
  const queryClient = useQueryClient();
  return useAction<Output, Input>({
    mutationFn: (input) => change({ api, perform }, input),
    onSuccess: () => {
      onSaved?.();
      return queryClient.invalidateQueries({ queryKey: [tenant.id, KEY] });
    },
    ...(onDone && { onDone }),
  });
}

/** How long before looking again whether an event had an effect. */
const SOON = 1_000;

/** The same for the records that a step waits for: someone else may be finishing them. */
const LATER = 5_000;

/** Something may change by itself there: how long before looking again. */
function lookAgain({ waiting, workflows, calls }: FollowedWorkflows): number | false {
  if (waiting || calls.some(({ soon }) => soon)) return SOON;
  const awaits = workflows.some(({ ended_at, records }) => ended_at === null && records.length > 0);
  return awaits || calls.some(({ next_attempt_at }) => next_attempt_at !== null) ? LATER : false;
}

/**
 * Where a record is, read again as long as something that happened to it is not handled, as
 * it waits for other records, or as a service has to be called.
 */
export function useFollowed(kind: RecordKind<string>, id: string) {
  const { tenant, api } = useTenant();
  const queryClient = useQueryClient();
  const followed = useQuery({
    // Read again after each change of the record.
    queryKey: [tenant.id, kind.name, id, KEY],
    queryFn: () =>
      api<FollowedWorkflows>("GET", `${WORKFLOWS}/records/${encodeURIComponent(kind.one)}/${id}`),
    refetchInterval: ({ state: { data } }) => (data ? lookAgain(data) : false),
  });
  const waited = useRef(false);
  const waiting = followed.data?.waiting ?? false;
  useEffect(() => {
    if (waited.current && !waiting) {
      // What was handled is told there.
      void queryClient.invalidateQueries({ queryKey: [tenant.id, kind.name, id, "history"] });
    }
    waited.current = waiting;
  }, [waiting, queryClient, tenant.id, kind.name, id]);
  const steps = followed.data?.workflows.map((one) => `${one.id} ${one.step} ${one.entered_at}`);
  const place = steps?.join();
  const before = useRef(place);
  useEffect(() => {
    if (before.current !== undefined && before.current !== place) {
      // It advanced by itself: the actions of the step may have changed the record.
      void queryClient.invalidateQueries({ queryKey: [tenant.id, kind.name, id] });
    }
    before.current = place;
  }, [place, queryClient, tenant.id, kind.name, id]);
  // How each call went is told in the history.
  const calls = followed.data?.calls.map((one) => `${one.id} ${one.failed_at}`).join();
  const called = useRef(calls);
  useEffect(() => {
    if (called.current !== undefined && called.current !== calls) {
      void queryClient.invalidateQueries({ queryKey: [tenant.id, kind.name, id, "history"] });
    }
    called.current = calls;
  }, [calls, queryClient, tenant.id, kind.name, id]);
  return followed;
}

/** Whether something goes on by itself there soon. A wait may last for days. */
const goesOn = ({ waiting, runs }: AutomationRuns) =>
  waiting ||
  runs.some(({ passages }) => passages.some(({ outcome, due_at }) => outcome === null && !due_at));

/**
 * What the automations do and did on a record, read again as long as one goes on. `ended`: how
 * many of those that are over, a few of them if it is 0.
 */
export function useRuns(kind: RecordKind<string>, id: string, ended: number) {
  const { tenant, api } = useTenant();
  const queryClient = useQueryClient();
  const runs = useQuery({
    // Read again after each change of the record.
    queryKey: [tenant.id, kind.name, id, KEY, "runs", ended],
    queryFn: () =>
      api<AutomationRuns>(
        "GET",
        `${WORKFLOWS}/automation-runs/${encodeURIComponent(kind.one)}/${id}?ended=${ended}`,
      ),
    placeholderData: keepPreviousData,
    refetchInterval: ({ state: { data } }) => {
      if (!data) return false;
      if (goesOn(data)) return SOON;
      return data.runs.some(({ outcome }) => outcome === null) ? LATER : false;
    },
  });
  const done = runs.data?.runs
    .slice(0, ended || undefined)
    .map(({ id: run, outcome, passages }) => {
      const over = passages.filter((passage) => passage.outcome !== null);
      return `${run} ${outcome} ${over.length}`;
    })
    .join();
  const before = useRef({ done, ended });
  useEffect(() => {
    const { done: known, ended: asked } = before.current;
    if (done === undefined) return;
    if (known !== undefined && known !== done && asked === ended) {
      // A box may have changed the record, and its history tells how it ended.
      void queryClient.invalidateQueries({ queryKey: [tenant.id, kind.name, id] });
    }
    before.current = { done, ended };
  }, [done, ended, queryClient, tenant.id, kind.name, id]);
  return runs;
}

/** What an event could not have a record do, once it is corrected. */
export function useRetry(kind: RecordKind<string>) {
  const { perform } = useTenant();
  return useRecordChange(kind, ({ retry, id }: { retry: ScreenAction; id: string }) =>
    perform(retry, "POST", `${WORKFLOWS}/failures/${id}/retry`),
  );
}

/** Has a service that did not answer called again now. */
export function useCallAgain(kind: RecordKind<string>) {
  const { perform } = useTenant();
  return useRecordChange(kind, ({ again, id }: { again: ScreenAction; id: string }) =>
    perform(again, "POST", `${WORKFLOWS}/calls/${id}/retry`),
  );
}

/** Presses a button of the step where a record is. */
export const usePress = (kind: RecordKind<string>, onDone: () => void) =>
  useStep<WorkflowPress>(kind, "press", onDone);

/** Has a record go on although the condition is not met. */
export const useForce = (kind: RecordKind<string>, onDone: () => void) =>
  useStep<WorkflowForce>(kind, "force", onDone);

/** Has a record follow the version of today. */
export const useMove = (kind: RecordKind<string>, onDone: () => void) =>
  useStep<WorkflowMove>(kind, "move", onDone);

/** What someone does about the step where a record is. */
function useStep<Input extends object>(kind: RecordKind<string>, how: string, onDone: () => void) {
  const { tenant, perform } = useTenant();
  const queryClient = useQueryClient();
  const change = useRecordChange(
    kind,
    ({ action, id, input }: { action: ScreenAction; id: string; input: Input }) =>
      perform(action, "POST", `${WORKFLOWS}/instances/${id}/${how}`, input),
    onDone,
  );
  const { error } = change;
  useEffect(() => {
    // Someone else may have been faster: shows where it is now.
    if (!error) return;
    void queryClient.invalidateQueries({ queryKey: [tenant.id, kind.name] });
    void queryClient.invalidateQueries({ queryKey: [tenant.id, KEY, "move"] });
  }, [error, queryClient, tenant.id, kind.name]);
  return change;
}

/** Where a record can go in the version of today, as it is when asked. */
export function useMoveChoices(id: string) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, KEY, "move", id],
    queryFn: () => api<WorkflowMoveChoices>("GET", `${WORKFLOWS}/instances/${id}/move`),
    gcTime: 0,
    refetchOnWindowFocus: false,
  });
}

/** The versions of a workflow that records follow now, by its `id`. */
export function useVersions(id: string) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, KEY, "versions", id],
    queryFn: () => api<WorkflowVersion[]>("GET", `${WORKFLOWS}/versions/of/${id}`),
    staleTime: 0,
  });
}

/** The records that follow a version, a page after the other. */
export function useFollowers(version: string) {
  const { tenant, api } = useTenant();
  return useInfiniteQuery({
    queryKey: [tenant.id, KEY, "followers", version],
    queryFn: ({ pageParam }) =>
      api<WorkflowFollowers>(
        "GET",
        `${WORKFLOWS}/versions/${version}/records${pageParam && `?after=${pageParam}`}`,
      ),
    initialPageParam: "",
    getNextPageParam: ({ next }) => next,
    staleTime: 0,
  });
}
