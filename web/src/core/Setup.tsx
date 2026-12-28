import { useQueryClient } from "@tanstack/react-query";
import { Button, usePageTitle } from "../ui/controls.tsx";
import { AccountForm } from "./AccountForm.tsx";
import { Entrance } from "./Entrance.tsx";
import { setupQuery } from "./queries.ts";
import { t } from "../i18n/index.ts";

/** First opening: nobody can sign in yet. */
export function Setup() {
  usePageTitle(t.core.install);
  const queryClient = useQueryClient();
  return (
    <Entrance title={t.core.install} intro={t.core.installIntro}>
      <AccountForm
        path="/auth/setup"
        passwordLabel={t.core.choosePassword}
        action={t.core.createAccount}
        otherwise={(error) =>
          error.status === 409 && (
            <Button
              primary
              onClick={() => queryClient.setQueryData(setupQuery.queryKey, { needed: false })}
            >
              {t.core.goToSignIn}
            </Button>
          )
        }
      />
    </Entrance>
  );
}
