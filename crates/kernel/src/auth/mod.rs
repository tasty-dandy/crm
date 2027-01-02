//! Who is calling, for which tenant, and what they may do.
//!
//! A person has one account for all their tenants. They sign in with a
//! password, or with an OpenID Connect provider declared by a tenant, which
//! then only opens that tenant. Each request names the tenant it is about.
//! Other software uses the key of a [connection](connections), which works for a person, or
//! an API token, which has every right. Both belong to a single tenant.

mod access;
mod access_profiles;
mod agents;
mod calls;
mod client_address;
mod codes;
mod connections;
mod currencies;
mod customer_admins;
mod customers;
mod deletion;
mod entrance;
mod external;
mod forgotten;
mod handoff;
mod members;
mod moves;
mod new_tenant;
mod objects;
mod oidc;
mod operator;
mod password;
mod profiles;
mod providers;
mod report_tool;
mod reports;
mod servers;
mod setup;
mod sight;
mod sign_in;
mod sign_up;
mod site;
mod space;
mod teams;
mod tenant;
mod tenant_database;
mod totp;

use access::Rights;
pub use access::{Context, Permission};
pub(crate) use access::{PUBLISHED, authenticate};
pub(crate) use access_profiles::MANAGE_CONNECTIONS;
pub(crate) use access_profiles::PERMISSIONS;
pub(crate) use agents::{discovery, routes as agent_routes, tell_where};
pub(crate) use calls::Calls;
pub use client_address::{ClientAddress, with_client_address};
pub use connections::come_back_as;
pub(crate) use connections::{Reading, note_reading, readings};
pub(crate) use deletion::erase;
pub(crate) use members::has_admin;
pub(crate) use members::routes as member_routes;
pub use members::{
    ROLE, RoleName, check_roles, follow, give, is_active_member, member_with_email, named_with,
    own_role, profiles_follow, role_names, roles_with,
};
pub(crate) use moves::{bring_up, drop_spares, make_room, settle};
pub(crate) use new_tenant::{Copy, Creation, Failure, abandon, retry, see_to_it};
pub use new_tenant::{NewTenant, finish_creations, keep_finishing_creations};
pub(crate) use new_tenant::{address_of, is_being_made};
pub(crate) use objects::{
    EMAIL_LOOK_UPDATED, EMAIL_TEXT_CREATED, EMAIL_TEXT_DELETED, EMAIL_TEXT_UPDATED,
};
pub(crate) use objects::{
    OBJECTS, ROLE_UPDATED, TENANT_CLOSED, TENANT_RETENTION_CHANGED, TENANT_VERSION_CHANGED,
};
pub use oidc::{Oidc, OidcConfig, OidcConfigError};
pub use operator::{
    NewToken, create_tenant, create_token, invite_administrator, remove_code, reset_password,
    revoke_token, set_crm_administrator, set_slug,
};
pub use profiles::{
    Person, actor_name, check_profile, member, own_profile, person, program_name, someone,
};
pub(crate) use profiles::{move_invitations, waiting_invitations};
pub(crate) use providers::routes as provider_routes;
pub(crate) use report_tool::incoming as report_tool_routes;
pub use report_tool::{CREATE_REPORTS, ReportTool, WeakSecret};
pub use reports::{CalledAt, READ_FOR_REPORTS, Reader, check_reader, readers};
pub(crate) use servers::{probe, sizes_by_server};
pub(crate) use setup::routes as setup_routes;
pub(crate) use sign_in::routes as sign_in_routes;
pub(crate) use sign_in::{BeforeTerms, Profile, Services, SignedIn, profile};
pub(crate) use sign_up::count as count_attempt;
pub(crate) use site::check_right;
pub(crate) use site::routes as site_routes;
pub use site::{check_waiting_host, keep_checking_host, set_host};
pub(crate) use space::{Share, SpaceLevel, check_entry, check_room, use_of};
pub use space::{check_change, keep_measuring, measure_tenants, space_left};
pub use teams::{
    TEAM, TeamMember, check_team, member_names, team_member, team_members, team_names,
};
pub use tenant::{Identity, identity};
pub(crate) use tenant_database::{database_exists, drop_again, lock_names, make_again};

use sha2::{Digest, Sha256};

/// 256 random bits, prefixed to tell what they open.
pub(crate) fn new_secret(prefix: &str) -> String {
    format!("{prefix}_{}", hex::encode(rand::random::<[u8; 32]>()))
}

/// How secrets made by [`new_secret`] are stored. A plain hash is enough for
/// them, unlike passwords.
pub(crate) fn hash_secret(secret: &str) -> String {
    hex::encode(Sha256::digest(secret.as_bytes()))
}
