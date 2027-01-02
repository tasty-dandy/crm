/** Reads what the files of a record hold, with the rights of the person. */
import { useQuery } from "@tanstack/react-query";
import { createContext, useContext, useEffect, useState } from "react";
import type { StoredFile } from "../../../api/types/StoredFile.ts";
import { useTenant } from "../../../core/tenant.ts";
import { saveFile } from "../../../ui/files.ts";
import { MaskedRow } from "../Masked.tsx";
import { FILE, LINKS } from "../queries.ts";

/** Id of the record whose form is open. `null` for a new one. */
export const RecordIn = createContext<string | null>(null);

/** That of the record or of the row that the fields drawn there are about. `null`: unknown. */
export function useRow(): string | null {
  const record = useContext(RecordIn);
  const row = useContext(MaskedRow);
  return row === undefined ? record : row;
}

const contentOf = (id: string, part: Part) => `/schemas/files/${id}/${part}`;
type Part = "content" | "small";

/** An address of what it holds, only for this page: reading it needs the rights of the person. */
export function useFileUrl(id: string, part: Part, enabled = true) {
  const { tenant, api } = useTenant();
  const { data, error } = useQuery({
    queryKey: [tenant.id, LINKS, FILE, id, part],
    queryFn: () => api<Blob>("GET", contentOf(id, part), undefined, { file: true }),
    // What a file holds never changes. Big ones are not kept.
    staleTime: Infinity,
    ...(part === "content" && { gcTime: 0 }),
    retry: false,
    enabled,
  });
  const [url, setUrl] = useState<string | null>(null);
  useEffect(() => {
    if (!data) return;
    const made = URL.createObjectURL(data);
    // The browser makes it, and has to be told when to forget it.
    // oxlint-disable-next-line react/set-state-in-effect
    setUrl(made);
    return () => {
      URL.revokeObjectURL(made);
      setUrl(null);
    };
  }, [data]);
  return { url, error };
}

export function useDownload() {
  const { api } = useTenant();
  return async ({ id, name }: StoredFile) =>
    saveFile(await api<Blob>("GET", contentOf(id, "content"), undefined, { file: true }), name);
}
