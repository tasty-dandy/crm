/** One record of a type, chosen among those that this person sees. */
import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { useState } from "react";
import type { LinkedRecord } from "../../api/types/LinkedRecord.ts";
import { useTenant } from "../../core/tenant.ts";
import { LINKS } from "../schemas/queries.ts";
import { type Choice, Chooser } from "./Picker.tsx";

/** At most what the server sends. */
const SHOWN = 10;

export function RecordChoice({
  target,
  chosen,
  onChoose,
  label,
  searchLabel,
  noMatch,
  none = noMatch,
  error = null,
}: {
  /** The table where they are found. */
  target: string;
  chosen: Choice | null;
  onChoose: (record: Choice | null) => void;
  label: string;
  searchLabel: string;
  noMatch: string;
  /** When there is not a single one. */
  none?: string;
  error?: string | null;
}) {
  const { tenant, api } = useTenant();
  const [search, setSearch] = useState("");
  const found = useQuery({
    queryKey: [tenant.id, LINKS, target, search, undefined],
    queryFn: () =>
      api<LinkedRecord[]>("GET", `/schemas/links/${target}?${new URLSearchParams({ search })}`),
    placeholderData: keepPreviousData,
    enabled: chosen === null,
  });
  return (
    <Chooser
      label={label}
      value={chosen}
      search={search}
      onSearch={setSearch}
      searchLabel={searchLabel}
      noMatch={search ? noMatch : none}
      found={found}
      choices={found.data?.map(({ id, name }) => ({ id, name }))}
      more={found.data?.length === SHOWN}
      onChange={onChoose}
      error={error}
    />
  );
}
