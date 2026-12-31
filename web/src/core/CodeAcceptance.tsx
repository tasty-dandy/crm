/** The code of a company only runs in its production once an administrator has read and accepted it. */
import { useState } from "react";
import type { AskedRight } from "../api/types/AskedRight.ts";
import type { NewCode } from "../api/types/NewCode.ts";
import { t } from "../i18n/index.ts";
import { named } from "../i18n/names.ts";
import { enumeration } from "../i18n/words.ts";
import { Code } from "../ui/code/index.tsx";
import { Button, Checkbox } from "../ui/controls.tsx";

/** A form also has the services that it ticked called. */
const rightName = ({ key, names }: AskedRight) =>
  key.startsWith("service:") ? t.services.toCall(named(names)) : named(names);

export function CodeAcceptance({
  code,
  accepted,
  onAccept,
}: {
  code: NewCode;
  accepted: boolean;
  onAccept: (accepted: boolean) => void;
}) {
  const [open, setOpen] = useState(false);
  const { files, before, rights } = code;
  const added = before ? rights.filter((right) => right.new) : [];
  const names = [...new Set([...Object.keys(files), ...Object.keys(before ?? {})])];
  // Only what someone has to read again.
  const changed = names.filter((name) => !before || files[name] !== before[name]);
  const shown = changed.length > 0 ? changed : names;
  const name = named(code.labels);
  return (
    <section className="card stack" aria-label={name}>
      <div>
        <h2>{t.forms.contains(named(code.module))}</h2>
        <p className="muted">{t.forms.containsHelp}</p>
      </div>
      <div className="row apart">
        <strong>{name}</strong>
        <Button aria-expanded={open} onClick={() => setOpen(!open)}>
          {open ? t.forms.hideCode : before ? t.forms.seeChanges : t.forms.seeCode}
        </Button>
      </div>
      {open && (
        <div className="stack tight">
          {shown.map((file) => (
            <div key={file} className="stack tight">
              <h3>{file in files ? file : t.forms.removed(file)}</h3>
              <Code
                label={t.forms.code(file)}
                value={files[file] ?? ""}
                {...(before && file in before && { before: before[file] })}
                {...(before && !(file in before) && { before: "" })}
              />
            </div>
          ))}
        </div>
      )}
      <div>
        {rights.length === 0 ? (
          <p>{t.forms.canNothing}</p>
        ) : (
          <>
            <p>{t.forms.can}</p>
            <ul className="bullets">
              {rights.map((right) => (
                <li key={right.key}>{rightName(right)}</li>
              ))}
            </ul>
          </>
        )}
        <p className="muted">{t.forms.never}</p>
      </div>
      {added.length > 0 && (
        <p className="banner warm">
          {t.forms.asksMore(
            enumeration(
              added.map((right) => {
                const said = rightName(right);
                return said.charAt(0).toLocaleLowerCase() + said.slice(1);
              }),
            ),
          )}
        </p>
      )}
      <Checkbox label={t.forms.accept} checked={accepted} onChange={onAccept} />
    </section>
  );
}
