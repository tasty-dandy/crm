import { useMemo } from "react";
import { createBrowserRouter, Navigate } from "react-router";
import { RouterProvider } from "react-router/dom";
import { Administration, ToAdministration } from "./core/Administration.tsx";
import { Home } from "./core/Home.tsx";
import { Invitation } from "./core/Invitation.tsx";
import { ProviderReturn } from "./core/oidc.tsx";
import { Relay } from "./core/relay.tsx";
import { usePlace } from "./core/site.ts";
import { TenantSettings } from "./core/TenantSettings.tsx";
import { FirstPage, TenantShell, UnknownPage } from "./core/TenantShell.tsx";
import { modules } from "./modules/index.ts";

const tenantPages = {
  element: <TenantShell modules={modules} />,
  children: [
    { index: true, element: <FirstPage modules={modules} /> },
    ...modules.flatMap((module) => module.routes),
    { path: "reglages", element: <TenantSettings modules={modules} /> },
    { path: "*", element: <UnknownPage /> },
  ],
};
const everywhere = [
  { path: "/connexion/:providerId", element: <ProviderReturn /> },
  { path: "/invitation", element: <Invitation /> },
  { path: "/relais", element: <Relay /> },
];
const generalAddress = [
  ...everywhere,
  { path: "/", element: <Home /> },
  { path: "/connexion", element: <Home /> },
  { path: "/administration", element: <Administration /> },
  { path: "/:slug", ...tenantPages },
];
const ownAddress = [
  ...everywhere,
  { path: "/connexion", element: <Navigate to="/" replace /> },
  { path: "/administration", element: <ToAdministration /> },
  { path: "/", ...tenantPages },
];

export function Screens() {
  const own = usePlace().slug !== null;
  const router = useMemo(() => createBrowserRouter(own ? ownAddress : generalAddress), [own]);
  return <RouterProvider router={router} />;
}
