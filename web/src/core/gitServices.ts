/** Where a git service lets people make a key that can write to a repository. */
export interface GitService {
  name: string;
  /** The page, filled in as far as the service allows. */
  keyPage: string;
}

const YEAR = 365;

/** `null` for an address that is not complete, or of a service that is not known. */
export function gitServiceOf(address: string, tenant: string): GitService | null {
  let url: URL;
  try {
    url = new URL(address.trim());
  } catch {
    return null;
  }
  const [owner, repository] = url.pathname.split("/").filter(Boolean);
  if (url.protocol !== "https:" || !owner || !repository) return null;
  // GitHub takes no more.
  const name = `CRM ${tenant}`.slice(0, 40);
  const page = (path: string, filled: Record<string, string> = {}) => {
    const page = new URL(path, url.origin);
    page.search = new URLSearchParams(filled).toString();
    return page.href;
  };
  if (url.hostname === "github.com" || url.hostname === "www.github.com") {
    return {
      name: "GitHub",
      keyPage: page("/settings/personal-access-tokens/new", {
        name,
        target_name: owner,
        expires_in: String(YEAR),
        contents: "write",
      }),
    };
  }
  // Many companies have their own, such as gitlab.example.com.
  if (url.hostname.split(".").includes("gitlab")) {
    return {
      name: "GitLab",
      keyPage: page("/-/user_settings/personal_access_tokens", {
        name,
        scopes: "write_repository",
      }),
    };
  }
  if (url.hostname === "codeberg.org") {
    return { name: "Codeberg", keyPage: page("/user/settings/applications") };
  }
  return null;
}
