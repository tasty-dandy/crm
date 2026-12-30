import { type ComponentType, createContext, useContext } from "react";
import type { RouteObject } from "react-router";
import type { JsonValue } from "../api/types/serde_json/JsonValue.ts";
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
  /** The same ones, for the screens that tell changes, when their values need names to be loaded. */
  useObjects?: () => Record<string, ObjectLook>;
  /** What it adds to the records of other blocks, by name of these records. */
  sections?: Record<string, ComponentType<SectionProps>>;
}

export interface ObjectLook {
  icon: IconName;
  color: Color;
  /** Address of an object, or of the list it is in. */
  path?: (id: string) => string;
  /** Address of the list of them, when it can only show those that meet a guard (`?guard=`). */
  list?: string;
  /** Name of the object that a setting belongs to, from all its columns. */
  owner?: (owner: JsonValue) => string;
  /** A value of a field, when it is not shown as it is. */
  value?: (field: string, value: JsonValue) => string | undefined;
}

export interface SectionProps {
  /** The record shown. */
  id: string;
  name: string;
  /** Archived: nothing can be changed. */
  frozen: boolean;
}

export interface MenuItem {
  path: string;
  label: string;
  icon: IconName;
  color: Color;
  /** Hidden from people without this permission. */
  permission?: string;
}

export const Modules = createContext<ScreenModule[]>([]);

/** The modules, to tell the values of any object. */
export function useTellingModules(): ScreenModule[] {
  // They never change while the program runs, so neither do the hooks.
  return useContext(Modules).map((module) =>
    module.useObjects ? { ...module, objects: module.useObjects() } : module,
  );
}

/** What the other blocks add to a type of record, which knows none of them. */
export function useSections(name: string): ComponentType<SectionProps>[] {
  return useContext(Modules).flatMap(({ sections }) => sections?.[name] ?? []);
}
