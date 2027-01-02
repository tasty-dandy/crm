import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useMemo } from "react";
import type { Action } from "../../api/types/Action.ts";
import type { AvailablePreset } from "../../api/types/AvailablePreset.ts";
import type { PresetDeed } from "../../api/types/PresetDeed.ts";
import type { PresetDetail } from "../../api/types/PresetDetail.ts";
import type { PresetObject } from "../../api/types/PresetObject.ts";
import { useAction } from "../../api/useAction.ts";
import { useCountries } from "../../core/countries.ts";
import { useTenant } from "../../core/tenant.ts";
import { useLists, useSchemas } from "../schemas/queries.ts";

export function usePresets() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "presets"],
    queryFn: () => api<PresetDetail[]>("GET", "/presets"),
  });
}

/** What can be done with each of them. */
export function usePresetActions() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "presets", "actions"],
    queryFn: () => api<Action<PresetDeed>[]>("GET", "/presets/actions"),
    // Someone else may have started to change the settings.
    staleTime: 0,
  });
}

/**
 * Those that the profile of the person has. `parent`: the record that a new row of
 * `target` will belong to, whose values can be copied.
 */
export function useAvailable({ target, parent }: { target?: string; parent?: string } = {}) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "presets", "available", target, parent],
    queryFn: () => {
      const asked = new URLSearchParams({ ...(target && { target }), ...(parent && { parent }) });
      return api<AvailablePreset[]>("GET", `/presets/available?${asked}`);
    },
    // A form keeps what it opens with: what it copies may have changed since.
    gcTime: 0,
  });
}

/** What a preset can fill, besides the properties of the tenant. */
export function usePresetObjects() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "presets", "objects"],
    queryFn: () => api<PresetObject[]>("GET", "/presets/objects"),
  });
}

/** What a preset can fill, with the values to choose from. */
export function useFillable() {
  const lists = useLists();
  const countries = useCountries();
  const schemas = useSchemas();
  const objects = usePresetObjects();
  const failed = [objects, lists, countries, schemas].find(({ error }) => error);
  const data = useMemo(
    () =>
      objects.data && lists.data && countries.data && schemas.data
        ? {
            objects: objects.data,
            lists: lists.data,
            countries: countries.data,
            schemas: schemas.data,
          }
        : undefined,
    [objects.data, lists.data, countries.data, schemas.data],
  );
  return { data, error: failed?.error ?? null, refetch: () => void failed?.refetch() };
}

/** A change of the presets, after which they are read again. */
export function usePresetChange<Input, Output>(
  change: (input: Input) => Promise<Output>,
  { onSaved, onDone }: { onSaved: () => void; onDone: (output: Output) => void },
) {
  const { tenant } = useTenant();
  const queryClient = useQueryClient();
  // An import shows the preset that completes its records.
  const refresh = () =>
    Promise.all(
      ["presets", "imports"].map((key) => queryClient.invalidateQueries({ queryKey: [tenant.id, key] })),
    );
  return useAction({
    mutationFn: change,
    onSuccess: () => {
      onSaved();
      return refresh();
    },
    // Someone else changed it: show how it is now.
    onError: () => void refresh(),
    onDone,
  });
}
