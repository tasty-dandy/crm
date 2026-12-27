import { useQueryClient } from "@tanstack/react-query";
import { request } from "../api/client.ts";
import { signOut } from "../api/session.ts";

export function SignOutButton({ label = "Se déconnecter" }: { label?: string }) {
  const queryClient = useQueryClient();
  return (
    <button
      type="button"
      className="link"
      onClick={() => {
        // Leaves at once; the server closes the session if it can be reached.
        request("POST", "/auth/logout").catch(() => {});
        signOut();
        queryClient.clear();
      }}
    >
      {label}
    </button>
  );
}
