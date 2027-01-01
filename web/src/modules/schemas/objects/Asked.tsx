import type { ReactNode } from "react";
import type { ActionForm } from "../../../api/types/ActionForm.ts";
import { ErrorNote } from "../../../ui/controls.tsx";
import { useActionForm } from "./queries.ts";

/** Shows a grid once the server told what it asks. `path`: of what is made or changed. */
export function Asked({
  path,
  children,
}: {
  path: string;
  children: (form: ActionForm) => ReactNode;
}) {
  const { data, error } = useActionForm(path);
  return data ? children(data) : <ErrorNote error={error} />;
}
