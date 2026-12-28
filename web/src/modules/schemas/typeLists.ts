import { useQuery, useQueryClient } from "@tanstack/react-query";
import type { RecordType } from "../../api/types/RecordType.ts";
import { useAction } from "../../api/useAction.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";

/** A list of types that each tenant makes its own. */
export interface TypeListKind {
  /** Block it belongs to: `/api/<record>/<path>`. */
  record: string;
  path: string;
  /** In the language of the moment. */
  readonly texts: { title: string; help: string; example: string };
}

export const urlOf = ({ record, path }: TypeListKind) => `/${record}/${path}`;

/** The types, archived ones included, in the order of the list. */
export function useTypes(list: TypeListKind) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, list.record, list.path],
    queryFn: () => api<RecordType[]>("GET", urlOf(list)),
  });
}

/** Name of a type, by key. */
export function useTypeNames(list: TypeListKind): (key: string) => string {
  const { data } = useTypes(list);
  return (key) => {
    if (!data) return "…";
    const type = data.find((type) => type.key === key);
    return type ? named(type.labels) : t.schemas.deletedType;
  };
}

/** The types to choose from. An archived one stays on what has it. */
export function typeOptions(types: RecordType[], current?: string) {
  return types
    .filter((type) => !type.archived_at || type.key === current)
    .map((type) => ({ value: type.key, label: named(type.labels) }));
}

/** A change of the list, after which it is read again, even if refused. */
export function useTypeChange<Input>(
  list: TypeListKind,
  change: (input: Input) => Promise<unknown>,
  onDone?: () => void,
) {
  const { tenant } = useTenant();
  const queryClient = useQueryClient();
  const refresh = () =>
    queryClient.invalidateQueries({ queryKey: [tenant.id, list.record, list.path] });
  return useAction({
    mutationFn: change,
    onSuccess: async () => {
      await refresh();
      onDone?.();
    },
    onError: () => void refresh(),
  });
}
