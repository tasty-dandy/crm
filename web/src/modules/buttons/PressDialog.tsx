/**
 * What a button asks before it does something: whether the person is sure, or the fields that
 * they fill in. One window at most.
 */
import { useRef, useState } from "react";
import type { Field } from "../../api/types/Field.ts";
import type { JsonValue } from "../../api/types/serde_json/JsonValue.ts";
import { t } from "../../i18n/index.ts";
import { problemOf } from "../../i18n/messages.ts";
import { Button, Dialog, ErrorNote, LoadFailure, Loading } from "../../ui/controls.tsx";
import { useFocusOnRefusal } from "../records/Refusal.tsx";
import { ExtendedInput } from "../schemas/ExtendedInput.tsx";
import { useSchemas } from "../schemas/queries.ts";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { draftsOf, valuesOf } from "../schemas/values.ts";

interface Props {
  /** What the button says. */
  name: string;
  /** What it asks. */
  question: string | null;
  error: unknown;
  busy: boolean;
  onGo: (values: { [key: string]: JsonValue }) => void;
  onClose: () => void;
}

export function PressDialog({ asks = [], ...props }: Props & { asks?: Field[] }) {
  return asks.length > 0 ? <ForFields {...props} asks={asks} /> : <Sure {...props} />;
}

function Sure({ name, question, error, busy, onGo, onClose }: Props) {
  return (
    <Dialog title={t.buttons.sure} onClose={onClose}>
      {question && <p>{question}</p>}
      <ErrorNote error={error} />
      <div className="row">
        <Button primary writes busy={busy} onClick={() => onGo({})}>
          {name}
        </Button>
        <Button onClick={onClose}>{t.common.cancel}</Button>
      </div>
    </Dialog>
  );
}

function ForFields(props: Props & { asks: Field[] }) {
  const schemas = useSchemas();
  if (schemas.data) return <Fields {...props} schemas={schemas.data} />;
  return (
    <Dialog title={props.name} onClose={props.onClose}>
      {schemas.error ? (
        <LoadFailure error={schemas.error} retry={() => void schemas.refetch()} />
      ) : (
        <Loading />
      )}
    </Dialog>
  );
}

const PATH = "extended";

function Fields({
  name,
  question,
  asks,
  schemas,
  error,
  busy,
  onGo,
  onClose,
}: Props & { asks: Field[]; schemas: ExtendedSchema[] }) {
  const [drafts, setDrafts] = useState(() => draftsOf(asks, {}, schemas));
  const form = useRef<HTMLFormElement>(null);
  useFocusOnRefusal(error, form);
  // Told next to the field to blame.
  const placed = asks.some(({ key }) => problemOf(error, `${PATH}.${key}`));
  return (
    <Dialog title={name} onClose={onClose}>
      <form
        ref={form}
        noValidate
        className="stack tight"
        onSubmit={(event) => {
          event.preventDefault();
          if (!busy) onGo(valuesOf(asks, drafts, schemas));
        }}
      >
        {question && <p>{question}</p>}
        <ExtendedInput
          fields={asks}
          drafts={drafts}
          onChange={setDrafts}
          schemas={schemas}
          error={error}
          path={PATH}
        />
        {!placed && <ErrorNote error={error} />}
        <div className="row">
          <Button type="submit" primary busy={busy}>
            {name}
          </Button>
          <Button onClick={onClose}>{t.common.cancel}</Button>
        </div>
      </form>
    </Dialog>
  );
}
