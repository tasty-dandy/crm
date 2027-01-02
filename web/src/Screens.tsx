import { useMemo } from "react";
import { createBrowserRouter, Navigate, Outlet, type RouteObject } from "react-router";
import { RouterProvider } from "react-router/dom";
import { MY_PROFILE_PAGE, MyProfile } from "./core/Absence.tsx";
import { AccessProfilePage, AccessProfiles, ApiAccess, NewAccessProfile } from "./core/ApiAccess.tsx";
import { CompanyConnection, CompanyConnections } from "./core/CompanyConnections.tsx";
import { NewKey } from "./core/Connections.tsx";
import { API_ACCESS_PAGE, AUTHORIZE_PAGE } from "./core/apiAccess.ts";
import { AuthorizeAgent } from "./core/AuthorizeAgent.tsx";
import { Administration, ToAdministration } from "./core/Administration.tsx";
import { Crash, WholeCrash } from "./core/Crash.tsx";
import { CustomerAdmins } from "./core/CustomerAdmins.tsx";
import { ChangesPage } from "./core/Changes.tsx";
import { browserCulture } from "./core/culture.ts";
import { CHANGES_PAGE } from "./core/environments.ts";
import { EmailLookPage, EmailPage, Emails } from "./core/Emails.tsx";
import { EnvironmentPage, NewCopyPage } from "./core/EnvironmentPage.tsx";
import { UpdatePage } from "./core/UpdatePage.tsx";
import { EnvironmentsPage, RepositoryPage } from "./core/Environments.tsx";
import { BlockedQueue } from "./core/BlockedQueue.tsx";
import { Blockages } from "./core/Blockages.tsx";
import { Coming } from "./core/Coming.tsx";
import { EventCatalogue } from "./core/EventCatalogue.tsx";
import { FORGOTTEN_PAGE, ForgottenPassword } from "./core/ForgottenPassword.tsx";
import { Home } from "./core/Home.tsx";
import { Invitation } from "./core/Invitation.tsx";
import { LEGAL_PAGE, LegalText, NOTICE_PAGE, TERMS_PAGE } from "./core/legal.tsx";
import { Journal, JournalEntry } from "./core/Journal.tsx";
import { Members } from "./core/Members.tsx";
import { ProviderReturn } from "./core/oidc.tsx";
import { NewProvider, ProviderPage } from "./core/ProviderForm.tsx";
import { MY_SIGN_IN_PAGE } from "./core/codes.ts";
import { MySignIn } from "./core/MySignIn.tsx";
import { Providers } from "./core/Providers.tsx";
import { Relay } from "./core/relay.tsx";
import { NewProfile, ProfilePage, Profiles } from "./core/Profiles.tsx";
import { NewTeam, TeamPage, Teams } from "./core/Teams.tsx";
import { NewRole, RolePage, Roles } from "./core/Roles.tsx";
import { Settings } from "./core/Settings.tsx";
import { SignUp } from "./core/SignUp.tsx";
import { usePlace } from "./core/site.ts";
import { TenantSettings } from "./core/TenantSettings.tsx";
import { WithTerms } from "./core/TermsToAccept.tsx";
import { FirstPage, TenantShell, UnknownPage } from "./core/TenantShell.tsx";
import { WithCulture } from "./core/WithCulture.tsx";
import { FeedPage } from "./modules/feed/FeedPage.tsx";
import { ViewPage } from "./modules/feed/ViewPage.tsx";
import { RetentionPage } from "./modules/contacts/Retention.tsx";
import { modules } from "./modules/index.ts";
import { NewWebhookService, WebhookServicePage } from "./modules/webhooks/ServicePage.tsx";
import { Webhooks } from "./modules/webhooks/Webhooks.tsx";

/** What is around stays there when one of them fails. Going elsewhere is then enough. */
const apart = (children: RouteObject[]): RouteObject => ({ errorElement: <Crash />, children });

const tenantPages = {
  element: <TenantShell modules={modules} />,
  errorElement: <WholeCrash />,
  children: [apart([
    { index: true, element: <FirstPage /> },
    ...modules.flatMap((module) => module.routes),
    { path: CHANGES_PAGE, element: <ChangesPage /> },
    { path: MY_PROFILE_PAGE, element: <MyProfile /> },
    {
      path: API_ACCESS_PAGE,
      element: <ApiAccess />,
      children: [apart([
        { index: true, element: <AccessProfiles /> },
        { path: "nouveau", element: <NewAccessProfile /> },
        { path: "nouvelle-cle", element: <NewKey /> },
        { path: ":id", element: <AccessProfilePage /> },
      ])],
    },
    {
      path: "reglages",
      element: <Settings />,
      children: [apart([
        { index: true, element: <TenantSettings /> },
        { path: "membres", element: <Members /> },
        { path: "profils", element: <Profiles /> },
        { path: "profils/nouveau", element: <NewProfile /> },
        { path: "profils/:id", element: <ProfilePage /> },
        { path: "roles", element: <Roles /> },
        { path: "roles/nouveau", element: <NewRole /> },
        { path: "roles/:id", element: <RolePage /> },
        { path: "equipes", element: <Teams /> },
        { path: "equipes/nouveau", element: <NewTeam /> },
        { path: "equipes/:id", element: <TeamPage /> },
        { path: "connexion", element: <Providers /> },
        { path: "connexion/nouveau", element: <NewProvider /> },
        { path: "connexion/:id", element: <ProviderPage /> },
        { path: "emails", element: <Emails /> },
        { path: "emails/apparence", element: <EmailLookPage /> },
        { path: "emails/:message/:language", element: <EmailPage /> },
        { path: "donnees-personnelles", element: <RetentionPage /> },
        { path: "donnees-rapports", element: <FeedPage /> },
        { path: "donnees-rapports/vues/:id", element: <ViewPage /> },
        { path: "services-webhook", element: <Webhooks /> },
        { path: "services-webhook/nouveau", element: <NewWebhookService /> },
        { path: "services-webhook/:id", element: <WebhookServicePage /> },
        { path: "connexions-api", element: <CompanyConnections /> },
        { path: "connexions-api/:id", element: <CompanyConnection /> },
        { path: "environnements", element: <EnvironmentsPage /> },
        { path: "environnements/depot", element: <RepositoryPage /> },
        { path: "environnements/:id", element: <EnvironmentPage /> },
        { path: "environnements/:id/copier", element: <NewCopyPage /> },
        { path: "environnements/:id/production", element: <UpdatePage /> },
        { path: "evenements", element: <Journal /> },
        { path: "evenements/blocages", element: <Blockages /> },
        { path: "evenements/blocages/:id", element: <BlockedQueue /> },
        { path: "evenements/possibles", element: <EventCatalogue /> },
        { path: "evenements/a-venir", element: <Coming /> },
        { path: "evenements/:id", element: <JournalEntry /> },
      ])],
    },
    { path: "*", element: <UnknownPage /> },
  ])],
};
const everywhere = [
  { path: "/connexion/:providerId", element: <ProviderReturn /> },
  { path: "/invitation", element: <Invitation /> },
  { path: FORGOTTEN_PAGE, element: <ForgottenPassword /> },
  { path: "/relais", element: <Relay /> },
  { path: TERMS_PAGE, element: <LegalText document="terms" /> },
  { path: NOTICE_PAGE, element: <LegalText document="notice" /> },
];
/** Nothing there as long as the person has new terms of use to accept. */
const afterTerms = (children: RouteObject[]): RouteObject => ({
  element: (
    <WithTerms>
      <Outlet />
    </WithTerms>
  ),
  children,
});
/** Outside a tenant, in the language of the browser. */
const inBrowserCulture = (children: RouteObject[]): RouteObject => ({
  element: (
    <WithCulture culture={browserCulture()}>
      <Outlet />
    </WithCulture>
  ),
  errorElement: <WholeCrash />,
  children,
});
const generalAddress = () => [
  inBrowserCulture([
    ...everywhere,
    { path: "/inscription", element: <SignUp /> },
    // Whoever administers the CRM can still correct them.
    { path: LEGAL_PAGE, element: <Administration page="legal" /> },
    { path: `${LEGAL_PAGE}/editeur`, element: <Administration page="legalPublisher" /> },
    { path: `${LEGAL_PAGE}/:document/versions`, element: <Administration page="legalVersions" /> },
    { path: `${LEGAL_PAGE}/:document/:language`, element: <Administration page="legalDraft" /> },
    afterTerms([
      { path: "/", element: <Home /> },
      { path: "/connexion", element: <Home /> },
      { path: "/compte/:id", element: <Home /> },
      { path: "/compte/:id/administrateurs", element: <CustomerAdmins /> },
      { path: MY_SIGN_IN_PAGE, element: <MySignIn /> },
      { path: AUTHORIZE_PAGE, element: <AuthorizeAgent modules={modules} /> },
      { path: "/administration", element: <Administration page="site" /> },
      { path: "/administration/pays", element: <Administration page="countries" /> },
      { path: "/administration/comptes-clients", element: <Administration page="customers" /> },
      { path: "/administration/comptes-clients/:id", element: <Administration page="customer" /> },
      { path: "/administration/traduction", element: <Administration page="translation" /> },
      { path: "/administration/e-mails", element: <Administration page="mailer" /> },
      { path: "/administration/sauvegardes", element: <Administration page="backups" /> },
      { path: "/administration/codes-perdus", element: <Administration page="lostCodes" /> },
      { path: "/administration/serveurs", element: <Administration page="servers" /> },
      { path: "/administration/serveurs/nouveau", element: <Administration page="newServer" /> },
      { path: "/administration/serveurs/:id", element: <Administration page="server" /> },
      { path: "/administration/serveurs/:id/modifier", element: <Administration page="editServer" /> },
      { path: "/administration/registres", element: <Administration page="registries" /> },
      { path: "/administration/registres/nouveau", element: <Administration page="newRegistry" /> },
      { path: "/administration/registres/:id", element: <Administration page="registry" /> },
      { path: "/administration/registres/:id/modifier", element: <Administration page="editRegistry" /> },
    ]),
  ]),
  { path: "/:slug", ...tenantPages },
];
const ownAddress = () => [
  inBrowserCulture([
    ...everywhere,
    { path: "/connexion", element: <Navigate to="/" replace /> },
    { path: "/administration/*", element: <ToAdministration /> },
  ]),
  { path: "/", ...tenantPages },
];

export function Screens() {
  const own = usePlace().slug !== null;
  const router = useMemo(() => createBrowserRouter(own ? ownAddress() : generalAddress()), [own]);
  return <RouterProvider router={router} />;
}
