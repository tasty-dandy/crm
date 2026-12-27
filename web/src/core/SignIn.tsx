import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { ApiError, request } from "../api/client.ts";
import { openSession } from "../api/session.ts";
import type { Login } from "../api/types/Login.ts";
import type { NewSession } from "../api/types/NewSession.ts";
import { useAction } from "../api/useAction.ts";
import { Button, ErrorNote, LoadFailure, PasswordInput, TextInput, usePageTitle } from "../ui/controls.tsx";
import { Entrance } from "./Entrance.tsx";
import { ProviderButtons } from "./oidc.tsx";
import { Moved } from "./moves.tsx";
import { profileQuery, signInPageQuery } from "./queries.ts";

/** Remembers the session and who opened it. */
export function useOpenSession() {
  const queryClient = useQueryClient();
  return ({ token, user, tenants, can_create_tenants }: NewSession) => {
    queryClient.clear();
    queryClient.setQueryData(profileQuery.queryKey, { user, tenants, can_create_tenants });
    openSession(token);
  };
}

/** Sign-in page of a tenant, shown at the address the person asked for. */
export function TenantSignIn({ slug }: { slug: string }) {
  const page = useQuery(signInPageQuery(slug));
  usePageTitle(page.data?.name ?? "Connexion");
  if (page.error instanceof ApiError && page.error.status === 404) {
    return (
      <Entrance title="Adresse inconnue" intro="Aucune entreprise n'utilise cette adresse.">
        <div className="stack tight">
          <p>Vérifiez l'adresse que l'on vous a donnée, ou connectez-vous avec votre e-mail.</p>
          <PasswordSignIn />
        </div>
      </Entrance>
    );
  }
  if (page.error) {
    return (
      <Entrance title="CRM" intro="Connectez-vous pour retrouver vos comptes clients.">
        <LoadFailure error={page.error} retry={() => void page.refetch()} />
      </Entrance>
    );
  }
  if (!page.data) return null;
  if (page.data.slug !== slug) return <Moved from={slug} to={page.data.slug} />;
  return (
    <Entrance title={page.data.name} intro="Connectez-vous pour retrouver vos comptes clients.">
      <div className="stack tight">
        <PasswordSignIn />
        <ProviderButtons page={page.data} verb="Continuer avec" />
        <LostPassword />
      </div>
    </Entrance>
  );
}

/** Sign-in page when the address names no tenant. */
export function AnySignIn() {
  usePageTitle("Connexion");
  return (
    <Entrance title="Bienvenue" intro="Connectez-vous pour retrouver vos comptes clients.">
      <div className="stack tight">
        <PasswordSignIn />
        <p className="muted">
          Vous utilisez Google, Microsoft ou un autre service ? Ouvrez l'adresse de votre entreprise.
        </p>
        <LostPassword />
      </div>
    </Entrance>
  );
}

function LostPassword() {
  return <p className="muted">Mot de passe perdu ? Contactez le support du CRM.</p>;
}

function PasswordSignIn() {
  const open = useOpenSession();
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const login = useAction({
    mutationFn: (body: Login) => request<NewSession>("POST", "/auth/login", { body }),
    onSuccess: open,
  });
  const refused = login.error instanceof ApiError && login.error.status === 401;
  return (
    <form
      className="stack tight"
      onSubmit={(event) => {
        event.preventDefault();
        if (!login.isPending) login.mutate({ email, password });
      }}
    >
      {refused ? (
        <p role="alert" className="banner alert">
          E-mail ou mot de passe incorrect. Après 10 essais, la connexion est bloquée 15 minutes.
        </p>
      ) : (
        <ErrorNote error={login.error} />
      )}
      <TextInput
        label="E-mail"
        type="email"
        autoComplete="username"
        required
        value={email}
        onChange={setEmail}
      />
      <PasswordInput
        label="Mot de passe"
        autoComplete="current-password"
        required
        value={password}
        onChange={setPassword}
      />
      <Button type="submit" primary busy={login.isPending}>
        Se connecter
      </Button>
    </form>
  );
}
