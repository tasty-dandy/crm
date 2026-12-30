import { keepPreviousData, useQuery, useQueryClient } from "@tanstack/react-query";
import type { ArrangedScreen } from "../../../api/types/ArrangedScreen.ts";
import type { GuardRecord } from "../../../api/types/GuardRecord.ts";
import type { ScreenLayout } from "../../../api/types/ScreenLayout.ts";
import type { ScreenLayoutInput } from "../../../api/types/ScreenLayoutInput.ts";
import type { WidgetComponent } from "../../../api/types/WidgetComponent.ts";
import type { WidgetData } from "../../../api/types/WidgetData.ts";
import type { WidgetDetail } from "../../../api/types/WidgetDetail.ts";
import type { WidgetDraft } from "../../../api/types/WidgetDraft.ts";
import type { WidgetObject } from "../../../api/types/WidgetObject.ts";
import { useAction } from "../../../api/useAction.ts";
import { useTenant } from "../../../core/tenant.ts";
import { useSettled } from "../../../ui/useSettled.ts";
import { useGuards } from "../../guards/queries.ts";
import { WIDGETS } from "../../records/queries.ts";
import type { Shown } from "../queries.ts";
import type { Names } from "../telling.ts";

function useRead<T>(name: string, address: string) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, WIDGETS, "arrange", name],
    queryFn: () => api<T>("GET", address),
  });
}

const useScreens = () => useRead<ArrangedScreen[]>("screens", "/widgets/screens");
const useWidgets = () => useRead<WidgetDetail[]>("widgets", "/widgets");
const useWidgetObjects = () => useRead<WidgetObject[]>("objects", "/widgets/objects");
const useComponents = () => useRead<WidgetComponent[]>("components", "/widgets/components");

/** The names that the journal needs, as far as they are known. */
export const useNames = (): Names => ({
  screens: useScreens().data ?? [],
  widgets: useWidgets().data ?? [],
  objects: useWidgetObjects().data ?? [],
  components: useComponents().data ?? [],
  guards: useGuards().data ?? [],
});

/** Everything that arranging a screen needs. */
export function useArrangement(screen: string) {
  const screens = useScreens();
  const layout = useRead<ScreenLayout>(`layout ${screen}`, layoutPath(screen));
  const widgets = useWidgets();
  const objects = useWidgetObjects();
  const components = useComponents();
  const guards = useGuards();
  const all = [screens, layout, widgets, objects, components, guards];
  const found = screens.data?.find(({ key }) => key === screen);
  return {
    data:
      found && layout.data && widgets.data && objects.data && components.data && guards.data
        ? {
            screen: found,
            layout: layout.data,
            widgets: widgets.data,
            objects: objects.data,
            components: components.data,
            guards: guards.data,
          }
        : undefined,
    unknown: screens.data !== undefined && !found,
    // What is on the screen may be older than what someone saved meanwhile.
    fresh: all.every(({ isFetchedAfterMount }) => isFetchedAfterMount),
    error: all.find(({ error }) => error)?.error ?? null,
    refetch: () => Promise.all(all.map(({ refetch }) => refetch())),
  };
}

export type Arrangement = NonNullable<ReturnType<typeof useArrangement>["data"]>;

/** What a widget that may not be saved would show. `null` while something is missing. */
export function usePreview({ screen, record }: Shown, draft: WidgetDraft | null) {
  const { tenant, api } = useTenant();
  // As a text: the same settings are the same question.
  const asked = useSettled(draft && JSON.stringify(draft));
  const query =
    asked && new URLSearchParams({ draft: asked, ...(record !== null && { record }) }).toString();
  return useQuery({
    queryKey: [tenant.id, WIDGETS, screen, "preview", query],
    queryFn: () => api<WidgetData>("GET", `/widgets/screens/${screen}/preview?${query}`),
    enabled: Boolean(query),
    placeholderData: keepPreviousData,
  });
}

/** The records that a screen can be seen with. The first ones, or those that a search finds. */
export function useExamples(object: string | null, asked: { search?: string; id?: string }) {
  const { tenant, api } = useTenant();
  const query = new URLSearchParams({ object: object ?? "", search: "", ...asked }).toString();
  return useQuery({
    queryKey: [tenant.id, "guards", "records", query],
    queryFn: () => api<GuardRecord[]>("GET", `/guards/records?${query}`),
    enabled: object !== null && asked.id !== "",
    placeholderData: keepPreviousData,
  });
}

/** Saves a screen with its widgets, or gives it back the sections of the program. */
export function useScreenChange<Input>(
  change: (api: ReturnType<typeof useTenant>["api"], input: Input) => Promise<unknown>,
  { onSaved, onDone }: { onSaved?: () => void; onDone?: () => void },
) {
  const { tenant, api } = useTenant();
  const queryClient = useQueryClient();
  return useAction<unknown, Input>({
    mutationFn: (input) => change(api, input),
    onSuccess: () => {
      onSaved?.();
      // Nobody should see the former page, even for a moment.
      queryClient.removeQueries({ queryKey: [tenant.id, WIDGETS], type: "inactive" });
      // The guards tell what uses them.
      return Promise.all(
        [WIDGETS, "guards"].map((name) =>
          queryClient.invalidateQueries({ queryKey: [tenant.id, name] }),
        ),
      );
    },
    ...(onDone && { onDone }),
  });
}

export const layoutPath = (screen: string) =>
  `/widgets/screens/${encodeURIComponent(screen)}/layout`;

export const useSaveScreen = (screen: string, on: { onSaved: () => void; onDone: () => void }) =>
  useScreenChange((api, input: ScreenLayoutInput) => api("PUT", layoutPath(screen), input), on);
