import { MutationCache, QueryCache, QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { ApiError, isRefused } from "./api/error.ts";
import { refusedOnce } from "./api/overrides.ts";
import { onOtherTab } from "./api/session.ts";
import { browserCulture, showIn } from "./core/culture.ts";
import { profileQuery } from "./core/queries.ts";
import { Arrival } from "./core/relay.tsx";
import { WithSite } from "./core/WithSite.tsx";
import { Screens } from "./Screens.tsx";
import "./styles.css";

/** New terms to accept, published meanwhile: the profile says which, and the page asks. */
const askTerms = (error: unknown) => {
  if (isRefused(error, "terms_to_accept")) void queryClient.invalidateQueries(profileQuery);
};

const queryClient = new QueryClient({
  queryCache: new QueryCache({ onError: askTerms }),
  mutationCache: new MutationCache({
    onError: (error, variables, _, mutation) => {
      askTerms(error);
      return refusedOnce(error, mutation, () => mutation.execute(variables));
    },
  }),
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

const root = document.getElementById("root")!;
showIn(browserCulture()).then(
  () =>
    createRoot(root).render(
      <StrictMode>
        <QueryClientProvider client={queryClient}>
          <WithSite>
            <Arrival>
              <Screens />
            </Arrival>
          </WithSite>
        </QueryClientProvider>
      </StrictMode>,
    ),
  () => {
    // Nothing can be translated.
    root.textContent = "Rechargez la page. · Please reload the page.";
  },
);
