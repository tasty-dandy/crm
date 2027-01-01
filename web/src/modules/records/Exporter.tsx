import { useQuery } from "@tanstack/react-query";
import { useId, useState } from "react";
import { ApiError } from "../../api/error.ts";
import type { Export } from "../../api/types/Export.ts";
import type { ExportInput } from "../../api/types/ExportInput.ts";
import { useAction } from "../../api/useAction.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { textOf } from "../../i18n/messages.ts";
import { named } from "../../i18n/names.ts";
import type { Reason } from "../../i18n/words.ts";
import { Button, Checkbox, Dialog, ErrorNote } from "../../ui/controls.tsx";
import { saveFile } from "../../ui/files.ts";
import { WIDGETS } from "./queries.ts";

interface Props {
  /** Of what it shows, with all that was asked of it. */
  address: string;
  /** Type of the records, on the server. They are read again together. */
  kind?: string;
  /** What it is called. */
  name: string;
}

/** Gives all that a list or a table shows, in a file. Nothing for who has no right to it. */
export function Exporter(props: Props) {
  return useTenant().can("views.export") ? <Exporting {...props} /> : null;
}

function Exporting({ address, kind = WIDGETS, name }: Props) {
  const { tenant, api, perform } = useTenant();
  const [asking, setAsking] = useState(false);
  const why = useId();
  const offer = useQuery({
    queryKey: [tenant.id, kind, "export", address],
    queryFn: () => api<Export>("GET", address),
  });
  const save = useAction({
    mutationFn: (input: ExportInput) => {
      const file = { file: true };
      return perform<Blob>(offer.data!.export, "POST", address, input, file);
    },
    onSuccess: (file) => saveFile(file, `${name}.xlsx`),
    onDone: () => setAsking(false),
    // Someone may have added or marked something since.
    onError: () => {
      setAsking(true);
      void offer.refetch();
    },
  });
  // What is wrong with the list is told by the list.
  if (!offer.data) return null;
  const { export: action, personal, too_many: tooMany } = offer.data;
  const off = action.off && textOf(action.off as Reason);
  return (
    <>
      <Button
        idle={Boolean(off)}
        busy={save.isPending}
        title={off ?? undefined}
        aria-describedby={off ? why : undefined}
        aria-label={`${named(action.names)}${t.common.colon}${name}`}
        onClick={() => {
          save.reset();
          if (tooMany || personal.length > 0) setAsking(true);
          else save.mutate({ keep: [] });
        }}
      >
        {named(action.names)}
      </Button>
      {off && (
        <span id={why} className="visually-hidden">
          {off}
        </span>
      )}
      {asking && (
        <Asking
          offer={offer.data}
          name={name}
          busy={save.isPending}
          error={save.error}
          onSave={(keep) => save.mutate({ keep })}
          onClose={() => setAsking(false)}
        />
      )}
    </>
  );
}

function Asking({
  offer: { personal, too_many: tooMany },
  name,
  busy,
  error,
  onSave,
  onClose,
}: {
  offer: Export;
  name: string;
  busy: boolean;
  error: unknown;
  onSave: (keep: string[]) => void;
  onClose: () => void;
}) {
  const texts = t.records.export;
  const [keep, setKeep] = useState<string[]>([]);
  const refused = tooMany as Reason | null;
  const tooLong =
    refused ?? (error instanceof ApiError && error.reason?.reason === "too_many_lines" && error.reason);
  return (
    <Dialog title={texts.title(name)} onClose={onClose}>
      {tooLong ? (
        <>
          <p className="banner alert">{textOf(tooLong)}</p>
          <p className="muted">{texts.tooManyHelp}</p>
        </>
      ) : (
        personal.length > 0 && (
          <>
            <p className="banner alert">{texts.personal(personal.length)}</p>
            <div className="stack tight">
              {personal.map(({ key, labels }) => (
                <Checkbox
                  key={key}
                  label={texts.keep(named(labels))}
                  checked={keep.includes(key)}
                  onChange={(kept) =>
                    setKeep(kept ? [...keep, key] : keep.filter((one) => one !== key))
                  }
                />
              ))}
            </div>
          </>
        )
      )}
      {!tooLong && <ErrorNote error={error} />}
      <div className="row end">
        <Button onClick={onClose}>{tooLong ? t.common.close : t.common.cancel}</Button>
        {!tooLong && (
          <Button primary busy={busy} onClick={() => onSave(keep)}>
            {busy ? texts.making : texts.download}
          </Button>
        )}
      </div>
    </Dialog>
  );
}
