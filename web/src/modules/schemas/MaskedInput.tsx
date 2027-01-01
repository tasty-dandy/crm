/** Another value for a masked field, typed without seeing the one it has. */
import type { Field } from "../../api/types/Field.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { Button, Labeled } from "../../ui/controls.tsx";

/** What the server tells in place of a value. Sent back, it changes nothing. */
const HIDDEN = "••••";

export const isMask = (field: Field, value: string) => field.masked && value.startsWith(HIDDEN);

interface Props {
  field: Field;
  /** What is told of the one it has. */
  mask: string;
  /** The mask, until something is typed. */
  value: string;
  onChange: (value: string) => void;
  labeled: { label: string; help: string | undefined; optional: boolean; error: string | null };
}

export function MaskedInput({ field, mask, value, onChange, labeled }: Props) {
  const words = t.schemas.masked;
  const cleared = value === "";
  const help = [cleared ? words.cleared : words.kept(mask), labeled.help].filter(Boolean).join(" ");
  const input = {
    value: value === mask ? "" : value,
    placeholder: words.another(named(field.labels)),
    autoComplete: "off",
    // Emptied again, the one it has stays.
    onChange: ({ target }: { target: { value: string } }) => onChange(target.value || mask),
  };
  return (
    <div className="stack tight">
      <Labeled {...labeled} help={help}>
        {(attributes) =>
          field.format === "multiline" ? (
            <textarea {...attributes} rows={5} {...input} />
          ) : (
            <input {...attributes} {...input} />
          )
        }
      </Labeled>
      {(cleared || !field.required) && (
        <div>
          <Button onClick={() => onChange(cleared ? mask : "")}>
            {cleared ? words.keep : words.clear}
          </Button>
        </div>
      )}
    </div>
  );
}
