import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { Link, Navigate, useLocation } from "react-router";
import { useToken } from "../api/session.ts";
import { Button, LoadFailure, usePageTitle } from "../ui/controls.tsx";
import { Icon } from "../ui/Icon.tsx";
import { colorOf, LetterTile } from "../ui/tiles.tsx";
import { Entrance } from "./Entrance.tsx";
import { NewTenant } from "./NewTenant.tsx";
import { profileQuery, setupQuery } from "./queries.ts";
import { Setup } from "./Setup.tsx";
import { AnySignIn } from "./SignIn.tsx";
import { SignOutButton } from "./SignOutButton.tsx";

/** Choosing where to work. */
export function Home() {
  const token = useToken();
  return token ? <TenantChoice /> : <Welcome />;
}

function Welcome() {
  const setup = useQuery(setupQuery);
  if (setup.isPending) return null;
  return setup.data?.needed ? <Setup /> : <AnySignIn />;
}

function TenantChoice() {
  const profile = useQuery(profileQuery);
  // Without any tenant, there is nothing to choose.
  usePageTitle(profile.data?.tenants.length === 0 ? "Bienvenue" : "Choisir une entreprise");
  const [creating, setCreating] = useState(false);
  // Set by the link that changes of tenant.
  const { state, search } = useLocation();
  const asked =
    (state as { choose?: boolean } | null)?.choose || new URLSearchParams(search).has("choix");
  if (profile.error) {
    return (
      <Entrance title="CRM" intro="Vos comptes clients, au même endroit.">
        <LoadFailure error={profile.error} retry={() => void profile.refetch()} />
      </Entrance>
    );
  }
  if (!profile.data) return null;
  const { user, tenants, can_create_tenants } = profile.data;
  if (tenants.length === 1 && !asked) return <Navigate to={`/${tenants[0]!.slug}`} replace />;
  const intro =
    tenants.length > 1
      ? "Votre compte donne accès à plusieurs entreprises."
      : tenants.length === 1
        ? "Votre connexion donne accès à une entreprise."
        : can_create_tenants
          ? "Créez votre première entreprise pour commencer."
          : "Votre compte ne donne plus accès à aucune entreprise. Demandez une invitation.";
  return (
    <Entrance title={`Bonjour ${user.name.split(" ")[0]}`} intro={intro}>
      <div className="stack">
        {tenants.length > 0 && (
          <>
            <h2>Où voulez-vous travailler ?</h2>
            <ul className="stack tight">
              {tenants.map((tenant) => (
                <li key={tenant.id}>
                  <Link className="choice" to={`/${tenant.slug}`}>
                    <LetterTile name={tenant.name} color={colorOf(tenant.id)} />
                    <span className="lines grow">
                      <strong>{tenant.name}</strong>
                      <span className="muted">{tenant.role_name}</span>
                    </span>
                    <Icon name="right" />
                  </Link>
                </li>
              ))}
            </ul>
          </>
        )}
        {can_create_tenants &&
          (creating || tenants.length === 0 ? (
            <NewTenant
              known={tenants.map((tenant) => tenant.id)}
              onCancel={tenants.length > 0 ? () => setCreating(false) : undefined}
            />
          ) : (
            <Button onClick={() => setCreating(true)}>
              <Icon name="plus" /> Créer une entreprise
            </Button>
          ))}
        {can_create_tenants && <Link to="/administration">Administrer le CRM</Link>}
        <SignOutButton />
      </div>
    </Entrance>
  );
}
