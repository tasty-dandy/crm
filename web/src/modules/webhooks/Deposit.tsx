import { useState } from "react";
import type { WebhookContractView } from "../../api/types/WebhookContractView.ts";
import { useSettingsLock } from "../../core/SettingsLock.tsx";
import { t } from "../../i18n/index.ts";
import { messageOf } from "../../i18n/messages.ts";
import { ContractFile } from "./ContractFile.tsx";
import { MAX_SIZE, useDeposit } from "./queries.ts";

/** Puts a file of this computer in « Contrats entrants », at once. */
export function Deposit({ onDone }: { onDone?: (view: WebhookContractView) => void }) {
  const texts = t.webhooks;
  const deposit = useDeposit(onDone);
  const [refused, setRefused] = useState<string | null>(null);
  const problem = refused ?? (deposit.error && messageOf(deposit.error));
  return (
    <>
      <div className="row">
        <ContractFile
          label={texts.deposit}
          max={MAX_SIZE}
          locked={useSettingsLock()}
          busy={deposit.isPending}
          onRead={(file) => {
            deposit.reset();
            setRefused(null);
            deposit.mutate(file);
          }}
          onRefused={(why) => {
            deposit.reset();
            setRefused(why);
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
