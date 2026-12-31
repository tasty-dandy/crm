import { useContext } from "react";
import { Link } from "react-router";
import type { Usage } from "../api/types/Usage.ts";
import { named } from "../i18n/names.ts";
import { Modules } from "./module.ts";
import { useTenant } from "./tenant.ts";

/** The settings that rely on another one. Each leads to its own page. */
export function Uses({ uses }: { uses: Usage[] }) {
  const modules = useContext(Modules);
  const { path } = useTenant();
  return (
    <ul className="stack tight">
      {uses.map(({ object, id, labels }) => {
        const look = modules.map(({ objects }) => objects?.[object]).find(Boolean);
        const to = look?.path?.(id);
        return (
          <li key={object + id}>
            {to ? <Link to={path(to)}>{named(labels)}</Link> : named(labels)}
          </li>
        );
      })}
    </ul>
  );
}
