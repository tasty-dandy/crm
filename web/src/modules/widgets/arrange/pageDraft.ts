/** What is set about a page that the tenant made, besides what is on it. */
import type { ModuleAction } from "../../../api/types/ModuleAction.ts";
import type { Labels } from "../../../api/types/Labels.ts";
import type { OwnPage } from "../../../api/types/OwnPage.ts";
import { same } from "../definition.ts";

export interface PageDraft {
  labels: Labels;
  in_menu: boolean;
  /** Name of the entry of the menu that it is under. On the first level otherwise. */
  under: string | null;
  /** Name of the entry of the menu that it comes after. */
  follows: string | null;
  /** Those that see it, besides the administrator. */
  roles: string[];
}

export interface PageEditor {
  /** As it is saved. */
  page: OwnPage;
  draft: PageDraft;
  setDraft: (draft: PageDraft) => void;
}

export const pageDraftOf = ({ labels, in_menu, under, follows, roles }: OwnPage): PageDraft => ({
  labels,
  in_menu,
  under,
  follows,
  roles,
});

export const isPageChanged = (draft: PageDraft, page: OwnPage) =>
  !same(
    { ...draft, roles: draft.roles.toSorted() },
    { ...pageDraftOf(page), roles: page.roles.toSorted() },
  );

/** What can be done with it, as the server tells it. */
export const actionOf = (page: OwnPage, key: ModuleAction) =>
  page.actions.find((one) => one.key === key)!;
