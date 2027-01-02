import { type ReactNode, useId, useLayoutEffect, useRef, useState } from "react";
import { Line } from "./Line.tsx";
import type { Group, PropertyGridProps } from "./types.ts";
import "./property-grid.css";

/** Shows and changes the properties of what is selected. Holds no value itself. */
export function PropertyGrid({
  subject,
  title,
  kind,
  about,
  notice,
  groups,
  properties,
  values,
  onChange,
  errors,
  onSubmit,
  startsAt,
  form,
  actions,
  footer,
  texts,
  locale,
}: PropertyGridProps) {
  const id = useId();
  const heading = useRef<HTMLHeadingElement>(null);
  const [closed, setClosed] = useState<string[]>([]);

  const stray = properties.find((property) => !groups.some(({ key }) => key === property.group));
  if (stray) throw new Error(`property "${stray.key}": no group "${stray.group}"`);

  // A new error is never left inside a closed group.
  const [knownErrors, setKnownErrors] = useState(errors);
  if (errors !== knownErrors) {
    setKnownErrors(errors);
    setClosed(
      closed.filter(
        (group) => !properties.some(({ key, group: own }) => own === group && errors?.[key]),
      ),
    );
  }

  // The button that had the focus may be gone with the previous subject.
  const inside = useRef(false);
  const shown = useRef(subject);
  useLayoutEffect(() => {
    if (shown.current === subject) return;
    shown.current = subject;
    if (inside.current && document.activeElement === document.body) heading.current?.focus();
  }, [subject]);

  // After the title took it, if it did.
  const grid = useRef<HTMLElement>(null);
  useLayoutEffect(() => {
    if (!startsAt) return;
    const line = grid.current?.querySelector(`[data-property="${CSS.escape(startsAt)}"]`);
    line?.querySelector<HTMLElement>("input, select, textarea")?.focus({ preventScroll: true });
  }, [subject, startsAt]);

  const content = (
    <>
      <header className="pg-header">
        <div className="pg-heading">
          {kind && <p className="pg-kind">{kind}</p>}
          <h2 id={id} className="pg-title" ref={heading} tabIndex={-1}>
            {title}
          </h2>
        </div>
        {actions}
      </header>
      {about && <div className="pg-notice pg-state">{about}</div>}
      {/* Always there: a screen reader only tells what changes inside. */}
      <output>
        {notice && <span className={`pg-notice pg-${notice.tone}`}>{notice.text}</span>}
      </output>
      {groups.map((group) => (
        <Section
          key={group.key}
          group={group}
          open={!closed.includes(group.key)}
          onToggle={() =>
            setClosed(
              closed.includes(group.key)
                ? closed.filter((key) => key !== group.key)
                : [...closed, group.key],
            )
          }
        >
          {properties
            .filter((property) => property.group === group.key)
            .map((property) => (
              <Line
                // Nothing typed for a subject stays in the input of another.
                key={`${subject} ${property.key}`}
                property={property}
                value={values[property.key] ?? null}
                onChange={(value) => onChange?.(property.key, value)}
                error={errors?.[property.key]}
                texts={texts}
                locale={locale}
              />
            ))}
        </Section>
      ))}
      {footer && (
        // Never the same buttons as those of another subject: one would keep the focus.
        <div key={subject} className="pg-footer">
          {footer}
        </div>
      )}
    </>
  );

  return (
    // Only watches where the focus is.
    // oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions
    <section
      ref={grid}
      className="pg"
      aria-labelledby={id}
      onFocus={() => {
        inside.current = true;
      }}
      onBlur={(event) => {
        const next = event.relatedTarget;
        if (next && !event.currentTarget.contains(next)) inside.current = false;
      }}
    >
      {onSubmit ? (
        <form
          ref={form}
          // What is missing is told beside it, in the language of the person.
          noValidate
          className="pg-content"
          onSubmit={(event) => {
            event.preventDefault();
            const { submitter } = event.nativeEvent as SubmitEvent;
            onSubmit((submitter as HTMLButtonElement | null)?.value || undefined);
          }}
        >
          {content}
        </form>
      ) : (
        <div className="pg-content">{content}</div>
      )}
    </section>
  );
}

function Section({
  group: { label, help, note, rows },
  open,
  onToggle,
  children,
}: {
  group: Group;
  open: boolean;
  onToggle: () => void;
  children: ReactNode;
}) {
  const id = useId();
  return (
    <>
      <h3 className="pg-group">
        <button type="button" aria-expanded={open} aria-controls={id} onClick={onToggle}>
          {label}
        </button>
      </h3>
      <div id={id} hidden={!open}>
        {help && <p className="pg-help pg-about">{help}</p>}
        {children}
        {note !== undefined && (
          <output className={`pg-notice pg-note pg-${note.tone}`}>{note.text}</output>
        )}
        {rows?.items.length === 0 && <p className="pg-empty">{rows.empty}</p>}
        {rows && rows.items.length > 0 && (
          <ul className="pg-rows">
            {rows.items.map(({ key, label: name, detail, level = 0, highlighted }) => (
              <li key={key} aria-level={level + 1}>
                <button
                  type="button"
                  className={`pg-row pg-level-${Math.min(level, 4)}${highlighted ? " pg-new" : ""}`}
                  onClick={() => rows.onOpen(key)}
                >
                  <span className="pg-link">{name}</span>
                  {detail && <span className="pg-detail">{detail}</span>}
                </button>
              </li>
            ))}
          </ul>
        )}
        {rows?.add && (
          <p className="pg-add">
            <button type="button" className="pg-link" onClick={rows.add.onClick}>
              {rows.add.label}
            </button>
          </p>
        )}
      </div>
    </>
  );
}
