import { useId, useRef } from "react";
import { t } from "../i18n/index.ts";
import { Button } from "../ui/controls.tsx";
import { Icon } from "../ui/Icon.tsx";

/** The list, with what is being typed. Several names can be pasted at once. */
export const withTyped = (names: string[], typed: string) => [
  ...new Set([...names, ...typed.toLowerCase().split(/[\s,;]+/).filter(Boolean)]),
];

/** The names that no company can take, one per line. */
export function ReservedNames({
  names,
  typed,
  onChange,
  error,
}: {
  names: string[];
  typed: string;
  onChange: (names: string[], typed: string) => void;
  error: string | null;
}) {
  const id = useId();
  const input = useRef<HTMLInputElement>(null);
  const add = () => {
    onChange(withTyped(names, typed), "");
    input.current?.focus();
  };
  return (
    <fieldset>
      <legend>
        {t.core.reservedNames} <span className="optional">{t.common.optional}</span>
      </legend>
      {names.length > 0 && (
        <ul className="stack tight">
          {names.map((name) => (
            <li key={name} className="row apart">
              <strong className="name">{name}</strong>
              <Button
                aria-label={t.common.removeThis(name)}
                onClick={() => {
                  onChange(names.filter((other) => other !== name), typed);
                  input.current?.focus();
                }}
              >
                {t.common.remove}
              </Button>
            </li>
          ))}
        </ul>
      )}
      <div className="reach-row">
        <input
          ref={input}
          aria-label={t.core.newReservedName}
          aria-describedby={id}
          aria-invalid={error ? true : undefined}
          placeholder={t.core.reservedNameExample}
          autoCapitalize="none"
          spellCheck={false}
          value={typed}
          onChange={(event) => onChange(names, event.target.value)}
          onKeyDown={(event) => {
            // Adds the name, rather than saving the page.
            if (event.key === "Enter" && typed.trim() && !event.nativeEvent.isComposing) {
              event.preventDefault();
              add();
            }
          }}
        />
        <Button idle={!typed.trim()} onClick={add}>
          <Icon name="plus" />
          {t.common.add}
        </Button>
      </div>
      <span id={id} className={error ? "error" : "help"}>
        {error ?? t.core.reservedNamesHelp}
      </span>
    </fieldset>
  );
}
