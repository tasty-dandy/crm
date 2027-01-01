/** Where a contract comes from: the address where it is published, or a file. */
import { useState } from "react";
import { ApiError } from "../../../api/error.ts";
import type { ExternalContractOrigin } from "../../../api/types/ExternalContractOrigin.ts";
import type { ExternalContractReading } from "../../../api/types/ExternalContractReading.ts";
import { useAction } from "../../../api/useAction.ts";
import { useTenant } from "../../../core/tenant.ts";
import { t } from "../../../i18n/index.ts";
import { messageOf } from "../../../i18n/messages.ts";
import { Button, Radios, TextInput } from "../../../ui/controls.tsx";
import { ContractFile } from "../../webhooks/ContractFile.tsx";
import { CONTRACTS, MAX_SIZE } from "./queries.ts";

type From = "url" | "text";

/** Reads one, and saves nothing. */
export function Reading({
  onRead,
}: {
  /** `null`: what was read is not what is written any more. */
  onRead: (read: ExternalContractReading | null) => void;
}) {
  const texts = t.contracts;
  const { api } = useTenant();
  const [from, setFrom] = useState<From>("url");
  const [url, setUrl] = useState("");
  const [file, setFile] = useState<string | null>(null);
  const [refused, setRefused] = useState<string | null>(null);
  const read = useAction<ExternalContractReading, ExternalContractOrigin>({
    mutationFn: (origin) => api("POST", `${CONTRACTS}/read`, origin),
    onDone: onRead,
  });
  const again = () => {
    onRead(null);
    setRefused(null);
    read.reset();
  };
  const go = () => {
    again();
    read.mutate({ url });
  };
  // What is wrong with what was typed is told beside it, the rest below.
  const typed = read.error instanceof ApiError && read.error.reason?.reason === "contract_address";
  const problem = refused ?? (read.error && !typed ? messageOf(read.error) : null);
  return (
    <section className="card stack">
      <div>
        <h2>{texts.create}</h2>
        <p className="muted">{texts.createHelp}</p>
      </div>
      <Radios<From>
        label={texts.from}
        value={from}
        onChange={(value) => {
          setFrom(value);
          again();
        }}
        options={[
          { value: "url", label: texts.fromUrl },
          { value: "text", label: texts.fromFile },
        ]}
      />
      {from === "url" ? (
        <div className="contract-address">
          <TextInput
            label={texts.url}
            type="url"
            inputMode="url"
            autoComplete="off"
            placeholder="https://api.example.com/openapi.json"
            value={url}
            onChange={(value) => {
              setUrl(value);
              if (read.data || read.error) again();
            }}
            onKeyDown={(event) => {
              if (event.key !== "Enter") return;
              event.preventDefault();
              if (url.trim() && !read.isPending) go();
            }}
            error={typed ? messageOf(read.error) : null}
          />
          <Button writes busy={read.isPending} idle={!url.trim()} onClick={go}>
            {read.isPending ? t.webhooks.reading : texts.read}
          </Button>
        </div>
      ) : (
        <div className="row">
          <ContractFile
            label={texts.chooseFile}
            max={MAX_SIZE}
            busy={read.isPending}
            onRead={({ name, text }) => {
              again();
              setFile(name);
              read.mutate({ text });
            }}
            onRefused={(why) => {
              again();
              setFile(null);
              setRefused(why);
            }}
          />
          <span className="muted">{file ?? texts.fileHelp}</span>
        </div>
      )}
      {problem && (
        <div role="alert" className="banner alert">
          <span>
            <strong>{texts.unreadable}</strong> {problem} {texts.nothingSaved}
          </span>
        </div>
      )}
    </section>
  );
}
