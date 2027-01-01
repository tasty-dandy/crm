import { keepPreviousData, useQuery, useQueryClient } from "@tanstack/react-query";
import type { LinkedRecord } from "../../api/types/LinkedRecord.ts";
import type { OfferedRelation } from "../../api/types/OfferedRelation.ts";
import type { RecordRelation } from "../../api/types/RecordRelation.ts";
import type { RelationTypeForm } from "../../api/types/RelationTypeForm.ts";
import type { RelationTypes } from "../../api/types/RelationTypes.ts";
import { useTenant } from "../../core/tenant.ts";
import { type RecordKind, readOf } from "../records/kind.ts";
import { useRecordChange, WIDGETS } from "../records/queries.ts";
import { ownObjectOf } from "../schemas/keys.ts";
import { objectsOf } from "../schemas/objects/model.ts";
import { useStructure } from "../schemas/objects/queries.ts";
import { useSchemaChange } from "../schemas/queries.ts";

export const TYPES = "/relations/types";

type Kind = Pick<RecordKind<string>, "name" | "one">;

/** The record where someone is. */
export interface Here {
  kind: Kind;
  id: string;
}

export const addressOf = ({ kind, id }: Here) =>
  `/relations/records/${encodeURIComponent(kind.one)}/${id}`;

/** All the types, whichever module they belong to. */
export function useRelationTypes(enabled = true) {
  const { tenant, api } = useTenant();
  const { permissions, culture, cultures } = tenant;
  return useQuery({
    queryKey: [tenant.id, "schemas", "relations", { permissions, culture, cultures }],
    queryFn: () => api<RelationTypes>("GET", TYPES),
    enabled,
  });
}

export interface Asked {
  module?: string;
  source?: string;
  target?: string;
}

/** What a type asks for, as the server tells it. `id`: nothing for a new one. */
export function useTypeForm(id: string | null, asked: Asked) {
  const { tenant, api } = useTenant();
  const { permissions, culture, cultures } = tenant;
  const query = new URLSearchParams(
    Object.entries(asked).filter((one): one is [string, string] => Boolean(one[1])),
  ).toString();
  const path = id === null ? `${TYPES}/form` : `${TYPES}/${id}/form`;
  return useQuery({
    queryKey: [tenant.id, "schemas", "relations", path, query, { permissions, culture, cultures }],
    queryFn: () => api<RelationTypeForm>("GET", `${path}?${query}`),
    placeholderData: keepPreviousData,
  });
}

/** What changes a type: what records show of it changes too. */
export function useTypeChange<Input, Output>(
  change: (input: Input) => Promise<Output>,
  onDone?: (output: Output) => void,
) {
  const { tenant } = useTenant();
  const queryClient = useQueryClient();
  return useSchemaChange(async (input: Input) => {
    const made = await change(input);
    // With the actions of the records: the first type brings them.
    await queryClient.invalidateQueries({ queryKey: [tenant.id, WIDGETS] });
    void queryClient.invalidateQueries({
      predicate: ({ queryKey }) => queryKey[0] === tenant.id && queryKey[3] === "actions",
    });
    return made;
  }, onDone);
}

/** Read again with any record: the other ones have names, and can be archived. */
const keyFor = (tenant: string, { kind, id }: Here) => [tenant, WIDGETS, "relations", kind.name, id];

export function useRelations(here: Here, at: string | null) {
  const { tenant, api } = useTenant();
  const query = at ? `?${new URLSearchParams({ at })}` : "";
  return useQuery({
    queryKey: [...keyFor(tenant.id, here), "all", at],
    queryFn: () => api<RecordRelation[]>("GET", addressOf(here) + query),
  });
}

export function useOffered(here: Here) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [...keyFor(tenant.id, here), "offered"],
    queryFn: () => api<OfferedRelation[]>("GET", `${addressOf(here)}/offered`),
  });
}

/** The records that this one can have a relation with. */
export function useCandidates(
  here: Here,
  { type, side }: Pick<OfferedRelation, "type" | "side">,
  search: string,
  enabled: boolean,
) {
  const { tenant, api } = useTenant();
  const query = new URLSearchParams({ type, side, search });
  return useQuery({
    queryKey: [...keyFor(tenant.id, here), "search", type, side, search],
    queryFn: () => api<LinkedRecord[]>("GET", `${addressOf(here)}/search?${query}`),
    placeholderData: (before, query) => (query?.queryKey[6] === type ? before : undefined),
    enabled,
  });
}

/** Both records change: so do their histories. */
export function useRelationChange<Input, Output>(
  { kind }: Here,
  change: (input: Input) => Promise<Output>,
  onDone: () => void,
) {
  const { tenant } = useTenant();
  const queryClient = useQueryClient();
  return useRecordChange(
    kind,
    async (input: Input) => {
      const made = await change(input);
      void queryClient.invalidateQueries({
        predicate: ({ queryKey }) =>
          queryKey[0] === tenant.id && ["actions", "history"].includes(String(queryKey[3])),
      });
      return made;
    },
    onDone,
  );
}

/** The objects by name on the server, as the screens show them. */
export function useObjects() {
  const { data } = useStructure();
  const { can } = useTenant();
  const all = data ? objectsOf(data) : [];
  return (object: string) => {
    const table = all.find((one) => one.object === object);
    return (
      table && {
        /** One of them. */
        names: table.one,
        /** Its table, for the links that lead to it. */
        target: table.target ?? object,
        seen: can(readOf({ name: ownObjectOf(table.target ?? object) } as RecordKind<string>)),
      }
    );
  };
}
