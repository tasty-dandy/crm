import { useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { request } from "../api/client.ts";
import { ApiError } from "../api/error.ts";
import type { FirstAccount } from "../api/types/FirstAccount.ts";
import type { NewSession } from "../api/types/NewSession.ts";
import { useAction } from "../api/useAction.ts";
import {
  Button,
  ErrorNote,
  PasswordInput,
  TextInput,
  usePageTitle,
} from "../ui/controls.tsx";
import { Entrance } from "./Entrance.tsx";
import { setupQuery } from "./queries.ts";
import { useOpenSession } from "./SignIn.tsx";
import { t } from "../i18n/index.ts";
import { problemOf } from "../i18n/messages.ts";

const EMPTY: FirstAccount = { name: "", email: "", password: "" };

/** First opening: nobody can sign in yet. */
export function Setup() {
  usePageTitle(t.core.install);
  const queryClient = useQueryClient();
  const open = useOpenSession();
  const [answers, setAnswers] = useState(EMPTY);
  const install = useAction({
    mutationFn: (body: FirstAccount) => request<NewSession>("POST", "/auth/setup", { body }),
    onSuccess: open,
  });
  const input = (field: keyof FirstAccount) => ({
    value: answers[field],
    onChange: (value: string) => setAnswers({ ...answers, [field]: value }),
    error: problemOf(install.error, field),
    required: true,
  });
  const explained = install.error instanceof ApiError && install.error.field !== null;
  const tooLate = install.error instanceof ApiError && install.error.status === 409;
  return (
    <Entrance title={t.core.install} intro={t.core.installIntro}>
      <form
        className="stack tight"
        onSubmit={(event) => {
          event.preventDefault();
          if (!install.isPending) install.mutate(answers);
        }}
      >
        <TextInput label={t.core.yourName} autoComplete="name" {...input("name")} />
        <TextInput label={t.core.email} type="email" autoComplete="username" {...input("email")} />
        <PasswordInput
          label={t.core.choosePassword}
          help={t.core.passwordHelp}
          autoComplete="new-password"
          minLength={12}
          {...input("password")}
        />
        {!explained && <ErrorNote error={install.error} />}
        {tooLate ? (
          <Button
            primary
            onClick={() => queryClient.setQueryData(setupQuery.queryKey, { needed: false })}
          >
            {t.core.goToSignIn}
          </Button>
        ) : (
          <Button type="submit" primary busy={install.isPending}>
            {t.core.createAccount}
          </Button>
        )}
      </form>
    </Entrance>
  );
}
