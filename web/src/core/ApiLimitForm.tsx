import { useRef, useState } from "react";
import type { ApiLimit } from "../api/types/ApiLimit.ts";
import type { ApiLimitInput } from "../api/types/ApiLimitInput.ts";
import { useAction } from "../api/useAction.ts";
import { t } from "../i18n/index.ts";
import { problemOf } from "../i18n/messages.ts";
import { number } from "../i18n/words.ts";
import {
  Button,
  ErrorNote,
  LoadFailure,
  Loading,
  SaveButton,
  TextInput,
  useUnsavedChanges,
} from "../ui/controls.tsx";
import { useTyped } from "../ui/typing.ts";
import { useApiLimit, useRefresh } from "./queries.ts";
import { useTenant } from "./tenant.ts";

/** How many calls each connection may make. Not a setting: it changes even while they are locked. */
export function ApiLimitForm() {
  const limit = useApiLimit();
  const [saved, setSaved] = useState(false);
  return (
    <section className="card stack tight">
      <h2>{t.connections.limit}</h2>
      {limit.data ? (
        <Form limit={limit.data} tell={setSaved} />
      ) : limit.error ? (
        <LoadFailure error={limit.error} retry={() => void limit.refetch()} />
      ) : (
        <Loading />
      )}
      {saved && <output className="banner good">{t.connections.limitSaved}</output>}
    </section>
  );
}

/** `tell`: whether it was saved. */
function Form({ limit, tell }: { limit: ApiLimit; tell: (saved: boolean) => void }) {
  const texts = t.connections;
  const { api } = useTenant();
  const refresh = useRefresh();
  const before = String(limit.calls_per_minute);
  const { draft: typed, setTyped, sends, keeps } = useTyped(before);
  const toSave = useRef<HTMLFormElement>(null);
  const unsaved = useUnsavedChanges(typed !== before, toSave);
  const save = useAction({
    mutationFn: (body: ApiLimitInput) => api<ApiLimit>("PUT", "/connections/limit", body),
    onSuccess: async () => {
      unsaved.kept();
      await refresh();
      tell(keeps());
    },
  });
  const problem = problemOf(save.error, "calls_per_minute");
  return (
    <form
      ref={toSave}
      className="stack tight"
      // The server tells what is wrong, with the most that it accepts.
      noValidate
      onSubmit={(event) => {
        event.preventDefault();
        const asked = Number(typed);
        const isWhole = typed.trim() !== "" && Number.isSafeInteger(asked);
        tell(false);
        if (save.isPending) return;
        sends(typed);
        save.mutate({ calls_per_minute: isWhole ? asked : null });
      }}
    >
      <TextInput
        label={texts.perMinute}
        help={texts.limitHelp(number(limit.most))}
        type="number"
        min={1}
        max={limit.most}
        required
        value={typed}
        onChange={(value) => {
          tell(false);
          setTyped(value);
        }}
        error={problem}
      />
      {!problem && <ErrorNote error={save.error} />}
      <div className="row">
        <SaveButton changed={typed !== before} busy={save.isPending} locked={false} />
        <Button
          idle={typed === before}
          onClick={() => {
            save.reset();
            setTyped(before);
          }}
        >
          {t.common.cancel}
        </Button>
      </div>
      {unsaved.dialog}
    </form>
  );
}
