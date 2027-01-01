import { useEffect, useRef, useState } from "react";
import { isRefused } from "../api/error.ts";
import { t } from "../i18n/index.ts";
import { problemOf } from "../i18n/messages.ts";
import { Button, ErrorNote, TextInput } from "../ui/controls.tsx";

/** After the password, for those who have a code. */
export function CodeStep({
  error,
  busy,
  onCode,
  onBack,
}: {
  error: Error | null;
  busy: boolean;
  onCode: (code: string) => void;
  onBack: () => void;
}) {
  const texts = t.entrance;
  const [code, setCode] = useState("");
  const [lost, setLost] = useState(false);
  /** The last one sent was for the field shown. */
  const [told, setTold] = useState(false);
  const form = useRef<HTMLFormElement>(null);
  // It takes the place of what was just filled in.
  useEffect(() => form.current?.querySelector("input")?.focus(), [lost]);
  const refused = isRefused(error, "wrong_code");
  const wrong = refused && told;
  const problem = wrong ? (lost ? texts.wrongBackupCode : problemOf(error, "code")) : null;
  return (
    <form
      ref={form}
      className="stack tight"
      onSubmit={(event) => {
        event.preventDefault();
        if (busy) return;
        setTold(true);
        onCode(code);
      }}
    >
      {!refused && !isRefused(error, "code_expected") && <ErrorNote error={error} />}
      <TextInput
        // Another field, for the browser too.
        key={String(lost)}
        label={lost ? texts.backupCode : texts.appCode}
        help={lost ? texts.backupCodeHelp : undefined}
        autoComplete={lost ? "off" : "one-time-code"}
        inputMode={lost ? "text" : "numeric"}
        spellCheck={false}
        required
        value={code}
        onChange={setCode}
        error={problem}
      />
      <Button type="submit" primary busy={busy}>
        {texts.enter}
      </Button>
      <div className="row apart">
        <button
          type="button"
          className="link"
          onClick={() => {
            setLost(!lost);
            setTold(false);
            setCode("");
          }}
        >
          {lost ? texts.phoneFound : texts.phoneLost}
        </button>
        <button type="button" className="link" onClick={onBack}>
          {t.core.backToSignIn}
        </button>
      </div>
      {lost && <p className="muted">{texts.noBackupCode}</p>}
    </form>
  );
}
