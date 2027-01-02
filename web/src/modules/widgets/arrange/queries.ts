import { keepPreviousData, useQueries, useQuery, useQueryClient } from "@tanstack/react-query";
import type { ActionForm } from "../../../api/types/ActionForm.ts";
import type { ArrangedScreen } from "../../../api/types/ArrangedScreen.ts";
import type { OwnPage } from "../../../api/types/OwnPage.ts";
import type { OwnPageKind } from "../../../api/types/OwnPageKind.ts";
import type { GuardRecord } from "../../../api/types/GuardRecord.ts";
import type { ScreenLayout } from "../../../api/types/ScreenLayout.ts";
import type { WidgetComponent } from "../../../api/types/WidgetComponent.ts";
import type { WidgetData } from "../../../api/types/WidgetData.ts";
import type { WidgetDetail } from "../../../api/types/WidgetDetail.ts";
import type { WidgetDraft } from "../../../api/types/WidgetDraft.ts";
import type { WidgetPlug } from "../../../api/types/WidgetPlug.ts";
import type { WidgetObject } from "../../../api/types/WidgetObject.ts";
import { useAction } from "../../../api/useAction.ts";
import { useTenant } from "../../../core/tenant.ts";
import { useSettled } from "../../../ui/useSettled.ts";
import { useGuards } from "../../guards/queries.ts";
import { useStructure } from "../../schemas/objects/queries.ts";
import { fieldsOf } from "../../records/kind.ts";
import { useOwnModules, useSchemas } from "../../schemas/queries.ts";
import { WIDGETS } from "../../records/queries.ts";
import type { Shown } from "../queries.ts";
import type { Names } from "../telling.ts";
import { type Settings, shapeOf } from "../definition.ts";
import { type Node, nodesOf } from "../tree/paths.ts";
import { placedIn } from "./sections.ts";

function useRead<T>(name: string, address: string) {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, WIDGETS, "arrange", name],
    queryFn: () => api<T>("GET", address),
  });
}

export const useScreens = () => useRead<ArrangedScreen[]>("screens", "/widgets/screens");
export const useWidgets = () => useRead<WidgetDetail[]>("widgets", "/widgets");
const useWidgetObjects = () => useRead<WidgetObject[]>("objects", "/widgets/objects");
const useComponents = () => useRead<WidgetComponent[]>("components", "/widgets/components");

/** The properties of a table, by its full name. None until they are read. */
export function useFieldsOf() {
  const schemas = useSchemas().data ?? [];
  return (target: string) => fieldsOf(target, schemas);
}

/** The names that the journal needs, as far as they are known. */
export const useNames = (): Names => ({
  screens: useScreens().data ?? [],
  widgets: useWidgets().data ?? [],
  objects: useWidgetObjects().data ?? [],
  components: useComponents().data ?? [],
  guards: useGuards().data ?? [],
  fields: useFieldsOf(),
});

/** What the settings of a widget are chosen from. */
export function useBuilding() {
  const [screens, widgets, objects, components, guards, structure, modules] = [
    useScreens(),
    useWidgets(),
    useWidgetObjects(),
    useComponents(),
    useGuards(),
    useStructure(),
    useOwnModules(),
  ];
  const all = [screens, widgets, objects, components, guards, structure, modules];
  return {
    data:
      screens.data &&
      widgets.data &&
      objects.data &&
      components.data &&
      guards.data &&
      structure.data &&
      modules.data
        ? {
            screens: screens.data,
            widgets: widgets.data,
            objects: objects.data,
            components: components.data,
            guards: guards.data,
            structure: structure.data,
            // Those that the tenant made.
            modules: modules.data,
          }
        : undefined,
    // It may be older than what someone saved meanwhile. The structure never is.
    fresh: all.every((one) => one === structure || one.isFetchedAfterMount),
    error: all.find(({ error }) => error)?.error ?? null,
    refetch: () => Promise.all(all.map(({ refetch }) => refetch())),
  };
}

export type Building = NonNullable<ReturnType<typeof useBuilding>["data"]>;

/** Everything that arranging a screen needs. */
export function useArrangement(screen: string) {
  const building = useBuilding();
  const layout = useRead<ScreenLayout>(`layout ${screen}`, layoutPath(screen));
  const found = building.data?.screens.find(({ key }) => key === screen);
  return {
    data:
      found && building.data && layout.data
        ? { ...building.data, screen: found, layout: layout.data }
        : undefined,
    unknown: building.data !== undefined && !found,
    fresh: building.fresh && layout.isFetchedAfterMount,
    error: building.error ?? layout.error,
    refetch: () => Promise.all([building.refetch(), layout.refetch()]),
  };
}

/** What was just read again, before the page shows it. `page`: its id, when it is one of the tenant. */
export function useSavedArrangement(screen: string, page: string | undefined) {
  const { tenant } = useTenant();
  const queryClient = useQueryClient();
  const read = <T,>(name: string) =>
    queryClient.getQueryData<T>([tenant.id, WIDGETS, "arrange", name]);
  return () => ({
    layout: read<ScreenLayout>(`layout ${screen}`),
    widgets: read<WidgetDetail[]>("widgets") ?? [],
    page: queryClient
      .getQueryData<OwnPage[]>([tenant.id, "pages"])
      ?.find(({ id }) => id === page),
  });
}

export type Arrangement = NonNullable<ReturnType<typeof useArrangement>["data"]>;

/** A record that a widget starts from, whatever the screens. */
export interface Start {
  /** Type of the record. */
  from: string;
  record: string;
}

/**
 * What a widget that may not be saved would show, on a screen or from a record. `null` while
 * something is missing.
 */
export function usePreview(shown: Shown | Start | null, draft: WidgetDraft | null) {
  const { tenant, api } = useTenant();
  // As a text: the same settings are the same question.
  const asked = useSettled(draft && JSON.stringify(draft));
  const address = !shown
    ? null
    : "screen" in shown
      ? `/widgets/screens/${shown.screen}/preview`
      : "/widgets/preview";
  const { record = null } = shown ?? {};
  const query =
    asked &&
    address &&
    new URLSearchParams({
      draft: asked,
      ...(shown && "from" in shown && { from: shown.from }),
      ...(record !== null && { record }),
    }).toString();
  return useQuery({
    queryKey: [tenant.id, WIDGETS, address, query],
    queryFn: () => api<WidgetData>("GET", `${address}?${query}`),
    enabled: Boolean(query),
    placeholderData: keepPreviousData,
  });
}

const COUNT: WidgetPlug[] = [{ type: "calculation", calculation: "count" }];

/** How many records a path leads to, of those that meet a guard if there is one. */
export function useRecordCount(
  shown: Shown | Start | null,
  asked: Pick<WidgetDraft, "object" | "path" | "from"> | null,
  guard?: string,
): number | null {
  const definition = { places: { value: COUNT }, ...(guard && { guard }) };
  const { data } = usePreview(shown, asked && { ...asked, component: "number", definition });
  const value = asked && shown && data?.type === "rows" ? data.rows[0]?.values[0] : null;
  return typeof value === "number" ? value : null;
}

/** Where a widget is placed. `null` until all of it is known. */
export function usePlacements(
  { screens, objects }: Pick<Building, "screens" | "objects">,
  widget: WidgetDetail | null,
): { screen: ArrangedScreen; way: Node }[] | null {
  const { tenant, api } = useTenant();
  const having = screens.filter(({ layout }) =>
    widget?.used_by.some(({ id }) => id === layout),
  );
  const layouts = useQueries({
    queries: having.map(({ key }) => ({
      queryKey: [tenant.id, WIDGETS, "arrange", `layout ${key}`],
      queryFn: () => api<ScreenLayout>("GET", layoutPath(key)),
    })),
  });
  if (layouts.some(({ data }) => !data)) return null;
  return having.flatMap((screen, index) =>
    placedIn(layouts[index]!.data!.sections)
      .filter((placed) => placed.widget === widget?.key)
      .flatMap(({ from, path }) => {
        const way = { from: screen.object ?? from ?? "", path };
        const node = nodesOf(objects, way, screen.object === null)?.at(-1);
        return node ? [{ screen, way: node }] : [];
      }),
  );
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

/** The pages that the tenant made: those that this person can open, or arrange. */
export function useOwnPages() {
  const { tenant, api } = useTenant();
  return useQuery({
    queryKey: [tenant.id, "pages"],
    queryFn: () => api<OwnPage[]>("GET", "/widgets/pages"),
  });
}

function usePagesForm(path: string) {
  const { tenant, api } = useTenant();
  const { culture, cultures, settings_locked } = tenant;
  return useQuery({
    queryKey: [tenant.id, "pages", "form", path, culture, cultures, settings_locked],
    queryFn: () => api<ActionForm>("GET", path),
    placeholderData: keepPreviousData,
  });
}

/** What is asked to make a page, as the server tells it. */
export const useNewPageForm = (module: string, kind: OwnPageKind) =>
  usePagesForm(`/widgets/new-page/${module}/form?${new URLSearchParams({ kind })}`);

/** The same for one that exists. Its place in the menu depends on what is chosen so far. */
export function usePageForm(
  { module, key }: Pick<OwnPage, "module" | "key">,
  { in_menu, under }: Pick<OwnPage, "in_menu" | "under">,
) {
  const query = new URLSearchParams({ in_menu: String(in_menu), ...(under && { under }) });
  return usePagesForm(`/widgets/pages/${module}/${key}/form?${query}`);
}

/**
 * What a widget is set with, as the server tells it for what it is so far. `id`: none for one that
 * is not saved.
 */
export function useWidgetForm(id: string | null, settings: Settings | null) {
  const { tenant, api } = useTenant();
  const { culture, cultures, settings_locked } = tenant;
  const kind = settings && `${settings.component} ${settings.object}`;
  const draft = settings && JSON.stringify(shapeOf(settings));
  const query = new URLSearchParams({ ...(id && { id }), draft: draft ?? "" }).toString();
  return useQuery({
    queryKey: [tenant.id, WIDGETS, "form", kind, query, culture, cultures, settings_locked],
    queryFn: () => api<ActionForm>("GET", `/widgets/form?${query}`),
    enabled: settings !== null,
    // The settings of another form would mean nothing.
    placeholderData: (before, { queryKey } = {} as never) =>
      queryKey?.[3] === kind ? before : undefined,
  });
}

/** Changes a screen or a widget, after which all of them are read again. */
export function useWidgetChange<Input, Output = unknown>(
  change: (
    api: ReturnType<typeof useTenant>["api"],
    input: Input,
    perform: ReturnType<typeof useTenant>["perform"],
  ) => Promise<Output>,
  { onSaved, onDone }: { onSaved?: () => void; onDone?: (output: Output) => void },
) {
  const { tenant, api, perform } = useTenant();
  const queryClient = useQueryClient();
  return useAction<Output, Input>({
    mutationFn: (input) => change(api, input, perform),
    onSuccess: () => {
      onSaved?.();
      // Nobody should see the former page, even for a moment.
      queryClient.removeQueries({ queryKey: [tenant.id, WIDGETS], type: "inactive" });
      // The guards tell what uses them, and the roles which pages they open.
      return Promise.all(
        [WIDGETS, "guards", "pages", "roles"].map((name) =>
          queryClient.invalidateQueries({ queryKey: [tenant.id, name] }),
        ),
      );
    },
    ...(onDone && { onDone }),
  });
}

export const layoutPath = (screen: string) =>
  `/widgets/screens/${encodeURIComponent(screen)}/layout`;
