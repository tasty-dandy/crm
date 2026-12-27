import type { Labels } from "../api/types/Labels.ts";
import type { Language } from "../api/types/Language.ts";
import type { TenantAccess } from "../api/types/TenantAccess.ts";
import { ApiError } from "../api/error.ts";
import { languageOf, t } from "../i18n/index.ts";
import { problemOf } from "../i18n/messages.ts";
import { languageName } from "../i18n/words.ts";
import { TextInput } from "../ui/controls.tsx";
import { useTenant } from "./tenant.ts";

/** Languages in which the tenant names things: its own one, then the others. */
export function languagesOf({ culture, cultures }: Pick<TenantAccess, "culture" | "cultures">) {
  return [...new Set([culture, ...cultures].map(languageOf))] as [Language, ...Language[]];
}

/**
 * A name given by the tenant. Only the one in its own language is required.
 * Those in languages closed since are kept, without being shown.
 */
export function NameInputs({
  label = t.common.name,
  help,
  placeholder,
  readOnly,
  value,
  onChange,
  error,
}: {
  label?: string;
  help?: string;
  placeholder?: string;
  readOnly?: boolean;
  value: Labels;
  onChange: (labels: Labels) => void;
  /** Answer of the server. */
  error: unknown;
}) {
  const [own, ...others] = languagesOf(useTenant().tenant);
  const input = (language: Language) => ({
    readOnly,
    value: value[language] ?? "",
    onChange: (name: string) => onChange({ ...value, [language]: name }),
    error: problemOf(error, `labels.${language}`),
  });
  return (
    <>
      <TextInput
        label={others.length > 0 ? t.common.inLanguage(label, languageName(own)) : label}
        help={help}
        placeholder={placeholder}
        required
        {...input(own)}
      />
      {others.map((language, index) => (
        <TextInput
          key={language}
          label={t.common.inLanguage(label, languageName(language))}
          // Once is enough.
          help={index === others.length - 1 ? t.common.untranslated(languageName(own)) : undefined}
          placeholder={value[own]}
          optional
          {...input(language)}
        />
      ))}
    </>
  );
}

/** Whether these inputs already tell what is wrong. */
export function isAboutNames(error: unknown, tenant: TenantAccess): boolean {
  const field = error instanceof ApiError ? error.field : null;
  return languagesOf(tenant).some((language) => field === `labels.${language}`);
}
