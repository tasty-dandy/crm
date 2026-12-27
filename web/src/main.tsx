import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { createBrowserRouter } from "react-router";
import { RouterProvider } from "react-router/dom";
import { ApiError } from "./api/client.ts";
import { onOtherTab } from "./api/session.ts";
import { Home } from "./core/Home.tsx";
import { Invitation } from "./core/Invitation.tsx";
import { ProviderReturn } from "./core/oidc.tsx";
import { FirstPage, TenantShell, UnknownPage } from "./core/TenantShell.tsx";
import { modules } from "./modules/index.ts";
import "./styles.css";

const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      // Trying again only helps when the server could not answer.
      retry: (failures, error) =>
        failures < 2 && error instanceof ApiError && (error.status === 0 || error.status >= 500),
      // Asks even when the browser believes to be offline: the failure is then shown.
      networkMode: "always",
    },
    mutations: { networkMode: "always" },
  },
});
// Someone else may be signed in now.
onOtherTab(() => void queryClient.resetQueries());

const router = createBrowserRouter([
  { path: "/", element: <Home /> },
  { path: "/connexion", element: <Home /> },
  { path: "/connexion/:providerId", element: <ProviderReturn /> },
  { path: "/invitation", element: <Invitation /> },
  {
    path: "/:slug",
    element: <TenantShell modules={modules} />,
    children: [
      { index: true, element: <FirstPage modules={modules} /> },
      ...modules.flatMap((module) => module.routes),
      { path: "*", element: <UnknownPage /> },
    ],
  },
]);

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <QueryClientProvider client={queryClient}>
      <RouterProvider router={router} />
    </QueryClientProvider>
  </StrictMode>,
);
