import type { ComponentType } from "react";
import type { RouteObject } from "react-router";
import type { IconName } from "../ui/Icon.tsx";
import type { Color } from "../ui/tiles.tsx";

/**
 * The screens of a functional block, next to the module of the same name on
 * the server. Paths are relative to the address of the tenant.
 */
export interface ScreenModule {
  menu: MenuItem[];
  routes: RouteObject[];
  /** Its part of the settings of the tenant. */
  settings?: ComponentType;
}

export interface MenuItem {
  path: string;
  label: string;
  icon: IconName;
  color: Color;
  /** Hidden from people without this permission. */
  permission?: string;
}
