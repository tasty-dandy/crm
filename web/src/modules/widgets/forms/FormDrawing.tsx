import { type ReactNode, useContext, useState } from "react";
import { useNavigate } from "react-router";
import type { FormAction } from "../../../api/types/FormAction.ts";
import type { FormCode } from "../../../api/types/FormCode.ts";
import type { FormCall } from "../../../api/types/FormCall.ts";
import { Modules } from "../../../core/module.ts";
import { useTenant } from "../../../core/tenant.ts";
import { t } from "../../../i18n/index.ts";
import { messageOf } from "../../../i18n/messages.ts";
import { named } from "../../../i18n/names.ts";
import { ErrorNote, LoadFailure, Loading } from "../../../ui/controls.tsx";
import { ApiError } from "../../../api/error.ts";
import { type DrawingProps, Nothing } from "../drawing.tsx";
import { type Asked, FormFrame } from "./FormFrame.tsx";
import { readPosition } from "./position.ts";
import { useFormCode } from "./queries.ts";

/** Reads the code of a form, or tells why there is none. */
export function WithCode({
  form,
  children,
}: {
  form: string;
  children: (code: FormCode) => ReactNode;
}) {
  const code = useFormCode(form);
  if (code.data) return children(code.data);
  // Trying again would change nothing.
  const stopped = code.error instanceof ApiError && code.error.reason?.reason === "code_stopped";
  if (stopped) return <p role="alert">{messageOf(code.error)}</p>;
  return code.error ? (
    <LoadFailure error={code.error} retry={() => void code.refetch()} />
  ) : (
    <Loading />
  );
}

/** A widget whose form was written by the company. */
export function FormDrawing({ widget, data }: DrawingProps) {
  const { api, path } = useTenant();
  const navigate = useNavigate();
  const modules = useContext(Modules);
  const [refusal, setRefusal] = useState<unknown>(null);
  const [lost, setLost] = useState(false);
  if (data.type !== "rows") return <Nothing />;

  /** The server says whether the form, then the person, may do it. The page does it. */
  async function ask(asks: Asked): Promise<unknown> {
    setRefusal(null);
    setLost(false);
    if (asks.action === "call") {
      const { service, inputs } = asks;
      const call: FormCall = { service, inputs };
      return api("POST", `/widgets/forms/${widget.form}/call`, call).catch((error: unknown) => {
        setRefusal(error);
        return null;
      });
    }
    const { action, row } = asks;
    const record = row === null ? null : (data.type === "rows" && data.rows[row]?.id) || null;
    if (action === "open" && !record) return null;
    const { object } = widget;
    const asked: FormAction = { action, object, ...(record && { record }) };
    try {
      await api("POST", `/widgets/forms/${widget.form}/action`, asked);
    } catch (error) {
      setRefusal(error);
      return null;
    }
    if (action === "position") {
      return readPosition().catch(() => {
        setLost(true);
        return null;
      });
    }
    const look = modules.map(({ objects }) => objects?.[object]).find(Boolean);
    const to = look?.path?.(record ?? "nouveau");
    if (!to) return null;
    void navigate(path(to));
    return true;
  }

  return (
    <>
      <WithCode form={widget.form!}>
        {(code) => (
          <FormFrame name={named(widget.labels)} code={code} data={data} ask={ask} />
        )}
      </WithCode>
      <ErrorNote error={refusal} />
      {lost && <p role="alert">{t.forms.noPosition}</p>}
    </>
  );
}
