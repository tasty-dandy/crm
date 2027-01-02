import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useMemo, useSyncExternalStore } from "react";
import { useTenant } from "../../core/tenant.ts";
import type { Action } from "../../api/types/Action.ts";
import type { ChangesToApprove } from "../../api/types/ChangesToApprove.ts";
import type { DuplicateRule } from "../../api/types/DuplicateRule.ts";
import type { FieldType } from "../../api/types/FieldType.ts";
import type { LinkedTable } from "../../api/types/LinkedTable.ts";
import type { ModuleArchive } from "../../api/types/ModuleArchive.ts";
import type { NormDeed } from "../../api/types/NormDeed.ts";
import type { Norm } from "../../api/types/Norm.ts";
import type { OwnObject } from "../../api/types/OwnObject.ts";
import type { OwnModule } from "../../api/types/OwnModule.ts";
import type { SchemaDetail } from "../../api/types/SchemaDetail.ts";
import type { StoredFile } from "../../api/types/StoredFile.ts";
import type { ValueList } from "../../api/types/ValueList.ts";
import { useAction } from "../../api/useAction.ts";
import type { LinkedRecord } from "../../api/types/LinkedRecord.ts";
import { type LinkNames, linkNames } from "./linkNames.ts";
import { type ExtendedSchema, extendedSchema } from "./schema.ts";

/** What links lead to, in the names of what is read. */
export const LINKS = "links";

/** Not the name of an object: what is known of a file, by its id. */
export const FILE = "files";

/** The changes that the person can accept, in the names of what is read. */
export const APPROVALS = "approvals";

/** Read again from time to time: others ask at any moment, and the menu counts them. */
export function useApprovals() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, APPROVALS],
    queryFn: () => api<ChangesToApprove>("GET", "/schemas/approvals"),
    refetchInterval: 60_000,
  });
}

/** They go with everything else that was read when someone else signs in. */
function useLinkNames(): LinkNames {
  const { tenant, api } = useTenant();
  const made = () =>
    linkNames((target, ids) =>
      api<LinkedRecord[]>("GET", `/schemas/links/${target}?ids=${ids.join(",")}`),
    );
  return useQuery({
    queryKey: [tenant.id, LINKS],
    queryFn: made,
    initialData: made,
    staleTime: Infinity,
  }).data;
}

/** The same way, what is known of the files. */
function useFileInfos(): LinkNames<StoredFile> {
  const { tenant, api } = useTenant();
  const made = () =>
    linkNames((_, ids) => api<StoredFile[]>("GET", `/schemas/files?ids=${ids.join(",")}`));
  return useQuery({
    queryKey: [tenant.id, LINKS, FILE],
    queryFn: made,
    initialData: made,
    staleTime: Infinity,
  }).data;
}

/** A record that no field leads to: see `LinkNames.get`. */
export function useRecordName(target: string, id: string) {
  const names = useLinkNames();
  useSyncExternalStore(names.subscribe, names.version);
  return names.get(target, id);
}

/**
 * Every schema of the tenant, archived ones included: old values use them. Whatever shows
 * them is drawn again once the names of the records that links lead to are known.
 */
export function useSchemas() {
  const { tenant, api } = useTenant();
  const queryClient = useQueryClient();
  const names = useLinkNames();
  const files = useFileInfos();
  const version = useSyncExternalStore(names.subscribe, names.version);
  const filesVersion = useSyncExternalStore(files.subscribe, files.version);
  const query = useQuery({
    queryKey: [tenant.id, "schemas"],
    queryFn: async () => {
      const [lists, norms, active, archived] = await Promise.all([
        queryClient.fetchQuery(listsOf(tenant.id, api)),
        queryClient.fetchQuery(normsOf(tenant.id, api)),
        api<SchemaDetail[]>("GET", "/schemas"),
        api<SchemaDetail[]>("GET", "/schemas?archived=true"),
      ]);
      return [...active, ...archived].map((schema) => extendedSchema(schema, lists, norms));
    },
  });
  const { data } = query;
  const schemas = useMemo(
    () => data && withNames(data, names, files),
    // oxlint-disable-next-line react/exhaustive-deps -- the same names, but more of them
    [data, names, version, files, filesVersion],
  );
  return { ...query, data: schemas } as typeof query;
}

function withNames(
  schemas: ExtendedSchema[],
  names: LinkNames,
  files: LinkNames<StoredFile>,
): ExtendedSchema[] {
  const has = ({ fields }: ExtendedSchema, wanted: FieldType) =>
    fields.some(({ type }) => type === wanted);
  return schemas.map((schema) => {
    const [links, attached] = [has(schema, "link"), has(schema, "file")];
    return links || attached
      ? { ...schema, ...(links && { names }), ...(attached && { files }) }
      : schema;
  });
}

const listsOf = (tenant: string, api: ReturnType<typeof useTenant>["api"]) => ({
  queryKey: [tenant, "schemas", "lists"],
  queryFn: () => api<ValueList[]>("GET", "/schemas/lists"),
});

/** Every list of values: those of the CRM, then those of the tenant. */
export function useLists() {
  const { tenant, api } = useTenant();
  return useQuery(listsOf(tenant.id, api));
}

const normsOf = (tenant: string, api: ReturnType<typeof useTenant>["api"]) => ({
  queryKey: [tenant, "schemas", "norms"],
  queryFn: () => api<Norm[]>("GET", "/schemas/norms"),
});

/** Every norm: those of the CRM, then those of the tenant. */
export function useNorms() {
  const { tenant, api } = useTenant();
  return useQuery(normsOf(tenant.id, api));
}

/** What can be done with each norm of the tenant. */
export function useNormActions() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "schemas", "norms", "actions"],
    queryFn: () => api<Action<NormDeed>[]>("GET", "/schemas/norms/all-actions"),
    // Someone else may have started to change the settings.
    staleTime: 0,
  });
}

/** Every rule that refuses duplicates, by table. */
export function useDuplicateRules() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "schemas", "duplicate_rules"],
    queryFn: () => api<DuplicateRule[]>("GET", "/schemas/duplicate_rules"),
  });
}

/** The modules that the tenant made. */
export function useOwnModules() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "schemas", "modules"],
    queryFn: () => api<OwnModule[]>("GET", "/schemas/modules"),
  });
}

/** What is archived, of its modules: only for those who may change the fields. */
export function useArchives() {
  const { tenant, api, can } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "schemas", "archives"],
    queryFn: () => api<ModuleArchive[]>("GET", "/schemas/archives"),
    enabled: can("schemas.write"),
  });
}

/** The objects that the tenant made in its modules. */
export function useOwnObjects() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "schemas", "objects"],
    queryFn: () => api<OwnObject[]>("GET", "/schemas/objects"),
  });
}

/** The tables that the modules of the tenant link to objects, its own or those of the CRM. */
export function useLinkedTables() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "schemas", "linked"],
    queryFn: () => api<LinkedTable[]>("GET", "/schemas/linked_tables"),
  });
}

/** Ids of the properties filled in at least one record. */
export function useUsedFields() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "schemas", "used"],
    queryFn: () => api<string[]>("GET", "/schemas/used"),
  });
}

/** A change of the schemas, after which they are read again. */
export function useSchemaChange<Input, Output>(
  change: (input: Input) => Promise<Output>,
  onDone?: (output: Output) => void,
) {
  const { tenant } = useTenant();
  const queryClient = useQueryClient();
  return useAction({
    mutationFn: change,
    onSuccess: () =>
      Promise.all(
        // Changes of a field may wait no more. The guards tell what uses them. What a module needs says which services it can call.
        [["schemas"], [APPROVALS], ["guards"], ["services", "offers"]].map((name) =>
          queryClient.invalidateQueries({ queryKey: [tenant.id, ...name] }),
        ),
      ),
    onDone,
    // Someone else changed them: show what they are now.
    onError: () => void queryClient.invalidateQueries({ queryKey: [tenant.id, "schemas"] }),
  });
}
