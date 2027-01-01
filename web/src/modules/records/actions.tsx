/** The buttons of the records, as the server tells them: see « Boutons et actions » in the README. */
import { useQuery } from "@tanstack/react-query";
import type { ReactNode } from "react";
import type { NewRecord } from "../../api/types/NewRecord.ts";
import type { ScreenAction } from "../../api/types/ScreenAction.ts";
import { useTenant } from "../../core/tenant.ts";
import { LoadFailure, Loading } from "../../ui/controls.tsx";
import type { RecordKind } from "./kind.ts";

type Kind = Pick<RecordKind<string>, "name" | "one">;

const viewOf = ({ one }: Kind) => `/views/${encodeURIComponent(one)}`;

/** Read again with the records of their type, and as soon as the access of the person changes. */
function useActions(kind: Kind, id: string | null) {
  const { tenant, api } = useTenant();
  const { permissions, records_locked, updating } = tenant;
  const place = id === null ? "" : `/records/${id}`;
  return useQuery({
    queryKey: [tenant.id, kind.name, id, "actions", { permissions, records_locked, updating }],
    queryFn: () => api<ScreenAction[]>("GET", `${viewOf(kind)}${place}/actions`),
    placeholderData: (before, query) => (query?.queryKey[2] === id ? before : undefined),
  });
}

/** What can be done from the list of these records. */
export const useListActions = (kind: Kind) => useActions(kind, null);

/** What can be done from the page of this one. */
export const useRecordActions = (kind: Kind, id: string) => useActions(kind, id);

export const actionOf = (actions: ScreenAction[] | undefined, key: string) =>
  actions?.find((action) => action.key === key);

/** What can be done with what a record has several of: its addresses, its links… */
export interface RowActions {
  add: ScreenAction | undefined;
  /** These two only once there is something to change or to remove. */
  edit: ScreenAction | undefined;
  remove: ScreenAction | undefined;
}

/** `row`: what one of them is called, on the server. */
export function useRowActions(kind: Kind, id: string, row: string): RowActions {
  const { data } = useRecordActions(kind, id);
  return {
    add: actionOf(data, `add_${row}`),
    edit: actionOf(data, `edit_${row}`),
    remove: actionOf(data, `remove_${row}`),
  };
}

/** What a form that makes a record starts with. */
export interface New {
  create: ScreenAction;
  /** Of one of its fields, before any preset. */
  usual: (key: string) => string;
}

/** Reads what the form needs before it opens: nothing changes under someone who types. */
export function WithNew({ kind, children }: { kind: Kind; children: (made: New) => ReactNode }) {
  const { tenant, api } = useTenant();
  const actions = useListActions(kind);
  const start = useQuery({
    queryKey: [tenant.id, kind.name, null, "new"],
    queryFn: () => api<NewRecord>("GET", `${viewOf(kind)}/actions/create`),
  });
  const create = actionOf(actions.data, "create");
  const error = actions.error ?? start.error;
  if (create && start.data) {
    const { usual } = start.data;
    return children({
      create,
      usual: (key) => {
        const value = usual[key];
        return typeof value === "string" ? value : "";
      },
    });
  }
  if (!error) return <Loading />;
  return (
    <LoadFailure
      error={error}
      retry={() => {
        void actions.refetch();
        void start.refetch();
      }}
    />
  );
}
