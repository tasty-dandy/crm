import { type ReactNode, useEffect, useMemo, useRef, useState } from "react";
import { encode } from "uqr";
import { request } from "../api/client.ts";
import { isRefused } from "../api/error.ts";
import type { BackupCodes } from "../api/types/BackupCodes.ts";
import type { CodeActivation } from "../api/types/CodeActivation.ts";
import type { CodeKey } from "../api/types/CodeKey.ts";
import type { CodePreparation } from "../api/types/CodePreparation.ts";
import { useAction } from "../api/useAction.ts";
import { t } from "../i18n/index.ts";
import { problemOf } from "../i18n/messages.ts";
import { Button, ErrorNote, Loading, PasswordInput, TextInput } from "../ui/controls.tsx";

/**
 * Gives a key to the phone, then shows the codes to keep for the day it is lost. `onDone` only
 * comes once the person says they have them: nothing shows them again.
 */
export function CreateCode({
  replacing = false,
  onDone,
  onCancel,
}: {
  /** Another phone than the one known, which asks for the password. */
  replacing?: boolean;
  onDone: () => void;
  onCancel?: () => void;
}) {
  const [password, setPassword] = useState("");
  const prepare = useAction({
    mutationFn: (body: CodePreparation) => request<CodeKey>("POST", "/auth/code/prepare", { body }),
  });
  const activate = useAction({
    mutationFn: (body: CodeActivation) =>
      request<BackupCodes>("POST", "/auth/code/activate", { body }),
  });
  const { mutate } = prepare;
  useEffect(() => {
    if (!replacing) mutate({ password: null });
    // Once: another key would make the picture already scanned useless.
    // oxlint-disable-next-line react/exhaustive-deps
  }, []);
  const again = () => {
    activate.reset();
    if (replacing) prepare.reset();
    else mutate({ password: null });
  };

  if (activate.data) return <ToKeep codes={activate.data.codes} onDone={onDone} />;
  const cancel = onCancel && <Button onClick={onCancel}>{t.common.cancel}</Button>;
  if (isRefused(activate.error, "code_key_expired")) {
    return (
      <div className="stack tight">
        <ErrorNote error={activate.error} />
        <div className="row">
          <Button primary onClick={again}>
            {t.entrance.startAgain}
          </Button>
          {cancel}
        </div>
      </div>
    );
  }
  if (prepare.data) {
    return (
      <Scan
        shown={prepare.data}
        error={activate.error}
        busy={activate.isPending}
        onCode={(code) => activate.mutate({ code })}
        cancel={cancel}
      />
    );
  }
  if (!replacing) {
    return prepare.error ? <ErrorNote error={prepare.error} /> : <Loading />;
  }
  return (
    <form
      className="stack tight"
      onSubmit={(event) => {
        event.preventDefault();
        mutate({ password });
      }}
    >
      <PasswordInput
        label={t.core.yourPassword}
        help={t.entrance.replacingHelp}
        error={isRefused(prepare.error, "wrong_credentials") ? t.core.yourPasswordWrong : null}
        autoComplete="current-password"
        required
        value={password}
        onChange={setPassword}
      />
      {!isRefused(prepare.error, "wrong_credentials") && <ErrorNote error={prepare.error} />}
      <div className="row">
        <Button type="submit" primary busy={prepare.isPending}>
          {t.entrance.next}
        </Button>
        {cancel}
      </div>
    </form>
  );
}

function Scan({
  shown: { key, address },
  error,
  busy,
  onCode,
  cancel,
}: {
  shown: CodeKey;
  error: Error | null;
  busy: boolean;
  onCode: (code: string) => void;
  cancel: ReactNode;
}) {
  const texts = t.entrance;
  const [code, setCode] = useState("");
  const problem = problemOf(error, "code");
  return (
    <form
      className="stack tight"
      onSubmit={(event) => {
        event.preventDefault();
        if (!busy) onCode(code);
      }}
    >
      <p>{texts.step1}</p>
      <p>{texts.step2}</p>
      <div className="row">
        <Picture text={address} />
        <div className="lines">
          <span className="muted">{texts.orType}</span>
          <strong className="to-copy">{key.match(/.{1,4}/g)!.join(" ")}</strong>
        </div>
      </div>
      <TextInput
        label={texts.step3}
        autoComplete="one-time-code"
        inputMode="numeric"
        required
        value={code}
        onChange={setCode}
        error={problem}
      />
      {!problem && <ErrorNote error={error} />}
      <div className="row">
        <Button type="submit" primary busy={busy}>
          {texts.activate}
        </Button>
        {cancel}
      </div>
    </form>
  );
}

/** Dark on white whatever the colours around: phones read nothing else. */
function Picture({ text }: { text: string }) {
  const { size, path } = useMemo(() => {
    const { data, size } = encode(text, { ecc: "M", border: 3 });
    const path = data.flatMap((line, y) =>
      line.flatMap((dark, x) => (dark ? [`M${x} ${y}h1v1h-1z`] : [])),
    );
    return { size, path: path.join("") };
  }, [text]);
  return (
    <svg
      className="to-scan"
      role="img"
      aria-label={t.entrance.picture}
      viewBox={`0 0 ${size} ${size}`}
      shapeRendering="crispEdges"
    >
      <rect width={size} height={size} fill="#fff" />
      <path d={path} fill="#000" />
    </svg>
  );
}

function ToKeep({ codes, onDone }: { codes: string[]; onDone: () => void }) {
  const texts = t.entrance;
  const [copied, setCopied] = useState(false);
  const list = useRef<HTMLUListElement>(null);
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(codes.join("\n"));
      setCopied(true);
    } catch {
      // Not allowed by the browser: ready to be copied by hand.
      window.getSelection()?.selectAllChildren(list.current!);
    }
  };
  const download = () => {
    const file = new Blob([`${texts.fileTitle}\n\n${codes.join("\n")}\n`], { type: "text/plain" });
    const link = document.createElement("a");
    link.href = URL.createObjectURL(file);
    link.download = texts.fileName;
    link.click();
    URL.revokeObjectURL(link.href);
  };
  return (
    <section className="stack tight" aria-labelledby="to-keep">
      <h2 id="to-keep">{texts.keepTitle}</h2>
      <p>{texts.keepHelp}</p>
      <ul ref={list} className="backup-codes">
        {codes.map((code) => (
          <li key={code}>{code}</li>
        ))}
      </ul>
      <p className="muted">{texts.keepOnce}</p>
      <div className="row">
        <Button onClick={() => void copy()}>{t.providers.copy}</Button>
        <Button onClick={download}>{texts.download}</Button>
        <Button primary onClick={onDone}>
          {texts.kept}
        </Button>
      </div>
      <output className="muted">{copied && texts.copied}</output>
    </section>
  );
}
