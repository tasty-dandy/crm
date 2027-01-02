/**
 * What is set of every button, on a widget or at a step of a workflow: whether it asks first.
 * Who can press it is told by its event, except at a step.
 */
import { useId } from "react";
import type { TextPart } from "../../api/types/TextPart.ts";
import { useRoles } from "../../core/queries.ts";
import { roleName } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { Checkbox, ErrorNote } from "../../ui/controls.tsx";
import { Composer, type Insertable } from "../workflows/Composer.tsx";
import "./buttons.css";

/** What the settings keep of it. */
export interface Rules {
  confirm: boolean;
  question: TextPart[];
  /** Their ids. Not given for a widget. */
  roles?: string[];
}

export function ButtonRules({
  rules: { confirm, question, roles },
  insertables,
  asks = false,
  readOnly,
  problem,
  onChange,
}: {
  rules: Rules;
  /** What the question can show of the record. */
  insertables: Insertable[];
  /** It already opens a window, where people fill something in. */
  asks?: boolean;
  readOnly: boolean;
  /** Why the server refuses a part of it: « question[1] ». */
  problem: (path: string) => string | null;
  onChange: (more: Partial<Rules>) => void;
}) {
  const texts = t.buttons;
  const title = useId();
  return (
    <section className="card stack" aria-labelledby={title}>
      <h2 id={title}>{roles ? texts.rules : texts.confirmation}</h2>
      <Checkbox
        label={texts.confirm}
        checked={confirm}
        disabled={readOnly}
        help={asks ? texts.confirmWithFields : texts.confirmHelp}
        onChange={(confirm) => onChange({ confirm })}
      />
      {confirm && (
        <Composer
          label={texts.question}
          parts={question}
          insertables={insertables}
          readOnly={readOnly}
          problem={(part) => problem(`question${part}`)}
          onChange={(question) => onChange({ question })}
        />
      )}
      {roles && <Roles {...{ roles, readOnly, problem, onChange }} />}
    </section>
  );
}

function Roles({
  roles,
  readOnly,
  problem,
  onChange,
}: {
  roles: string[];
  readOnly: boolean;
  problem: (path: string) => string | null;
  onChange: (more: Partial<Rules>) => void;
}) {
  const texts = t.buttons;
  const who = useId();
  const all = useRoles();
  // The administrators always can.
  const known = (all.data ?? []).filter(({ is_admin }) => !is_admin);
  const gone = all.data ? roles.filter((id) => known.every((role) => role.id !== id)) : [];
  const refused = roles.map((_, rank) => problem(`roles[${rank}]`)).find(Boolean) ?? problem("roles");
  const give = (role: string, given: boolean) =>
    onChange({ roles: given ? [...roles, role] : roles.filter((one) => one !== role) });
  return (
    <fieldset className="button-roles" aria-describedby={who} disabled={readOnly}>
      <legend>{texts.who}</legend>
      <p id={who} className="muted">
        {texts.whoHelp}
      </p>
      {known.map((role) => (
        <Checkbox
          key={role.id}
          label={roleName(role)}
          checked={roles.includes(role.id)}
          onChange={(given) => give(role.id, given)}
        />
      ))}
      {gone.map((id) => (
        <Checkbox
          key={id}
          label={texts.unknownRole}
          help={texts.unknownRoleHelp}
          checked
          onChange={() => give(id, false)}
        />
      ))}
      {refused && <p className="error">{refused}</p>}
      <ErrorNote error={all.error} />
    </fieldset>
  );
}
