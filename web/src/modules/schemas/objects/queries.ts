import { keepPreviousData, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import type { ListValueDetail } from "../../../api/types/ListValueDetail.ts";
import type { ActionForm } from "../../../api/types/ActionForm.ts";
import type { ModuleActions } from "../../../api/types/ModuleActions.ts";
import type { PersonalFields } from "../../../api/types/PersonalFields.ts";
import type { SearchableFields } from "../../../api/types/SearchableFields.ts";
import type { OwnObject } from "../../../api/types/OwnObject.ts";
import type { ReferenceRecord } from "../../../api/types/ReferenceRecord.ts";
import type { TablePlace } from "../../../api/types/TablePlace.ts";
import type { ValueUse } from "../../../api/types/ValueUse.ts";
import type { SpecializationConcerned } from "../../../api/types/SpecializationConcerned.ts";
import type { Structure } from "../../../api/types/Structure.ts";
import { useAction } from "../../../api/useAction.ts";
import { useTenant } from "../../../core/tenant.ts";
import { listKey } from "../typeLists.ts";

/** How the data of the CRM is arranged, with the objects that the tenant made. */
export function useStructure() {
  const { tenant, api } = useTenant();
  return useQuery({
    // Read again with the schemas: an object can be new.
    queryKey: [tenant.id, "schemas", "structure"],
    queryFn: () => api<Structure>("GET", "/structure"),
  });
}

/** What can be done with each thing that the diagrams of a module show, as the server tells it. */
export function useModuleActions(module: string) {
  const { tenant, api } = useTenant();
  return useQuery({
    // Another answer once the settings are locked or not any more.
    queryKey: [tenant.id, "schemas", "actions", module, tenant.settings_locked],
    queryFn: () => api<ModuleActions>("GET", `/schemas/modules/${module}/actions`),
  });
}

/** What deletes this object, or this linked table, from the diagrams of a module. */
export const useTableDeletion = (module: string, table: string) =>
  useModuleActions(module).data?.tables[table]?.find(({ key }) => key === "delete");

/** Which fields tell who someone is, and whether it can be changed, as the server tells it. */
export function usePersonalFields() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "schemas", "personal", tenant.settings_locked],
    queryFn: () => api<PersonalFields>("GET", "/schemas/personal"),
    placeholderData: keepPreviousData,
  });
}

/** Which fields the search of the whole CRM looks in, told the same way. */
export function useSearchableFields() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "schemas", "searchable", tenant.settings_locked],
    queryFn: () => api<SearchableFields>("GET", "/schemas/searchable"),
    placeholderData: keepPreviousData,
  });
}

/** What is asked to make something, or to change it, as the server tells it. */
export function useActionForm<Form extends ActionForm>(path: string, query = "") {
  const { tenant, api } = useTenant();
  const { culture, cultures, settings_locked } = tenant;
  return useQuery({
    queryKey: [tenant.id, "schemas", "form", path, query, culture, cultures, settings_locked],
    queryFn: () => api<Form>("GET", `/schemas/${path}/form${query}`),
    placeholderData: keepPreviousData,
  });
}

/** How many records have each added field, by id. `null`: they cannot be read. */
export function useFieldCounts(target: string | null, readable: boolean) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "schemas", "counts", target],
    queryFn: () => api<Record<string, number>>("GET", `/schemas/tables/${target}/counts`),
    enabled: target !== null && readable,
  });
}

/** What comes with its module, for an object that the tenant made. */
/** None until the object is known. */
export function useReferences(object: Pick<OwnObject, "module" | "key"> | undefined) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "schemas", "reference", object?.module, object?.key],
    queryFn: () => api<ReferenceRecord[]>("GET", referencesOf(object!)),
    enabled: object !== undefined,
  });
}

/** Their address on the server. */
export const referencesOf = ({ module, key }: Pick<OwnObject, "module" | "key">) =>
  `/schemas/modules/${module}/objects/${key}/reference`;

/** The values of a list, withdrawn ones included. Those of a same parent are in order. */
export function useValues(url: string) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: listKey(tenant.id, url),
    queryFn: () => api<ListValueDetail[]>("GET", url),
  });
}

/** The records that have each value, by id. Those that none has are not there. */
export function useValueUses(url: string) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [...listKey(tenant.id, url), "uses"],
    queryFn: () => api<Record<string, ValueUse[]>>("GET", `${url}/uses`),
  });
}

/** A change of a list, after which it is read again, even if refused. */
export function useValueChange<Input, Output>(
  url: string,
  change: (input: Input) => Promise<Output>,
  onDone?: (output: Output) => void,
) {
  const { tenant } = useTenant();
  const queryClient = useQueryClient();
  // The properties of the records are read with their lists.
  const keys = [listKey(tenant.id, url), [tenant.id, "schemas"]];
  const refresh = () =>
    Promise.all(keys.map((queryKey) => queryClient.invalidateQueries({ queryKey })));
  return useAction({
    mutationFn: change,
    onSuccess: refresh,
    onDone,
    onError: () => void refresh(),
  });
}

type Places = Record<string, TablePlace>;

const layoutsKey = (tenant: string) => [tenant, "layouts"];

/** Where the tables of each diagram were moved to, by name of the object. */
export function useLayouts() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: layoutsKey(tenant.id),
    queryFn: () => api<Record<string, Places>>("GET", "/schemas/layouts"),
  });
}

/**
 * Moves tables in the diagram of an object, for everyone. `null` puts all of them back. Shown
 * at once: whoever moves one can take another without waiting.
 */
export function useArrange(object: string) {
  const { tenant, api } = useTenant();
  const queryClient = useQueryClient();
  const queryKey = layoutsKey(tenant.id);
  return useMutation({
    mutationKey: queryKey,
    // One after the other: the last place of a table is the right one.
    scope: { id: queryKey.join(" ") },
    mutationFn: (places: Places | null) =>
      places
        ? api<void>("PUT", `/schemas/layouts/${object}`, places)
        : api<void>("DELETE", `/schemas/layouts/${object}`),
    onMutate: async (places) => {
      await queryClient.cancelQueries({ queryKey });
      queryClient.setQueryData<Record<string, Places>>(queryKey, (layouts = {}) => ({
        ...layouts,
        [object]: places ? { ...layouts[object], ...places } : {},
      }));
    },
    // What someone else moved meanwhile, or what was refused. Not under the hand of whoever goes on.
    onSettled: () => {
      if (queryClient.isMutating({ mutationKey: queryKey }) === 1) {
        void queryClient.invalidateQueries({ queryKey });
      }
    },
  });
}

/**
 * How many records have a specialization with this guard. `key`: the one that is there, `null` for
 * one to come. Nothing until the object is known.
 */
export function useConcerned(target: string | null, key: string | null, guard: string | null) {
  const { tenant, api } = useTenant();
  const query = new URLSearchParams({ ...(key && { key }), ...(guard && { guard }) }).toString();
  return useQuery({
    // Read again with the guards, and each time: the records change meanwhile.
    queryKey: [tenant.id, "guards", "concerned", target, query],
    queryFn: () =>
      api<SpecializationConcerned>("GET", `/schemas/specializations/${target}/concerned?${query}`),
    enabled: target !== null,
    placeholderData: keepPreviousData,
    staleTime: 0,
  });
}
