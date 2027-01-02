import { type ComponentType, createContext, createElement, type ReactNode, useContext } from "react";
import type { RouteObject } from "react-router";
import type { Event } from "../api/types/Event.ts";
import type { ComingEvent } from "../api/types/ComingEvent.ts";
import type { SettingChange } from "../api/types/SettingChange.ts";
import type { JsonValue } from "../api/types/serde_json/JsonValue.ts";
import type { Line } from "../modules/records/changes.ts";
import type { IconName } from "../ui/Icon.tsx";
import type { Color } from "../ui/tiles.tsx";

/**
 * The screens of a functional block, next to the module of the same name on
 * the server. Paths are relative to the address of the tenant.
 */
export interface ScreenModule {
  /** In the language of the moment. */
  menu: () => MenuItem[];
  routes: RouteObject[];
  /**
   * So many of its records, such as « 2 comptes », by name of these records on the
   * server: someone takes them over when the person in charge of them leaves.
   */
  successor?: Record<string, (count: number) => string>;
  /** How the journal shows its objects, by name of these objects on the server. */
  objects?: Record<string, ObjectLook>;
  /**
   * The same ones, for the screens that tell changes, when their values need names to be loaded.
   * `changes`: what is told together. What these bring in may not be here yet.
   */
  useObjects?: (changes: SettingChange[]) => Record<string, ObjectLook>;
  /** The widgets that it supplies to the screens of other blocks, by key on the server. */
  supplied?: Record<string, ComponentType<SuppliedProps>>;
  /**
   * How to tell what happened to one of its records in the history of another one, by name of
   * these records on the server.
   */
  told?: Record<string, ComponentType<ToldProps>>;
  /** How to tell what it planned, by type of the setting that had it planned. */
  coming?: Record<string, Foreseen>;
  /** What depends on the tenant, such as the objects that it made: it replaces what is above. */
  useTenantPart?: () => TenantPart;
}

type TenantPart = Partial<Pick<ScreenModule, "menu" | "successor" | "objects" | "supplied" | "told">> & {
  /** Not known yet. */
  waiting?: boolean;
};

/** An object that changed: a setting, or that of an event. */
export interface Changed extends Pick<SettingChange, "title" | "fields"> {
  old_title?: SettingChange["old_title"];
}

export type SettingPlace = NonNullable<SettingChange["place"]>;

export interface ObjectLook {
  icon: IconName;
  color: Color;
  /** Address of an object, or of the list it is in. */
  path?: (id: string) => string;
  /**
   * Address of a setting, when its id says too little: from the columns that tell where it is, and
   * from what it belongs to. Nothing when no page shows it any more.
   */
  at?: (place: SettingPlace, owner: JsonValue | null) => string | undefined;
  /** Address of the list of them, when it can only show those that meet a guard (`?guard=`). */
  list?: string;
  /** Name of the object that a setting belongs to, from all its columns. */
  owner?: (owner: JsonValue) => string;
  /** What to say of the page of a record to those who compose it, in the language of the moment. */
  page?: () => RecordPageTexts;
  /** Its name, when what the server gives is a key. */
  title?: (key: string) => string | undefined;
  /** A value of a field, when it is not shown as it is. `whole`: the change that has it. */
  value?: (field: string, value: JsonValue, whole: Changed) => string | undefined;
}

export interface Foreseen {
  tell: (event: ComingEvent) => ComingTold;
  /** Names of what leaves, by its name on the server, when the company does not name it. */
  events?: () => Record<string, string>;
}

/** What will leave by itself, in the language of the moment. */
export interface ComingTold {
  title: string;
  /** « Date : Installation le », then « 3 jours avant ». */
  source: string;
  delay: string;
  because: string;
  /** What is looked at then. Nothing for what always leaves. */
  onlyIf?: string;
  launches: string[];
  /** Where it is set. */
  setIn: string;
}

export interface RecordPageTexts {
  /** « Un compte ». */
  from: string;
  /** Who sees it, as a sentence. */
  seenBy: string;
  /** What to do when there is none to show it with. */
  createFirst: string;
}

export interface ToldProps {
  event: Event;
  children: (line: Line) => ReactNode;
}

export interface SuppliedProps {
  /** The type of record shown, by its name on the server. */
  object: string;
  /** The record shown. */
  id: string;
  name: string;
  /** Past or archived: nothing can be changed. */
  frozen: boolean;
  /** Time at which it is shown, unless it is now. */
  at: string | null;
}

export interface MenuItem {
  path: string;
  label: string;
  icon: IconName;
  color: Color;
  /** Hidden from people without this permission. */
  permission?: string;
  /** What it leads to, by its name on the server: another entry can follow it. */
  name?: string;
  /** Name of the entry that it is under, one level below. */
  under?: string;
  /** Name of the entry that it comes after. */
  follows?: string;
  /** It only groups others: it leads nowhere. */
  title?: boolean;
  /** How many things wait there. */
  count?: number;
  /** Not in the menu, though roles can allow it: nothing that a tenant makes goes there by itself. */
  hidden?: boolean;
}

export const Modules = createContext<(ScreenModule & { waiting?: boolean })[]>([]);

/** The modules, with what depends on the tenant. */
export function useModules(modules: ScreenModule[]) {
  // They never change while the program runs, so neither do the hooks.
  return modules.map((module) => ({ ...module, ...module.useTenantPart?.() }));
}

const NONE: SettingChange[] = [];

/** The modules, to tell the values of any object, among these changes of the settings if any. */
export function useTellingModules(changes = NONE): ScreenModule[] {
  // They never change while the program runs, so neither do the hooks.
  return useContext(Modules).map((module) =>
    module.useObjects ? { ...module, objects: module.useObjects(changes) } : module,
  );
}

/** The widgets that the blocks supply, for a record whose page knows none of them. */
export function useSupplied(props: SuppliedProps): Record<string, ReactNode> {
  const supplied = useContext(Modules).flatMap((module) => Object.entries(module.supplied ?? {}));
  return Object.fromEntries(supplied.map(([key, Widget]) => [key, createElement(Widget, props)]));
}
