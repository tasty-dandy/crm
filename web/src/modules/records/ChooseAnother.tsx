import { useQueryClient } from "@tanstack/react-query";
import { type ReactNode, useRef, useState } from "react";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { Button, Dialog } from "../../ui/controls.tsx";
import type { ExtendedSchema } from "../schemas/schema.ts";
import type { DraftObject } from "../schemas/values.ts";
import { draftOf, inputOf, type RecordDraft } from "./form.ts";
import { type AnyRecord, propertiesOf, type RecordKind } from "./kind.ts";
import { useSave } from "./queries.ts";
import { Refusal, useFocusOnRefusal } from "./Refusal.tsx";

interface Tools<Key extends string> {
  draft: RecordDraft<Key>;
  set: (key: Key, value: string) => void;
  setExtended: (extended: DraftObject) => void;
  /** Answer of the server. */
  error: unknown;
}

/** Only the field whose value was withdrawn. The rest of the record is saved as it is. */
export function ChooseAnother<Key extends string>({
  kind,
  record,
  schemas,
  label,
  onClose,
  children,
}: {
  kind: RecordKind<Key>;
  record: AnyRecord;
  schemas: ExtendedSchema[];
  /** Of the field. */
  label: string;
  onClose: () => void;
  children: (tools: Tools<Key>) => ReactNode;
}) {
  const { tenant } = useTenant();
  const queryClient = useQueryClient();
  const fields = propertiesOf(kind, schemas);
  // As it was when this opened, even if it is read again meanwhile.
  const [base] = useState(record);
  const [draft, setDraft] = useState(() => draftOf(kind, base, fields, schemas));
  const form = useRef<HTMLFormElement>(null);
  const save = useSave(kind, base.id, onClose);
  useFocusOnRefusal(save.error, form);
  return (
    <Dialog title={label} onClose={onClose}>
      <form
        ref={form}
        noValidate
        className="stack tight"
        onSubmit={(event) => {
          event.preventDefault();
          if (save.isPending) return;
          save.mutate(
            { version: base.version, input: inputOf(kind, draft, fields, schemas) },
            // Someone else may have changed it: opened again, it starts from there.
            {
              onError: () =>
                void queryClient.invalidateQueries({ queryKey: [tenant.id, kind.name] }),
            },
          );
        }}
      >
        {children({
          draft,
          set: (key, value) => setDraft({ ...draft, [key]: value }),
          setExtended: (extended) => setDraft({ ...draft, extended }),
          error: save.error,
        })}
        <Refusal kind={kind} error={save.error} fields={fields} />
        <div className="row">
          <Button type="submit" primary busy={save.isPending}>
            {t.common.save}
          </Button>
          <Button onClick={onClose}>{t.common.cancel}</Button>
        </div>
      </form>
    </Dialog>
  );
}
