use chrono::{DateTime, NaiveDate, Utc};
use serde::Serialize;
use ts_rs::TS;

use crate::culture::Labels;
use crate::duplicates::Duplicates;
use crate::events::Title;
use crate::legal::LegalVariable;
use crate::uses::Usage;
use crate::view_reads::ReadView;

/// Why the kernel, or any module, refuses something. Modules have reasons of
/// their own besides. Screens put them into words: each one needs a text in
/// every language of `web/src/i18n/`.
#[derive(Clone, Debug, Serialize, TS)]
#[serde(tag = "reason", rename_all = "snake_case")]
#[ts(export, rename = "KernelReason")]
pub enum Reason {
    Required,
    TooLong {
        max: usize,
    },
    ForbiddenCharacter,
    InvalidEmail,
    OutOfRange {
        min: i64,
        max: i64,
    },
    /// Someone else saved the record since it was read.
    RecordChanged,
    /// It was merged into another one: nothing is done with it any more.
    RecordMerged,
    /// Both records have something that only one can have: nobody chose which one stays.
    MergeChoice,
    /// Someone else added or removed something in a list to put in order.
    ListChanged,
    /// It was done, asked for again or given up meanwhile.
    MessageNotInError,
    /// Someone asked for it again: what it gives is not known yet.
    MessageReplaying,
    /// What it held about people was taken out of it: nothing can be done with what is left.
    MessageAnonymised,
    /// Nothing is left of what it held.
    MessageErased,
    /// An event at the end of too many others, each leading to the next.
    ChainTooLong {
        max: i32,
    },

    /// Name of a permission, `admin` or `manage_site`.
    MissingPermission {
        permission: &'static str,
    },
    InvalidTenant,
    MissingTenant,
    OtherTenantToken,
    NoAccess,
    /// A provider opened the session: it only opens its own tenant.
    SingleTenantSession,

    LastAdministrator,
    UnknownRole,
    UnknownProfile,
    UnknownTeam,
    /// Not among the active members.
    UnknownMember,
    /// The last day of an absence is over already.
    AbsenceOver,
    /// Whoever saves the record would not see it any more.
    OwnerOutOfSight,
    UnknownPermission {
        name: String,
    },
    RoleNameTaken,
    ProfileNameTaken,
    TeamNameTaken,
    /// Records name this team: what takes its place there has to be told.
    TeamNamed,
    AccessProfileNameTaken,
    /// An access profile that would allow nothing.
    NothingAllowed,
    /// A program never reaches the access profiles nor the connections.
    AccessesForPeople,
    /// None is left to take over from the one deleted.
    LastAccessProfile,
    UnknownAccessProfile,
    /// A key that would already be over.
    LastDayOver,
    /// What a key reads for reports is copied elsewhere: it lasts a year at most.
    ReportsForAYear {
        /// The last day that one made today can have.
        #[ts(type = "string")]
        latest: NaiveDate,
    },
    /// The data for reports is only for a program with a key of its own.
    ReportsNeedKey,
    /// An agent that did not introduce itself, or that sends people elsewhere than it said.
    InvalidAgentRequest,
    /// An address ends up in logs: a key only goes in the header.
    KeyInAddress,
    /// What the screens call is not for programs, which have their own API. Most of
    /// those who get this only read what their program got: `message` is for them.
    ForScreens {
        message: &'static str,
    },
    AlreadyMember,
    AlreadyAdministrator,
    /// Another link for the same person still works.
    AlreadyInvited,

    /// `free` is a similar one that nobody has.
    SlugTaken {
        free: Option<String>,
    },
    SlugReserved,
    SlugFormat,
    CultureRequired,
    ClosedCulture,
    UnknownCountry,
    UnknownCurrency,
    /// The tenant does not work in it.
    CurrencyNotAccepted,
    /// There is always one of reference: another has to take its place first.
    ReferenceCurrency,
    /// Not a name of the IANA database, such as `Europe/Paris`.
    UnknownTimezone,

    AlreadyInstalled,
    /// The administrator of the CRM comes first.
    NotInstalled,
    PasswordLength {
        min: usize,
        max: usize,
    },
    WrongCredentials,
    /// The password is right: the code of the person goes with it.
    CodeExpected,
    /// Or one that was already used.
    WrongCode,
    /// The key was shown too long ago, or another one was since.
    CodeKeyExpired,
    /// The tenant only opens with one, and the person has none.
    CodeRequired,
    /// The tenant only opens to those who come from it.
    ProviderRequired {
        provider: String,
    },
    /// Whoever imposes a provider must have entered with it, and have a code.
    OwnEntranceFirst,
    /// The tenant opens with no other.
    ProviderImposed,
    UnknownPerson,
    /// The person has none.
    NoCode,
    InvalidChallenge,
    InvalidInvitation,
    /// Of a link to choose a new password.
    InvalidPasswordLink,
    AlreadyJoined,
    AccountExists,
    /// This account only signs in with a provider.
    NoPassword,
    /// The terms of use are published, and someone creates an account without accepting them.
    TermsNotAccepted,
    /// Another version was published since the person read them.
    TermsOutdated,
    /// Nothing else is possible in a session until the person accepts the new terms.
    TermsToAccept,
    /// What a legal text names about whoever runs the CRM, and that nobody filled in.
    LegalInformationMissing {
        fields: Vec<LegalVariable>,
    },
    /// Someone else changed or published this legal text meanwhile.
    LegalTextChanged,
    /// Someone signs up with the address of an account.
    EmailTaken,
    /// One customer account for each person.
    CustomerExists,
    /// Nobody gave the customer account anything to create tenants with.
    NoResources,
    /// The customer account has as many tenants as it may.
    TenantLimitReached {
        max: i32,
    },
    /// The customer account has no space left for one more tenant.
    SpaceFull,
    /// Its tenants take so much more that nothing can be added or changed.
    EntryBlocked,

    ProvidersDisabled,
    UnknownProvider,
    ProviderNameTaken,
    NoProviderThere,
    /// Not the end of an e-mail address.
    EmailDomainFormat {
        name: String,
    },
    /// `provider` already receives the people of this domain.
    EmailDomainTaken {
        name: String,
        provider: String,
    },
    /// The provider does not recognise the secret given to the CRM.
    SecretRefused,
    /// Nobody proved yet that signing in with it works.
    ProviderNotTested,
    /// Without it, no administrator could enter any more.
    OnlyEntrance,
    IdentityTaken,
    OtherTenantInvitation,
    InvitedEmailExpected,
    SignInExpired,

    HostFormat,
    SiteNameFormat {
        name: String,
    },
    TooManyNames {
        max: usize,
    },
    SiteNameUsed {
        name: String,
        tenant: String,
    },

    /// `https`, with neither a password nor parameters inside.
    InvalidAddress,
    /// The CRM does not know its own address: the links of e-mails need it.
    NoGeneralAddress,
    /// Nothing sends the e-mails of the CRM.
    NoMailer,
    /// Another CRM keeps its backups there.
    StorageTaken,
    /// Not such as `#1b7a43`.
    InvalidColor,
    /// Neither a PNG nor a JPEG.
    NotAPicture,
    /// In bytes.
    FileTooLarge {
        max: usize,
    },
    /// Of a kind that is never accepted, whatever the field.
    FileKindRefused,
    /// What it holds is not what its name says. In capital letters.
    NotThatKind {
        extension: String,
    },
    FileWithMacros,
    EmptyFile,
    /// The field only accepts these.
    ImagesOnly,
    DocumentsOnly,
    /// What it held was erased, or it was never there.
    FileGone,
    /// The disk of the files is not plugged in, or nothing can be written there.
    FilesUnavailable,
    /// There is no room left on the disk.
    DiskFull,

    /// Nothing can encrypt a password: the server started without its key.
    NoSecretKey,
    RegistryNameTaken,
    /// `name` is that of the registry with the same address.
    RegistryExists {
        name: String,
    },
    /// Like `ghcr.io/example`.
    RegistryAddressFormat,
    /// Everything that is read there is encrypted on the way.
    RegistryNotHttps,
    /// No registry there.
    RegistryNotThere,
    /// Nothing came, or not in time.
    RegistrySilent,
    /// The address leads to an internal network.
    RegistryNotPublic,
    RegistryKeyRefused,
    RegistryRefuses {
        status: u16,
    },
    /// Its answer is not what a registry says, or was cut on the way.
    RegistryUnreadable,
    /// `count` services are from there.
    RegistryInUse {
        count: usize,
    },
    /// `count` companies do not answer: nobody knows whether they use it.
    RegistryUsesUnknown {
        count: usize,
    },
    /// Nobody allows it any more.
    RegistryGone,
    PackageFormat,
    /// Nobody allowed anything out of `address`.
    PackageOutside {
        address: String,
    },
    /// Neither this package nor this version.
    PackageMissing,
    /// It is not there, or it takes a key.
    PackagePrivate,
    /// It holds something else than one file.
    PackageNotService,
    /// `max` is in megabytes.
    PackageTooBig {
        max: usize,
    },
    VersionFormat,
    ServerNameTaken,
    /// `name` is that of the connection to the same server.
    ServerExists {
        name: String,
    },
    ServerHostFormat,
    /// No PostgreSQL there.
    ServerUnreachable,
    ServerUnencrypted,
    /// Wrong user or password, or the server does not let the CRM in.
    ServerRefuses,
    /// `code` is that of PostgreSQL.
    ServerFails {
        code: String,
    },
    ServerCannotCreate,
    ServerTooOld {
        found: i32,
        min: i32,
    },
    ServerInUse {
        count: usize,
    },
    /// `count` customer accounts are to put their tenants there.
    ServerAllocated {
        count: i64,
    },
    /// Someone removed the server meanwhile.
    ServerGone,
    /// `count` databases of tenants are not at the new address.
    ServerLacksDatabases {
        count: usize,
    },
    /// The one of the system database: it stays, and is reached as it is.
    MainServer,

    /// Not `https`, or with a password or parameters inside.
    RepositoryAddress,
    RepositoryUnreachable,
    /// Something answers, but no git repository that the key can see.
    RepositoryNotFound,
    RepositoryKeyRefused,
    /// The key only reads.
    RepositoryReadOnly,
    /// Versions of other settings are there already.
    RepositoryUsed,
    /// Not a name that git takes for a branch.
    RepositoryBranch,
    /// The branch holds something else, or is that of another environment.
    RepositoryBranchUsed,
    /// What the CRM wrote there was changed or removed.
    RepositoryChanged,
    /// The service refuses what the CRM sends, such as on a protected branch.
    RepositoryRejects,
    /// The key given for an address is not sent to another one.
    RepositoryKeyNeeded,

    /// The tenant has copies: settings are tried there first.
    SettingsLocked,
    /// This is only changed in a copy, even by a tenant that has none yet.
    OnlyInCopy,
    /// No program does this, whatever the person that it works for can.
    OnlyPeople,
    /// A version of the settings is being applied: the records wait a moment.
    RecordsPaused,
    /// What people make reports with does not answer.
    ReportToolStopped,
    /// The server of this database does not let the CRM make accounts for those who read.
    NoReportReaders,
    /// This person was anonymised: nothing of their record changes any more.
    Anonymised,
    /// The settings are not being changed in this copy.
    NoOpenBatch,
    /// This copy does not have the last version: changing its settings would
    /// lose what that one brings.
    CopyBehind {
        version: i32,
    },
    /// The settings are being changed in another copy of the same tenant.
    OtherBatchOpen {
        environment: String,
        since: DateTime<Utc>,
    },
    /// The settings of this copy are being changed: it is not a version.
    BatchOpen,
    /// A copy is being made from this one.
    CopyInProgress,
    /// The production has this version already, or a more recent one.
    NothingToApply,
    /// It is not the one that was shown.
    VersionChanged,
    /// The production is already getting another version.
    UpdateInProgress,
    /// Nobody said what becomes of settings that records have.
    UsedSettings,
    /// The module that has this code can only be put in production once an
    /// administrator accepts it, as it is.
    CodeNotAccepted {
        name: Labels,
    },
    /// Nobody accepted this code for the production: it does not run there.
    CodeStopped,
    /// Other settings rely on this one.
    SettingUsed {
        used_by: Vec<Usage>,
    },
    /// Programs read them, and this takes something from them. Accepted, it is done.
    ViewsRead {
        views: Vec<ReadView>,
    },
    /// Something is to have a single value, and that many records have several.
    SeveralValues {
        #[ts(type = "number")]
        count: i64,
    },
    /// The same, when several things change at once.
    SeveralValuesOf {
        name: Title,
        #[ts(type = "number")]
        count: i64,
    },
    /// Records are the same one twice for this rule.
    DuplicatesOf {
        name: Title,
        duplicates: Duplicates,
    },
    /// Someone just saved another record with the same values.
    ValueTaken,
    /// This is done in the production, not in its copies.
    CopyRefuses,
    /// Copies need versions, and those need a git repository.
    NoRepository,
    /// Nobody gave the customer account anything to make copies with.
    NoCopyResources,
    /// The customer account has as many copies as it may.
    CopyLimitReached {
        max: i32,
    },
    /// The copies of the customer account have no space left.
    CopySpaceFull,
    /// Another environment has it.
    CopyNameTaken,
    /// An access token is nobody: who would open the copy?
    PersonExpected,
}
