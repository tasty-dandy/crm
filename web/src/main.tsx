import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { ApiError } from "./api/client.ts";
import { onOtherTab } from "./api/session.ts";
import { Arrival } from "./core/relay.tsx";
import { WithSite } from "./core/WithSite.tsx";
import { Screens } from "./Screens.tsx";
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

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <QueryClientProvider client={queryClient}>
      <WithSite>
        <Arrival>
          <Screens />
        </Arrival>
      </WithSite>
    </QueryClientProvider>
  </StrictMode>,
);
