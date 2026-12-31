import { useQuery } from "@tanstack/react-query";
import type { ListValueDetail } from "../../api/types/ListValueDetail.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { isKeyWithdrawn, keyOptions, type ValueOption } from "./valueTree.ts";

/** A list of types that each tenant makes its own. */
export interface TypeListKind {
  /** Block it belongs to: `/api/<record>/<path>`. */
  record: string;
  path: string;
}

const urlOf = ({ record, path }: TypeListKind) => `/${record}/${path}`;

/** Where the values of a list are kept on this page, from their address on the server. */
export const listKey = (tenant: string, url: string) => [tenant, ...url.split("/").slice(1)];

/** The types, withdrawn ones included, in the order of the list. */
export function useTypes(list: TypeListKind) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: listKey(tenant.id, urlOf(list)),
    queryFn: () => api<ListValueDetail[]>("GET", urlOf(list)),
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

/** Whether a type was withdrawn, by key. */
export function useWithdrawnTypes(list: TypeListKind): (key: string) => boolean {
  const { data } = useTypes(list);
  return (key) => data !== undefined && isKeyWithdrawn(data, key);
}

/** The types to choose from. A withdrawn one stays on what has it. */
export function typeOptions(types: ListValueDetail[], current?: string): ValueOption[] {
  return keyOptions(types, current);
}
