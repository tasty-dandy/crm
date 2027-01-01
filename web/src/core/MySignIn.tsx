import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { Link } from "react-router";
import { request } from "../api/client.ts";
import { isRefused } from "../api/error.ts";
import { useToken } from "../api/session.ts";
import type { CodeState } from "../api/types/CodeState.ts";
import type { CodeWithdrawal } from "../api/types/CodeWithdrawal.ts";
import { useAction } from "../api/useAction.ts";
import { t } from "../i18n/index.ts";
import {
  Button,
  Dialog,
  ErrorNote,
  LoadFailure,
  Loading,
  PasswordInput,
  usePageTitle,
} from "../ui/controls.tsx";
import { dayOf } from "../ui/format.ts";
import { codesLeft, forgetCodesLeft, MY_SIGN_IN_PAGE } from "./codes.ts";
import { CreateCode } from "./CreateCode.tsx";
import { Entrance } from "./Entrance.tsx";
import { GeneralLink } from "./moves.tsx";
import { AnySignIn } from "./SignIn.tsx";

const codeQuery = {
  queryKey: ["code"],
  queryFn: () => request<CodeState>("GET", "/auth/code"),
};

/** The same for all the companies of the person: always at the general address. */
export function MySignIn() {
  return useToken() ? <Page /> : <AnySignIn />;
}

/** In the menus, under the name of the person. */
export const MySignInLink = () => (
  <GeneralLink className="link" page={MY_SIGN_IN_PAGE}>
    {t.entrance.mine}
  </GeneralLink>
);

function Page() {
  usePageTitle(t.entrance.mine);
  const state = useQuery(codeQuery);
  return (
    <Entrance title={t.entrance.mine} intro={t.entrance.mineIntro}>
      <div className="stack">
        {state.data ? (
          <Code state={state.data} />
        ) : state.error ? (
          <LoadFailure error={state.error} retry={() => void state.refetch()} />
        ) : (
          <Loading />
        )}
        <Link to="/?choix">{t.core.seeMyTenants}</Link>
      </div>
    </Entrance>
  );
}

function Code({ state: { since, codes_left, by_provider } }: { state: CodeState }) {
  const texts = t.entrance;
  const queryClient = useQueryClient();
  const [doing, setDoing] = useState<"create" | "withdraw" | null>(null);
  const refresh = () => {
    forgetCodesLeft();
    setDoing(null);
    return queryClient.invalidateQueries({ queryKey: codeQuery.queryKey });
  };
  if (by_provider) return <p>{texts.byProvider}</p>;
  if (doing === "create") {
    return (
      <CreateCode
        replacing={since !== null}
        onDone={() => void refresh()}
        onCancel={() => setDoing(null)}
      />
    );
  }
  if (!since) {
    return (
      <section className="stack tight" aria-labelledby="code">
        <h2 id="code">{texts.activateTitle}</h2>
        <p>{texts.why}</p>
        <div className="row">
          <Button primary onClick={() => setDoing("create")}>
            {texts.activateTitle}
          </Button>
        </div>
      </section>
    );
  }
  return (
    <section className="stack tight" aria-labelledby="code">
      <h2 id="code">{texts.active}</h2>
      <p>{texts.activeSince(dayOf(since))}</p>
      <p className={codes_left < 3 ? "banner warm" : "muted"}>{texts.left(codes_left)}</p>
      <div className="row">
        <Button onClick={() => setDoing("create")}>{texts.changePhone}</Button>
        <Button danger onClick={() => setDoing("withdraw")}>
          {texts.withdraw}
        </Button>
      </div>
      {doing === "withdraw" && (
        <Withdrawal onClose={() => setDoing(null)} onDone={() => void refresh()} />
      )}
    </section>
  );
}

function Withdrawal({ onClose, onDone }: { onClose: () => void; onDone: () => void }) {
  const texts = t.entrance;
  const [password, setPassword] = useState("");
  const withdraw = useAction({
    mutationFn: (body: CodeWithdrawal) => request<void>("POST", "/auth/code/withdraw", { body }),
    onDone,
  });
  const wrong = isRefused(withdraw.error, "wrong_credentials");
  return (
    <Dialog title={texts.withdrawTitle} onClose={onClose}>
      <form
        className="stack tight"
        onSubmit={(event) => {
          event.preventDefault();
          withdraw.mutate({ password });
        }}
      >
        <p>{texts.withdrawHelp}</p>
        <PasswordInput
          label={t.core.yourPassword}
          error={wrong ? t.core.yourPasswordWrong : null}
          autoComplete="current-password"
          required
          value={password}
          onChange={setPassword}
        />
        {!wrong && <ErrorNote error={withdraw.error} />}
        <div className="row">
          <Button type="submit" danger busy={withdraw.isPending}>
            {texts.withdraw}
          </Button>
          <Button onClick={onClose}>{t.common.cancel}</Button>
        </div>
      </form>
    </Dialog>
  );
}

/** Once in, after a backup code: the phone is probably lost. */
export function BackupCodeUsed() {
  const [left, setLeft] = useState(codesLeft);
  if (left === null) return null;
  return (
    <output className="banner good">
      <span>
        {t.entrance.usedBackup(left)}{" "}
        <GeneralLink page={MY_SIGN_IN_PAGE}>{t.entrance.changePhone}</GeneralLink>
      </span>
      <Button
        onClick={() => {
          forgetCodesLeft();
          setLeft(null);
        }}
      >
        {t.common.close}
      </Button>
    </output>
  );
}
