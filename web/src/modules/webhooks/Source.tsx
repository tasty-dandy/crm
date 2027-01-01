import { ApiError } from "../../api/error.ts";
import type { WebhookContract } from "../../api/types/WebhookContract.ts";
import type { WebhookContractRow } from "../../api/types/WebhookContractRow.ts";
import type { WebhookContractView } from "../../api/types/WebhookContractView.ts";
import type { WebhookReading } from "../../api/types/WebhookReading.ts";
import type { WebhookSource } from "../../api/types/WebhookSource.ts";
import { useAction } from "../../api/useAction.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { messageOf } from "../../i18n/messages.ts";
import { Button, Radios, Select, TextInput } from "../../ui/controls.tsx";
import { Deposit, Refusal } from "./Deposit.tsx";

export type From = WebhookSource["from"];

/** Where a contract is: at an address, or among the files of « Contrats entrants ». */
export function SourceChoice({
  from,
  onFrom,
  url,
  onUrl,
  contracts,
  chosen: known,
  unread,
  onRead,
}: {
  from: From;
  onFrom: (from: From) => void;
  url: string;
  onUrl: (url: string) => void;
  contracts: WebhookContractRow[];
  /** The file that is on the screen, if it is one. */
  chosen: string | null;
  /** Someone wanted to go on without what is asked for here. */
  unread: boolean;
  onRead: (contract: WebhookContract, source: WebhookSource) => void;
}) {
  const texts = t.webhooks;
  const { api } = useTenant();
  const fetched = useAction({
    mutationFn: () => api<WebhookReading>("POST", "/webhooks/read", { url }),
    onDone: ({ url: place, files, contract }) => {
      onUrl(place);
      onRead(contract, { from: "address", url: place, files });
    },
  });
  const chosen = useAction({
    mutationFn: (id: string) => api<WebhookContractView>("GET", `/webhooks/contracts/${id}`),
    onDone: ({ id, contract }) => onRead(contract, { from: "space", contract_id: id }),
  });
  const error = from === "address" ? fetched.error : chosen.error;
  // What is wrong with what was typed is told beside it, the rest in a note of its own.
  const typed = error instanceof ApiError && error.reason?.reason === "contract_address";
  return (
    <>
      <div className="webhook-source">
        <Radios<From>
          label={texts.from}
          value={from}
          onChange={onFrom}
          options={[
            { value: "address", label: texts.address },
            { value: "space", label: texts.space },
          ]}
        />
      </div>
      {from === "address" ? (
        <div className="webhook-address">
          <TextInput
            label={texts.contractAddress}
            type="url"
            inputMode="url"
            autoComplete="off"
            placeholder="https://boutique.example/openapi.json"
            value={url}
            onChange={onUrl}
            onKeyDown={(event) => {
              // Here, it reads rather than saves.
              if (event.key !== "Enter") return;
              event.preventDefault();
              if (url.trim()) fetched.mutate();
            }}
            error={unread ? t.reasons.contract_not_read : typed ? messageOf(error) : null}
          />
          <Button busy={fetched.isPending} idle={!url.trim()} onClick={() => fetched.mutate()}>
            {fetched.isPending ? texts.reading : texts.read}
          </Button>
        </div>
      ) : (
        <>
          {contracts.length > 0 && (
            <Select
              label={texts.contract}
              value={chosen.isPending ? chosen.variables : (known ?? "")}
              onChange={(id) => {
                onFrom("space");
                if (id) chosen.mutate(id);
              }}
              options={[
                { value: "", label: texts.choose },
                ...contracts.map(({ id, name: file }) => ({ value: id, label: file })),
              ]}
              error={unread ? texts.chooseFirst : null}
            />
          )}
          {!contracts.length && (
            <p className={unread ? "error" : "muted"} role={unread ? "alert" : undefined}>
              {texts.emptySpace}
            </p>
          )}
          <Deposit onDone={({ id, contract }) => onRead(contract, { from: "space", contract_id: id })} />
        </>
      )}
      {error && !typed && <Refusal>{messageOf(error)}</Refusal>}
    </>
  );
}
