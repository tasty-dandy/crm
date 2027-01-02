/** A value that only tells its last characters, with the whole one on demand. */
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { createContext, useContext, useState } from "react";
import type { Field } from "../../api/types/Field.ts";
import type { ScreenAction } from "../../api/types/ScreenAction.ts";
import type { ValueToShow } from "../../api/types/ValueToShow.ts";
import type { WholeValue } from "../../api/types/WholeValue.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { ErrorNote } from "../../ui/controls.tsx";

interface Record {
  kind: { name: string; one: string };
  id: string;
  /** Nothing if the person can see none of its values. */
  reveal: ScreenAction | undefined;
}

/** The record whose page is shown, as it is now. */
export const MaskedIn = createContext<Record | null>(null);

/** The row of a linked table that has the value, if it is not the record itself. `null`: unknown. */
export const MaskedRow = createContext<string | null | undefined>(undefined);

/** Given for this screen only: nothing keeps it once the person leaves. */
export function Masked({ field, text }: { field: Field; text: string }) {
  const record = useContext(MaskedIn);
  const row = useContext(MaskedRow);
  return record?.reveal && row !== null ? (
    <OfRecord {...{ field, text, record, row }} reveal={record.reveal} />
  ) : (
    text
  );
}

function OfRecord({
  field,
  text,
  record,
  reveal,
  row,
}: {
  field: Field;
  text: string;
  record: Record;
  reveal: ScreenAction;
  row: string | undefined;
}) {
  const { tenant, api, perform } = useTenant();
  const seen = useQuery({
    queryKey: [tenant.id, "masked", "seen", tenant.permissions],
    queryFn: () => api<string[]>("GET", "/schemas/masked/seen"),
  });
  const { kind, id } = record;
  if (!seen.data?.includes(field.id)) return text;
  const show = () => {
    const asked: ValueToShow = { field: field.id, ...(row && { row }) };
    const path = `/schemas/masked/${encodeURIComponent(kind.one)}/${id}/reveal`;
    return perform<WholeValue>(reveal, "POST", path, asked);
  };
  return <OnDemand {...{ text, reveal, show }} name={named(field.labels)} told={[kind.name, id, "history"]} />;
}

/** With a button that asks for the whole value. */
export function OnDemand({
  text,
  name,
  reveal,
  show: ask,
  told,
}: {
  text: string;
  /** Of the field. */
  name: string;
  reveal: ScreenAction;
  show: () => Promise<WholeValue>;
  /** What tells that someone had it, as it is read. */
  told: string[];
}) {
  const { tenant } = useTenant();
  const queryClient = useQueryClient();
  const [whole, setWhole] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const show = useMutation({
    // Not kept with the answers of the server.
    mutationFn: async () => setWhole((await ask()).value),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: [tenant.id, ...told] }),
  });
  const words = t.schemas.masked;
  const button = (label: string, onClick: () => void) => (
    <button type="button" className="link" aria-label={`${label} · ${name}`} onClick={onClick}>
      {label}
    </button>
  );
  if (whole === null) {
    return (
      <>
        <span className="masked">
          {text} {button(named(reveal.names), () => !show.isPending && show.mutate())}
        </span>
        {show.error && <ErrorNote error={show.error} />}
      </>
    );
  }
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(whole);
      setCopied(true);
    } catch {
      // Not allowed by the browser: it can still be selected.
    }
  };
  return (
    <span className="masked">
      <span>{whole}</span> {button(words.copy, () => void copy())}{" "}
      {button(words.hide, () => {
        setWhole(null);
        setCopied(false);
      })}{" "}
      <output className="muted">{copied && words.copied}</output>
    </span>
  );
}
