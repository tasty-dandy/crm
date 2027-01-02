import { useId } from "react";
import type { Labels } from "../../api/types/Labels.ts";
import type { Language } from "../../api/types/Language.ts";
import { t } from "../../i18n/index.ts";
import { problemOf } from "../../i18n/messages.ts";
import { languageName } from "../../i18n/words.ts";
import { Labeled, TextInput } from "../../ui/controls.tsx";

/** A text that visitors read, in each language of the form: that of the company comes first. */
export function LanguageTexts({
  label,
  help,
  languages,
  value,
  placeholder,
  onChange,
  at,
  error,
  long = false,
  required = [],
  readOnly,
}: {
  label: string;
  help?: string;
  languages: Language[];
  value: Labels;
  /** What is shown when nothing is written. */
  placeholder?: ((language: Language) => string) | undefined;
  onChange: (labels: Labels) => void;
  /** Where the server has it, such as `thanks`. */
  at: string;
  error: unknown;
  long?: boolean;
  /** Where something has to be written. */
  required?: Language[];
  readOnly: boolean;
}) {
  const id = useId();
  return languages.map((language, rank) => {
    const shared = {
      label: languages.length > 1 ? t.common.inLanguage(label, languageName(language)) : label,
      ...(rank === 0 && help && { help }),
      error: problemOf(error, `${at}.${language}`),
      optional: !required.includes(language),
    };
    const text = value[language] ?? "";
    const change = (written: string) => onChange({ ...value, [language]: written });
    if (!long) {
      return (
        <TextInput
          key={id + language}
          {...shared}
          lang={language}
          readOnly={readOnly}
          required={required.includes(language)}
          placeholder={placeholder?.(language)}
          value={text}
          onChange={change}
        />
      );
    }
    return (
      <Labeled key={id + language} {...shared}>
        {(attributes) => (
          <textarea
            {...attributes}
            rows={2}
            required={required.includes(language)}
            lang={language}
            readOnly={readOnly}
            placeholder={placeholder?.(language)}
            value={text}
            onChange={(event) => change(event.target.value)}
          />
        )}
      </Labeled>
    );
  });
}
