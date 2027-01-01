import { useRef, useState } from "react";
import type { WebhookContractView } from "../../api/types/WebhookContractView.ts";
import { useSettingsLock } from "../../core/SettingsLock.tsx";
import { t } from "../../i18n/index.ts";
import { messageOf } from "../../i18n/messages.ts";
import { Button } from "../../ui/controls.tsx";
import { MAX_SIZE, useDeposit } from "./queries.ts";

/** Puts a file of this computer in « Contrats entrants », at once. */
export function Deposit({ onDone }: { onDone?: (view: WebhookContractView) => void }) {
  const texts = t.webhooks;
  const locked = useSettingsLock();
  const input = useRef<HTMLInputElement>(null);
  const deposit = useDeposit(onDone);
  const [refused, setRefused] = useState<string | null>(null);
  const send = async (file: File) => {
    deposit.reset();
    // Not even sent: the server would not say more.
    if (file.size > MAX_SIZE) return setRefused(t.reasons.contract_too_large({ max: MAX_SIZE }));
    setRefused(null);
    try {
      const text = new TextDecoder("utf-8", { fatal: true }).decode(await file.arrayBuffer());
      deposit.mutate({ name: file.name, text });
    } catch {
      setRefused(t.reasons.contract_unreadable({ line: null, column: null }));
    }
  };
  const problem = refused ?? (deposit.error && messageOf(deposit.error));
  return (
    <>
      <div className="row">
        <Button writes locked={locked} busy={deposit.isPending} onClick={() => input.current?.click()}>
          {texts.deposit}
        </Button>
        <input
          ref={input}
          type="file"
          hidden
          accept=".json,.yaml,.yml"
          aria-label={texts.deposit}
          onChange={({ target }) => {
            const file = target.files?.[0];
            if (file) void send(file);
            // The same one again, once it is corrected.
            target.value = "";
          }}
        />
        <span className="muted">{texts.depositHelp}</span>
      </div>
      {problem && <Refusal>{problem}</Refusal>}
    </>
  );
}

/** Why a contract is of no use, and that nothing came of it. */
export function Refusal({ children }: { children: string }) {
  return (
    <p role="alert" className="banner alert">
      {children} {t.webhooks.nothingSaved}
    </p>
  );
}
