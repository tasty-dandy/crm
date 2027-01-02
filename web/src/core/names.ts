import type { MemberProfile } from "../api/types/MemberProfile.ts";
import type { Role } from "../api/types/Role.ts";
import { t } from "../i18n/index.ts";

/** The CRM names itself the two roles that every tenant has, and their profiles. */
export const roleName = ({ is_admin, is_default, name }: Role) =>
  is_admin ? t.common.administrator : is_default ? t.common.member : name;

export const profileName = ({ builtin, name }: Pick<MemberProfile, "builtin" | "name">) =>
  builtin === "admin" ? t.common.administrator : builtin === "default" ? t.common.member : name;
