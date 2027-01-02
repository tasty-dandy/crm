/** What a form asks, and what becomes of the answers. */
import { useId } from "react";
import { CULTURES } from "../../api/types/catalogue.ts";
import type { Language } from "../../api/types/Language.ts";
import type { PublicFormField } from "../../api/types/PublicFormField.ts";
import type { PublicFormInput } from "../../api/types/PublicFormInput.ts";
import type { PublicFormObject } from "../../api/types/PublicFormObject.ts";
import type { PublicFormQuestion } from "../../api/types/PublicFormQuestion.ts";
import { languagesOf } from "../../core/languages.ts";
import { useTenant } from "../../core/tenant.ts";
import { languageOf, t } from "../../i18n/index.ts";
import { problemOf } from "../../i18n/messages.ts";
import { named } from "../../i18n/names.ts";
import { capital, enumeration, languageName } from "../../i18n/words.ts";
import { Button, Checkbox, Radios, Select, TextInput } from "../../ui/controls.tsx";
import { texts as shownTexts } from "../../publicForm/texts.ts";
import {
  aboutObject,
  freeFields,
  lackingIn,
  languagesIn,
  moved,
  withQuestion,
  written,
} from "./draft.ts";
import { LanguageTexts } from "./LanguageTexts.tsx";
import { PresetValue } from "./PresetValue.tsx";

const ALL = [...new Set(CULTURES.map(languageOf))];

interface EditorProps {
  draft: PublicFormInput;
  setDraft: (draft: PublicFormInput) => void;
  objects: PublicFormObject[];
  /** A new one also needs a name in English, for its key. */
  isNew: boolean;
  readOnly: boolean;
  error: unknown;
}

export function Editor({ draft, setDraft, objects, isNew, readOnly, error }: EditorProps) {
  const texts = t.publicForms;
  const { tenant } = useTenant();
  const names = languagesOf(tenant);
  const own = names[0];
  const languages = languagesIn(own, draft);
  const titles: Language[] = [...new Set([own, ...(isNew ? (["en"] as const) : []), ...names, ...languages])];
  const object = objects.find((one) => one.object === draft.object);
  const fields = object?.fields ?? [];
  const change = (changes: Partial<PublicFormInput>) => setDraft({ ...draft, ...changes });
  const shared = { languages, error, readOnly };
  const lacking = object ? lackingIn(fields, draft) : [];
  return (
    <>
      <section className="card stack" aria-label={texts.what}>
        <LanguageTexts
          {...shared}
          languages={titles}
          label={texts.name}
          help={isNew ? texts.nameHelp : texts.nameShown}
          required={isNew ? [own, "en"] : [own]}
          at="labels"
          value={draft.labels}
          onChange={(labels) => change({ labels })}
        />
        <div className="public-form-pair">
          <Select
            label={texts.object}
            help={texts.objectHelp}
            error={problemOf(error, "object")}
            disabled={readOnly}
            value={draft.object}
            options={[
              ...(object ? [] : [{ value: draft.object, label: t.objects.choose }]),
              ...objects.map((one) => ({ value: one.object, label: named(one.labels) })),
            ]}
            onChange={(name) => {
              const to = objects.find((one) => one.object === name);
              if (to) setDraft(aboutObject(draft, to));
            }}
          />
          <Select
            label={texts.rule}
            help={
              draft.rule
                ? texts.ruleHelp
                : object?.rules.length === 0
                  ? texts.noRuleYet
                  : texts.withoutRule
            }
            error={problemOf(error, "rule")}
            disabled={readOnly}
            value={draft.rule ?? ""}
            options={[
              ...(object?.rules ?? []).map(({ key, labels }) => ({ value: key, label: named(labels) })),
              { value: "", label: texts.noRule },
            ]}
            onChange={(rule) => change({ rule: rule || null })}
          />
        </div>
      </section>

      <section className="card stack" aria-label={texts.questions}>
        <h2>{texts.questions}</h2>
        {lacking.length > 0 && (
          <p className="banner warm">
            {texts.lacking(enumeration(lacking.map(({ labels }) => named(labels))))}
          </p>
        )}
        <ol className="stack">
          {draft.questions.map((question, rank) => (
            <li key={question.field}>
              <QuestionCard
                {...shared}
                question={question}
                field={fields.find(({ field }) => field === question.field)}
                rank={rank}
                last={rank === draft.questions.length - 1}
                onChange={(changes) => setDraft(withQuestion(draft, rank, changes))}
                onMove={(by) => change({ questions: moved(draft.questions, rank, by) })}
                onRemove={() => change({ questions: draft.questions.filter((one) => one !== question) })}
              />
            </li>
          ))}
        </ol>
        {!readOnly && object && (
          <AddField
            label={texts.addQuestion}
            fields={freeFields(fields, draft)}
            onAdd={({ field, needed }) =>
              change({ questions: [...draft.questions, { field, required: needed }] })
            }
          />
        )}
      </section>

      <section className="card stack" aria-label={texts.presets}>
        <h2>{texts.presets}</h2>
        <p className="muted">{texts.presetsHelp}</p>
        {Object.entries(draft.presets).map(([key, value]) => {
          const field = fields.find((one) => one.field === key);
          const problem = problemOf(error, `presets.${key}`);
          const without = Object.fromEntries(
            Object.entries(draft.presets).filter(([other]) => other !== key),
          );
          return (
            <div key={key} className="public-form-preset">
              <div className="grow">
                {field ? (
                  <PresetValue
                    {...{ field, value, readOnly }}
                    error={problem}
                    onChange={(given) => change({ presets: { ...draft.presets, [key]: given } })}
                  />
                ) : (
                  <p className="error">{texts.fieldGone(key)}</p>
                )}
              </div>
              {!readOnly && (
                <Button
                  aria-label={t.common.removeThis(field ? named(field.labels) : key)}
                  onClick={() => change({ presets: without })}
                >
                  {t.common.remove}
                </Button>
              )}
            </div>
          );
        })}
        {!readOnly && object && (
          <AddField
            label={texts.addPreset}
            fields={freeFields(fields, draft)}
            onAdd={({ field, type, multiple }) => {
              const value = type === "boolean" ? true : multiple ? [] : "";
              change({ presets: { ...draft.presets, [field]: value } });
            }}
          />
        )}
      </section>

      <AfterSending {...shared} draft={draft} change={change} />

      <section className="card stack" aria-label={texts.agreement}>
        <h2>{texts.agreement}</h2>
        <Checkbox
          label={texts.askConsent}
          help={texts.consentHelp}
          disabled={readOnly}
          checked={Boolean(draft.consent)}
          onChange={(is) => change({ consent: is ? { text: {}, required: true } : null })}
        />
        {draft.consent && (
          <>
            <LanguageTexts
              {...shared}
              long
              required={languages.slice(0, 1)}
              label={texts.consentText}
              at="consent.text"
              value={draft.consent.text}
              onChange={(text) => change({ consent: { text, required: draft.consent!.required } })}
            />
            <Checkbox
              label={texts.consentRequired}
              disabled={readOnly}
              checked={draft.consent.required}
              onChange={(required) => change({ consent: { text: draft.consent!.text, required } })}
            />
          </>
        )}
        <Checkbox
          label={texts.campaign}
          help={texts.campaignHelp}
          disabled={readOnly}
          checked={draft.campaign}
          onChange={(campaign) => change({ campaign })}
        />
      </section>

      <section className="card stack" aria-label={texts.languages}>
        <h2>{texts.languages}</h2>
        <p className="muted">{texts.languagesHelp(languageName(own))}</p>
        <div className="row">
          {ALL.filter((language) => language !== own).map((language) => (
            <Checkbox
              key={language}
              label={capital(languageName(language))}
              disabled={readOnly}
              checked={draft.languages.includes(language)}
              onChange={(is) =>
                change({
                  languages: is
                    ? [...draft.languages, language]
                    : draft.languages.filter((one) => one !== language),
                })
              }
            />
          ))}
        </div>
      </section>
    </>
  );
}

interface Shared {
  languages: Language[];
  error: unknown;
  readOnly: boolean;
}

function QuestionCard({
  question,
  field,
  rank,
  last,
  onChange,
  onMove,
  onRemove,
  ...shared
}: Shared & {
  question: PublicFormQuestion;
  /** Nothing when it is gone since. */
  field: PublicFormField | undefined;
  rank: number;
  last: boolean;
  onChange: (changes: Partial<PublicFormQuestion>) => void;
  onMove: (by: -1 | 1) => void;
  onRemove: () => void;
}) {
  const texts = t.publicForms;
  const name = field ? named(field.labels) : question.field;
  const problem = problemOf(shared.error, `questions[${rank}].field`);
  const { readOnly } = shared;
  return (
    <fieldset className="stack tight public-form-question">
      <legend>{name}</legend>
      {!field && <p className="error">{texts.fieldGone(question.field)}</p>}
      {problem && <p className="error">{problem}</p>}
      <div className="row apart">
        <Checkbox
          label={t.common.required}
          disabled={readOnly}
          checked={question.required}
          onChange={(required) => onChange({ required })}
        />
        {!readOnly && (
          <div className="row">
            <Button idle={rank === 0} aria-label={texts.up(name)} title={texts.up(name)} onClick={() => onMove(-1)}>
              ↑
            </Button>
            <Button idle={last} aria-label={texts.down(name)} title={texts.down(name)} onClick={() => onMove(1)}>
              ↓
            </Button>
            <Button aria-label={t.common.removeThis(name)} onClick={onRemove}>
              {t.common.remove}
            </Button>
          </div>
        )}
      </div>
      <details open={Boolean(question.labels ?? question.help) || undefined}>
        <summary>{texts.words}</summary>
        <div className="stack">
          <LanguageTexts
            {...shared}
            label={texts.question}
            at={`questions[${rank}].labels`}
            value={question.labels ?? {}}
            placeholder={(language) => field?.labels[language] ?? name}
            onChange={(labels) => onChange({ labels: written(labels) })}
          />
          <LanguageTexts
            {...shared}
            label={texts.help}
            at={`questions[${rank}].help`}
            value={question.help ?? {}}
            onChange={(help) => onChange({ help: written(help) })}
          />
        </div>
      </details>
    </fieldset>
  );
}

function AfterSending({
  draft,
  change,
  ...shared
}: Shared & { draft: PublicFormInput; change: (changes: Partial<PublicFormInput>) => void }) {
  const texts = t.publicForms;
  const toPage = draft.page !== null && draft.page !== undefined;
  return (
    <section className="card stack" aria-label={texts.after}>
      <h2>{texts.after}</h2>
      <Radios<"message" | "page">
        label={texts.visitorSees}
        value={toPage ? "page" : "message"}
        onChange={(to) => change(to === "page" ? { page: "", thanks: null } : { page: null })}
        options={[
          { value: "message", label: texts.aMessage, disabled: shared.readOnly },
          { value: "page", label: texts.aPage, disabled: shared.readOnly },
        ]}
      />
      {toPage ? (
        <TextInput
          label={texts.page}
          help={texts.pageHelp}
          type="url"
          required
          readOnly={shared.readOnly}
          placeholder="https://www.example.com"
          error={problemOf(shared.error, "page")}
          value={draft.page ?? ""}
          onChange={(page) => change({ page })}
        />
      ) : (
        <LanguageTexts
          {...shared}
          long
          label={texts.message}
          at="thanks"
          placeholder={(language) => shownTexts[language].thanks}
          value={draft.thanks ?? {}}
          onChange={(thanks) => change({ thanks: written(thanks) })}
        />
      )}
      <LanguageTexts
        {...shared}
        long
        label={texts.whenClosed}
        at="closed"
        placeholder={(language) => shownTexts[language].closed}
        value={draft.closed ?? {}}
        onChange={(closed) => change({ closed: written(closed) })}
      />
    </section>
  );
}

/** Chosen, it is added at once. */
function AddField({
  label,
  fields,
  onAdd,
}: {
  label: string;
  fields: PublicFormField[];
  onAdd: (field: PublicFormField) => void;
}) {
  const id = useId();
  if (fields.length === 0) return null;
  return (
    <Select
      key={id}
      label={label}
      value=""
      options={[
        { value: "", label: t.objects.choose },
        ...fields.map(({ field, labels }) => ({ value: field, label: named(labels) })),
      ]}
      onChange={(chosen) => {
        const field = fields.find((one) => one.field === chosen);
        if (field) onAdd(field);
      }}
    />
  );
}
