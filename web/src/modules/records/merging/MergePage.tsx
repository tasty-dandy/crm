/** Two records become one: which one stays, which values, and what follows, before doing it. */
import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { Navigate, useNavigate, useParams, useSearchParams } from "react-router";
import { ApiError, isRefused } from "../../../api/error.ts";
import type { LinkedRecord } from "../../../api/types/LinkedRecord.ts";
import type { MergePreview } from "../../../api/types/MergePreview.ts";
import type { MergeQuestion } from "../../../api/types/MergeQuestion.ts";
import type { MergeWrong } from "../../../api/types/MergeWrong.ts";
import { useTenant } from "../../../core/tenant.ts";
import { t } from "../../../i18n/index.ts";
import { textOf } from "../../../i18n/messages.ts";
import { named } from "../../../i18n/names.ts";
import type { Reason } from "../../../i18n/words.ts";
import {
  BackLink,
  Button,
  Dialog,
  ErrorNote,
  LoadFailure,
  Loading,
  Radios,
  usePageTitle,
} from "../../../ui/controls.tsx";
import { IconTile } from "../../../ui/tiles.tsx";
import { SHOWN } from "../../schemas/found.ts";
import { LINKS, useRecordName } from "../../schemas/queries.ts";
import { actionOf, useRecordActions } from "../actions.tsx";
import { type RecordKind, targetOf, titleOf } from "../kind.ts";
import { Chooser } from "../Picker.tsx";
import { WITH } from "./address.ts";
import { Comparison, Joining } from "./Comparison.tsx";
import { answerKey, type Choices, choicesOf, recordAt, taking } from "./given.ts";
import { useMerge, usePreview } from "./queries.ts";

type Kind = RecordKind<string>;

export function MergePage({ kind }: { kind: Kind }) {
  const id = useParams()["id"]!;
  const [params, setParams] = useSearchParams();
  const other = params.get(WITH);
  const { path } = useTenant();
  const record = useRecordName(targetOf(kind), id);
  const actions = useRecordActions(kind, id);
  const merge = actionOf(actions.data, "merge");
  const title = record ? t.merging.title(record.name) : t.merging.merge;
  usePageTitle(title);
  if (actions.data && !merge) return <Navigate to={path(`${kind.path}/${id}`)} replace />;
  return (
    <div className="stack">
      <BackLink to={path(`${kind.path}/${id}`)}>{record?.name ?? t.records.record}</BackLink>
      <div className="page-title">
        <IconTile icon={kind.icon} color={kind.color} size="large" />
        <h1>{title}</h1>
      </div>
      {!merge ? (
        actions.error ? (
          <LoadFailure error={actions.error} retry={() => void actions.refetch()} />
        ) : (
          <Loading />
        )
      ) : merge.off ? (
        <p className="banner warm">{textOf(merge.off as Reason) ?? t.failures.invalid}</p>
      ) : (
        <>
          <Other
            kind={kind}
            id={id}
            other={other}
            onChange={(next) => setParams(next ? { [WITH]: next } : {}, { replace: true })}
          />
          {other && <Compared key={other} kind={kind} id={id} other={other} />}
        </>
      )}
    </div>
  );
}

/** Finds the other record, among those of the same type. */
function Other({
  kind,
  id,
  other,
  onChange,
}: {
  kind: Kind;
  id: string;
  other: string | null;
  onChange: (id: string | null) => void;
}) {
  const { tenant, api } = useTenant();
  const target = targetOf(kind);
  const [search, setSearch] = useState("");
  const chosen = useRecordName(target, other ?? id);
  const found = useQuery({
    queryKey: [tenant.id, LINKS, target, search, false],
    queryFn: () =>
      api<LinkedRecord[]>("GET", `/schemas/links/${target}?${new URLSearchParams({ search })}`),
    placeholderData: keepPreviousData,
    enabled: other === null,
  });
  return (
    <section className="card stack">
      <p className="muted">{t.merging.intro}</p>
      <Chooser
        label={t.merging.other}
        search={search}
        onSearch={setSearch}
        searchLabel={t.links.search(titleOf(kind))}
        noMatch={t.links.noMatch}
        found={found}
        choices={found.data?.filter((one) => one.id !== id && !one.archived)}
        more={found.data?.length === SHOWN}
        value={
          other
            ? { id: other, name: chosen?.name ?? (chosen === null ? t.links.hidden : t.links.reading) }
            : null
        }
        onChange={(choice) => onChange(choice?.id ?? null)}
      />
    </section>
  );
}

const errorOf = ({ error }: MergeWrong) => new ApiError(409, "conflict", null, error as Reason);

/** Who can go on in spite of a rule is asked why at the end. */
const blocks = ({ error }: MergeWrong) => {
  const reason = error as Reason;
  return !(reason.reason === "refused_by_rules" && reason.may_override);
};

function Compared({ kind, id, other }: { kind: Kind; id: string; other: string }) {
  const { path } = useTenant();
  const navigate = useNavigate();
  const [choices, setChoices] = useState(() => choicesOf(id, other));
  const [asking, setAsking] = useState(false);
  /** One of the two changed since it was read. */
  const [changed, setChanged] = useState(false);
  const preview = usePreview(kind, choices);
  const merge = useMerge(kind, (kept) => void navigate(path(`${kind.path}/${kept}`), { replace: true }));
  const { data } = preview;
  // What could be compared before is still there, but this is refused.
  if (preview.error) {
    return (
      <div className="stack">
        <ErrorNote error={preview.error} />
      </div>
    );
  }
  if (!data || merge.isSuccess) return <Loading />;
  const change = (next: Choices) => {
    merge.reset();
    setChanged(false);
    setChoices(next);
  };
  const reading = preview.isPlaceholderData;
  return (
    <>
      <Comparison preview={data} choices={choices} reading={reading} onChange={change} />
      <Joining preview={data} />
      {data.wrong.map((wrong) => (
        <div key={JSON.stringify(wrong)} className="stack tight">
          {wrong.labels && <strong>{named(wrong.labels)}</strong>}
          <ErrorNote error={errorOf(wrong)} />
        </div>
      ))}
      {changed && (
        <p role="alert" className="banner warm">
          {t.merging.changed}
        </p>
      )}
      <div className="row">
        <Button onClick={() => void navigate(path(`${kind.path}/${id}`))}>{t.common.cancel}</Button>
        <Button
          primary
          writes
          idle={data.wrong.some(blocks)}
          busy={reading}
          onClick={() => setAsking(true)}
        >
          {t.merging.next}
        </Button>
      </div>
      {asking && (
        <Ending
          preview={data}
          choices={choices}
          reading={reading}
          busy={merge.isPending}
          error={merge.error}
          onChange={change}
          onClose={() => {
            merge.reset();
            setAsking(false);
          }}
          onMerge={() =>
            merge.mutate(
              { choices, preview: data },
              {
                onError: (error) => {
                  if (!isRefused(error, "record_changed")) return;
                  setAsking(false);
                  setChanged(true);
                  void preview.refetch();
                },
              },
            )
          }
        />
      )}
    </>
  );
}

interface EndingProps {
  preview: MergePreview;
  choices: Choices;
  reading: boolean;
  busy: boolean;
  error: unknown;
  onChange: (choices: Choices) => void;
  onClose: () => void;
  onMerge: () => void;
}

/** What only one of the two can bring is asked first, then whether to do it. */
function Ending({ preview, choices, onChange, onClose, ...rest }: EndingProps) {
  const [told, setTold] = useState(0);
  const question = preview.questions[told];
  if (question) {
    return (
      <Question
        key={question.key}
        question={question}
        preview={preview}
        value={choices.from[answerKey(question.key)] ?? null}
        onClose={onClose}
        onAnswer={(record) => {
          onChange(taking(choices, answerKey(question.key), record));
          setTold(told + 1);
        }}
      />
    );
  }
  return <Confirmation {...{ preview, onClose }} {...rest} />;
}

function Question({
  question,
  preview,
  value,
  onClose,
  onAnswer,
}: {
  question: MergeQuestion;
  preview: MergePreview;
  value: string | null;
  onClose: () => void;
  onAnswer: (record: string) => void;
}) {
  const [chosen, setChosen] = useState(value);
  const texts = t.merging;
  return (
    <Dialog title={texts.onlyOne} onClose={onClose}>
      <p>{texts.onlyOneHelp(named(question.labels))}</p>
      <Radios
        label={texts.which}
        value={chosen}
        onChange={setChosen}
        options={(["kept", "other"] as const).map((side) => ({
          value: recordAt(preview, side),
          label: named(question[side]),
          help: texts.ofRecord(preview[side].name),
        }))}
      />
      <div className="row">
        <Button onClick={onClose}>{texts.back}</Button>
        <Button primary idle={chosen === null} onClick={() => chosen && onAnswer(chosen)}>
          {texts.next}
        </Button>
      </div>
    </Dialog>
  );
}

function Confirmation({
  preview: { kept, other, moved, merge },
  reading,
  busy,
  error,
  onClose,
  onMerge,
}: Omit<EndingProps, "choices" | "onChange">) {
  const texts = t.merging;
  const told = (of: "moved" | "stopped") =>
    moved.filter((one) => one[of] > 0).map((one) => texts.some(named(one.labels), one[of]));
  const [leaving, stopping] = [told("moved"), told("stopped")];
  return (
    <Dialog title={texts.sure(other.name, kept.name)} onClose={onClose}>
      <div className="banner grave">
        <span>
          <strong>{texts.final}</strong> {texts.finalHelp(other.name, kept.name)}
        </span>
      </div>
      {leaving.length > 0 && <p>{texts.leaving(leaving)}</p>}
      {stopping.length > 0 && <p>{texts.stopping(stopping)}</p>}
      <ErrorNote error={error} />
      {Boolean(error) && <p>{texts.failed}</p>}
      <div className="row">
        <Button onClick={onClose}>{t.common.cancel}</Button>
        <Button danger writes locked={merge.off !== null} busy={busy || reading} onClick={onMerge}>
          {texts.merge}
        </Button>
      </div>
    </Dialog>
  );
}
