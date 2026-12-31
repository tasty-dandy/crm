import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useRef } from "react";
import type { FollowedWorkflows } from "../../api/types/FollowedWorkflows.ts";
import type { Workflow } from "../../api/types/Workflow.ts";
import type { WorkflowDetail } from "../../api/types/WorkflowDetail.ts";
import type { WorkflowEvent } from "../../api/types/WorkflowEvent.ts";
import type { WorkflowPress } from "../../api/types/WorkflowPress.ts";
import type { WorkflowWithGuard } from "../../api/types/WorkflowWithGuard.ts";
import { useAction } from "../../api/useAction.ts";
import { useTenant } from "../../core/tenant.ts";
import type { RecordKind } from "../records/kind.ts";
import { useRecordChange } from "../records/queries.ts";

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

/** What can start a workflow, or have it advance. */
export function useWorkflowEvents() {
  const { tenant, api } = useTenant();
  return useQuery({
    // With the objects: it is read again when one changes.
    queryKey: [tenant.id, "schemas", "workflow events"],
    queryFn: () => api<WorkflowEvent[]>("GET", `${WORKFLOWS}/events`),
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
  change: (api: ReturnType<typeof useTenant>["api"], input: Input) => Promise<Output>,
  { onSaved, onDone }: { onSaved?: () => void; onDone?: (output: Output) => void } = {},
) {
  const { tenant, api } = useTenant();
  const queryClient = useQueryClient();
  return useAction<Output, Input>({
    mutationFn: (input) => change(api, input),
    onSuccess: () => {
      onSaved?.();
      return queryClient.invalidateQueries({ queryKey: [tenant.id, KEY] });
    },
    ...(onDone && { onDone }),
  });
}

/** How long before looking again whether an event had an effect. */
const SOON = 1_000;

/** Where a record is, read again as long as something that happened to it is not handled. */
export function useFollowed(kind: RecordKind<string>, id: string) {
  const { tenant, api } = useTenant();
  const queryClient = useQueryClient();
  const followed = useQuery({
    // Read again after each change of the record.
    queryKey: [tenant.id, kind.name, id, KEY],
    queryFn: () =>
      api<FollowedWorkflows>("GET", `${WORKFLOWS}/records/${encodeURIComponent(kind.one)}/${id}`),
    refetchInterval: ({ state }) => (state.data?.waiting ? SOON : false),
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
  return followed;
}

/** Presses a button of the step where a record is. */
export function usePress(kind: RecordKind<string>, onDone: () => void) {
  const { tenant, api } = useTenant();
  const queryClient = useQueryClient();
  const press = useRecordChange(
    kind,
    ({ id, ...press }: WorkflowPress & { id: string }) =>
      api("POST", `${WORKFLOWS}/instances/${id}/press`, press),
    onDone,
  );
  const { error } = press;
  useEffect(() => {
    // Someone else may have been faster: shows where it is now.
    if (error) void queryClient.invalidateQueries({ queryKey: [tenant.id, kind.name] });
  }, [error, queryClient, tenant.id, kind.name]);
  return press;
}
