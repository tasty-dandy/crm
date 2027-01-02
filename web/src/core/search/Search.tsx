/** The search of the whole CRM: its button in the menu, the keys that open it, and its window. */
import { useEffect, useMemo, useState } from "react";
import { useNavigate } from "react-router";
import { t } from "../../i18n/index.ts";
import { Icon } from "../../ui/Icon.tsx";
import { MY_PROFILE_PAGE } from "../Absence.tsx";
import { API_ACCESS_PAGE, opensApiAccess } from "../apiAccess.ts";
import type { Branch } from "../menu.ts";
import type { ScreenModule } from "../module.ts";
import { settingsTabs } from "../settingsTabs.ts";
import { useTenant } from "../tenant.ts";
import { useOpenedNoted } from "./opened.ts";
import { type Screen, screensIn } from "./places.ts";
import { SearchWindow } from "./SearchWindow.tsx";
import "./search.css";

const isMac = () => /Mac|iPhone|iPad/.test(navigator.platform);

/** Ctrl+K, Alt+K, and Cmd+K. With Alt, some keyboards type another letter. */
function opens(event: KeyboardEvent): boolean {
  const { ctrlKey, altKey, metaKey, shiftKey, key, code } = event;
  // Both at once is how some keyboards type letters.
  if (shiftKey || Number(ctrlKey) + Number(altKey) + Number(metaKey) !== 1) return false;
  return key.toLowerCase() === "k" || (altKey && code === "KeyK");
}

/** All the screens that the person may open, besides the pages of each record. */
function useScreens(menu: Branch[]): Screen[] {
  const { tenant, production, can } = useTenant();
  return useMemo(() => {
    const tabs = settingsTabs({ isAdmin: tenant.is_admin, isCopy: production !== null, can });
    const mine = { icon: "person", color: "blue" } as const;
    return [
      ...screensIn(menu),
      ...tabs.map((tab): Screen => ({ ...tab, inside: t.core.settings, icon: "gear", color: "teal" })),
      { ...mine, path: MY_PROFILE_PAGE, label: t.members.absence.myProfile },
      ...(opensApiAccess(can) || tenant.has_connections
        ? [{ path: API_ACCESS_PAGE, label: t.access.title, icon: "key", color: "blue" } as const]
        : []),
    ];
    // `can` only says what the tenant has.
    // oxlint-disable-next-line react/exhaustive-deps
  }, [menu, tenant, production]);
}

export function Search({ menu, modules }: { menu: Branch[]; modules: ScreenModule[] }) {
  const [isOpen, setOpen] = useState(false);
  const screens = useScreens(menu);
  const { path } = useTenant();
  const navigate = useNavigate();
  useOpenedNoted(modules);
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (!opens(event)) return;
      // Before the browser, and before the editor that has the same key.
      event.preventDefault();
      event.stopPropagation();
      setOpen(true);
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, []);
  return (
    <>
      <button
        type="button"
        className="search-open"
        aria-haspopup="dialog"
        aria-keyshortcuts="Control+K Alt+K Meta+K"
        onClick={() => setOpen(true)}
      >
        <Icon name="search" />
        <span className="grow">{t.search.open}</span>
        <kbd aria-hidden="true">{isMac() ? "⌘ K" : "Ctrl K"}</kbd>
      </button>
      {isOpen && (
        <SearchWindow
          screens={screens}
          modules={modules}
          onClose={() => setOpen(false)}
          onOpen={(to) => {
            setOpen(false);
            // The page that is left asks first about what is not saved.
            void navigate(path(to));
          }}
        />
      )}
    </>
  );
}
