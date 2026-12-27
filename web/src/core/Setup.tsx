import { useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { ApiError, request } from "../api/client.ts";
import type { NewSession } from "../api/types/NewSession.ts";
import type { Setup as Answers } from "../api/types/Setup.ts";
import { useAction } from "../api/useAction.ts";
import {
  Button,
  ErrorNote,
  PasswordInput,
  problemOf,
  TextInput,
  usePageTitle,
} from "../ui/controls.tsx";
import { Entrance } from "./Entrance.tsx";
import { setupQuery } from "./queries.ts";
import { useOpenSession } from "./SignIn.tsx";

const EMPTY: Answers = { company: "", name: "", email: "", password: "", code: "" };

/** First opening: nobody can sign in yet. */
export function Setup() {
  usePageTitle("Installer le CRM");
  const queryClient = useQueryClient();
  const open = useOpenSession();
  const [answers, setAnswers] = useState(EMPTY);
  const install = useAction({
    mutationFn: (body: Answers) => request<NewSession>("POST", "/auth/setup", { body }),
    onSuccess: open,
  });
  const input = (field: keyof Answers) => ({
    value: answers[field],
    onChange: (value: string) => setAnswers({ ...answers, [field]: value }),
    error: problemOf(install.error, field),
    required: true,
  });
  const explained = install.error instanceof ApiError && install.error.field !== null;
  const tooLate = install.error instanceof ApiError && install.error.status === 409;
  return (
    <Entrance
      title="Installer le CRM"
      intro="Créez votre entreprise et votre compte. Vous en serez l'administrateur."
    >
      <form
        className="stack tight"
        onSubmit={(event) => {
          event.preventDefault();
          if (!install.isPending) install.mutate(answers);
        }}
      >
        <TextInput
          label="Nom de votre entreprise"
          autoComplete="organization"
          {...input("company")}
        />
        <TextInput label="Votre nom" autoComplete="name" {...input("name")} />
        <TextInput label="E-mail" type="email" autoComplete="username" {...input("email")} />
        <PasswordInput
          label="Choisissez un mot de passe"
          help="12 caractères minimum."
          autoComplete="new-password"
          minLength={12}
          {...input("password")}
        />
        <TextInput
          label="Code d'installation"
          help="Il est écrit dans les journaux du serveur. Il prouve que ce CRM est le vôtre."
          placeholder="XXXX-XXXX-XXXX"
          autoComplete="off"
          autoCapitalize="characters"
          spellCheck={false}
          {...input("code")}
        />
        {!explained && <ErrorNote error={install.error} />}
        {tooLate ? (
          <Button
            primary
            onClick={() => queryClient.setQueryData(setupQuery.queryKey, { needed: false })}
          >
            Aller à la connexion
          </Button>
        ) : (
          <Button type="submit" primary busy={install.isPending}>
            Installer le CRM
          </Button>
        )}
      </form>
    </Entrance>
  );
}
