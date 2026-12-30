import type { ReactNode } from "react";
import { t } from "../i18n/index.ts";
import { FoldButton, useFold } from "../ui/Fold.tsx";

const ID = "main-menu";

/** The column on the left of every screen, and the chevron that hides it. */
export function MainMenu({ label, children }: { label: string; children: ReactNode }) {
  const fold = useFold("crm.menu");
  return (
    <>
      <nav id={ID} aria-label={label} hidden={fold.folded}>
        {children}
      </nav>
      <FoldButton {...fold} controls={ID} hide={t.core.hideMenu} show={t.core.showMenu} />
    </>
  );
}
