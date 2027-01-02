import { type ReactNode, useState } from "react";
import { request } from "../api/client.ts";
import { ApiError } from "../api/error.ts";
import type { NewAccount } from "../api/types/NewAccount.ts";
import type { NewSession } from "../api/types/NewSession.ts";
import { useAction } from "../api/useAction.ts";
import { Button, ErrorNote, PasswordInput, TextInput } from "../ui/controls.tsx";
import { useTermsBox } from "./legal.tsx";
import { useOpenSession } from "./SignIn.tsx";
import { t } from "../i18n/index.ts";
import { problemOf } from "../i18n/messages.ts";

const EMPTY = { name: "", email: "", password: "" };

interface Props {
  /** Call that creates the account and opens its session. */
  path: string;
  passwordLabel: string;
  action: string;
  /** Asks to accept the terms of use, once some are published. */
  asksTerms?: boolean;
  /** Replaces the button once it cannot succeed any more. */
  otherwise?: (error: ApiError) => ReactNode;
}

/** Creates one's own account, then signs in with it. */
export function AccountForm({ path, passwordLabel, action, asksTerms, otherwise }: Props) {
  const open = useOpenSession();
  const [answers, setAnswers] = useState(EMPTY);
  const create = useAction({
    mutationFn: (body: NewAccount) => request<NewSession>("POST", path, { body }),
    onSuccess: open,
  });
  const terms = useTermsBox(create.error);
  const input = (field: keyof typeof EMPTY) => ({
    value: answers[field],
    onChange: (value: string) => setAnswers({ ...answers, [field]: value }),
    error: problemOf(create.error, field),
    required: true,
  });
  const refusal = create.error instanceof ApiError ? create.error : null;
  const instead = refusal && otherwise?.(refusal);
  return (
    <form
      className="stack tight"
      onSubmit={(event) => {
        event.preventDefault();
        if (!create.isPending) create.mutate({ ...answers, terms: terms.accepted });
      }}
    >
      <TextInput label={t.core.yourName} autoComplete="name" {...input("name")} />
      <TextInput label={t.core.email} type="email" autoComplete="username" {...input("email")} />
      <PasswordInput
        label={passwordLabel}
        help={t.core.passwordHelp}
        autoComplete="new-password"
        minLength={12}
        {...input("password")}
      />
      {asksTerms && terms.box}
      {!refusal?.field && <ErrorNote error={create.error} />}
      {instead || (
        <Button type="submit" primary busy={create.isPending}>
          {action}
        </Button>
      )}
    </form>
  );
}
