/** What a text gives for a record chosen as an example, as whoever looks sees this record. */
import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { useState } from "react";
import type { ComposedText } from "../../api/types/ComposedText.ts";
import type { ComposeInput } from "../../api/types/ComposeInput.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { messageOf, textOf } from "../../i18n/messages.ts";
import type { Reason } from "../../i18n/words.ts";
import { Button } from "../../ui/controls.tsx";
import type { Choice } from "../records/Picker.tsx";
import { RecordChoice } from "../records/RecordChoice.tsx";
import { WORKFLOWS } from "./queries.ts";

export interface ExampleRecord {
  /** Type of the records, and the table where they are found. */
  object: string;
  target: string;
  chosen: Choice | null;
  onChoose: (record: Choice | null) => void;
}

export function Example({
  record,
  input,
  nameOf,
}: {
  record: ExampleRecord;
  /** `null` as long as nothing can be tried. */
  input: ComposeInput | null;
  /** Of the information that a hole shows. */
  nameOf: (source: string) => string;
}) {
  const texts = t.workflows.texts;
  const [open, setOpen] = useState(false);
  if (!open && !record.chosen) {
    return (
      <div>
        <Button onClick={() => setOpen(true)}>{texts.tryOne}</Button>
      </div>
    );
  }
  return (
    <div className="composer-example">
      <RecordChoice
        {...record}
        label={texts.example}
        searchLabel={texts.findExample}
        noMatch={t.links.noMatch}
      />
      {record.chosen && (
        <output>
          {input ? (
            <Result object={record.object} id={record.chosen.id} input={input} nameOf={nameOf} />
          ) : (
            <span className="muted">{texts.notYet}</span>
          )}
        </output>
      )}
    </div>
  );
}

function Result({
  object,
  id,
  input,
  nameOf,
}: {
  object: string;
  id: string;
  input: ComposeInput;
  nameOf: (source: string) => string;
}) {
  const texts = t.workflows.texts;
  const { tenant, api } = useTenant();
  const tried = useQuery({
    queryKey: [tenant.id, "composed", object, id, input],
    queryFn: () =>
      api<ComposedText>("POST", `${WORKFLOWS}/compose/${encodeURIComponent(object)}/${id}`, input),
    placeholderData: keepPreviousData,
    // The record may have changed since.
    staleTime: 0,
    gcTime: 0,
    retry: false,
  });
  if (tried.error) return <span className="error">{messageOf(tried.error)}</span>;
  // It is told as the result will be.
  if (!tried.data) return <span className="muted">{t.common.loading}</span>;
  const { case: rank, unsure, parts, refused } = tried.data;
  const unknown = parts.flatMap((part) => ("unknown" in part ? [part.unknown] : []));
  return (
    <span className={`lines ${tried.isPlaceholderData ? "stale" : ""}`}>
      {input.fill.mode === "cases" && (
        <span className="muted">
          {rank === null ? texts.otherwise : texts.caseNumber(rank + 1)}
        </span>
      )}
      {unsure.length > 0 && <span>{texts.unsure(unsure.map((one) => one + 1))}</span>}
      {parts.length === 0 ? (
        <span className="muted">{texts.empty}</span>
      ) : (
        <strong className="composer-result">
          {parts.map((part, place) =>
            "text" in part ? (
              part.text
            ) : (
              // Parts have no identity of their own.
              // oxlint-disable-next-line react/no-array-index-key
              <span key={place} className="composer-unknown">
                {nameOf(part.unknown.source)}
              </span>
            ),
          )}
        </strong>
      )}
      {(["later", "hidden"] as const)
        .filter((why) => unknown.some((one) => one.why === why))
        .map((why) => (
          <span key={why} className="muted">
            {texts.unknown[why]}
          </span>
        ))}
      {refused && (
        <span className="error">
          {texts.refused(textOf(refused as unknown as Reason) ?? t.common.unexpected)}
        </span>
      )}
    </span>
  );
}
