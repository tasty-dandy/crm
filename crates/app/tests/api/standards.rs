//! Every table of records is an object, or a table linked to one.

use axum::Router;
use crm_kernel::auth;
use crm_kernel::culture::{Culture, Names};
use crm_kernel::events::{ObjectType, Part, names};
use crm_kernel::merging::Holding;
use crm_kernel::structure::{Block, ObjectTable, PartLook, PartTable, Structure};
use crm_kernel::{
    Assignment, Db, Error, Follower, Migration, Module, Permission, Registry, RegistryError,
};
use sqlx::PgPool;

use crate::common::db_of;

const NAMES: Names = Names::new("Chantier", "Site", "Obra", "Baustelle", "Cantiere");
const READ: Permission = Permission::new("sites.read");

crm_kernel::declare_events! { EVENTS:
    UPDATED = "site.updated", names::UPDATED;
}
crm_kernel::declare_events! { VISITS:
    VISITED = "visit.updated", names::UPDATED;
}

/// A module like the next ones, whose code or tables forget something.
struct Sites {
    object: &'static ObjectType,
    tables: &'static [ObjectTable],
    assignments: &'static [Assignment],
    migrations: &'static [Migration],
    followers: &'static [Follower],
    holdings: &'static [Holding],
}

const OBJECT: ObjectType = ObjectType {
    name: "site",
    names: NAMES,
    table: "sites.sites",
    list: None,
    id: "id",
    title: &["name"],
    links: &[],
    fields: &[],
    archivable: true,
    parts: &[Part {
        field: "visits",
        names: NAMES,
        table: "sites.visits",
        owner: "site_id",
        columns: &[],
        links: &[],
        properties: None,
    }],
    properties: None,
    events: EVENTS,
};

const TABLE: ObjectTable = ObjectTable {
    object: "site",
    names: NAMES,
    adds: None,
    read: READ,
    fields: &[],
    values: None,
    parts: &[PartTable {
        field: "visits",
        fields: &[],
        look: PartLook::Table(NAMES),
    }],
};

const HOLDINGS: &[Holding] = &[Holding::follows("sites.visits", "site_id")];

const SQL: &str = "
    CREATE TABLE sites.sites (
        id uuid PRIMARY KEY,
        name text NOT NULL,
        assigned_user_id uuid REFERENCES kernel.members (user_id),
        version int NOT NULL DEFAULT 1,
        created_at timestamptz NOT NULL DEFAULT now(),
        updated_at timestamptz NOT NULL DEFAULT now(),
        archived_at timestamptz
    );
    CREATE TABLE sites.visits (
        id uuid PRIMARY KEY,
        site_id uuid NOT NULL REFERENCES sites.sites (id)
    );
    SELECT kernel.track_table('sites.sites');
    SELECT kernel.track_table('sites.visits', 'site_id');
    SELECT kernel.guard_records('sites.sites');
    SELECT kernel.guard_records('sites.visits');";

impl Sites {
    fn new() -> Self {
        Self {
            object: Box::leak(Box::new(OBJECT)),
            tables: Box::leak(Box::new([TABLE])),
            assignments: &[Assignment {
                object: "site",
                table: "sites.sites",
                column: "assigned_user_id",
                changed: UPDATED,
                read: READ,
                write: READ,
            }],
            migrations: &[],
            followers: &[],
            holdings: HOLDINGS,
        }
    }

    fn with(object: ObjectType) -> Self {
        Self {
            object: Box::leak(Box::new(object)),
            ..Self::new()
        }
    }

    fn made_by(sql: String) -> Self {
        let sql = Box::leak(sql.into_boxed_str());
        Self {
            migrations: Box::leak(Box::new([Migration { version: 1, sql }])),
            ..Self::new()
        }
    }

    fn registry(self) -> Result<Registry, RegistryError> {
        Registry::new(vec![Box::new(self)])
    }
}

impl Module for Sites {
    fn name(&self) -> &'static str {
        "sites"
    }
    fn migrations(&self) -> &'static [Migration] {
        self.migrations
    }
    fn permissions(&self) -> &'static [Permission] {
        &[READ]
    }
    fn holdings(&self) -> &'static [Holding] {
        self.holdings
    }
    fn followers(&self) -> &'static [Follower] {
        self.followers
    }
    fn assignments(&self) -> &'static [Assignment] {
        self.assignments
    }
    fn objects(&self) -> &'static [ObjectType] {
        std::slice::from_ref(self.object)
    }
    fn structure(&self) -> Option<Structure> {
        Some(Structure {
            block: Block {
                key: "sites",
                names: NAMES,
            },
            tables: self.tables,
        })
    }
    fn routes(&self) -> Router<Db> {
        Router::new()
    }
}

#[test]
fn the_program_does_not_start_with_a_table_out_of_the_standards() {
    Sites::new().registry().unwrap();
    for (sites, table, lack) in [
        (
            Sites {
                tables: &[],
                ..Sites::new()
            },
            "sites.sites",
            "follows no standard",
        ),
        (
            Sites {
                tables: Box::leak(Box::new([ObjectTable {
                    parts: &[],
                    ..TABLE
                }])),
                ..Sites::new()
            },
            "sites.visits",
            "follows no standard",
        ),
        (
            Sites {
                assignments: &[],
                ..Sites::new()
            },
            "sites.sites",
            "someone in charge",
        ),
        (
            Sites::with(ObjectType {
                title: &[],
                ..OBJECT
            }),
            "sites.sites",
            "a name",
        ),
        (
            Sites::with(ObjectType {
                archivable: false,
                ..OBJECT
            }),
            "sites.sites",
            "archiving",
        ),
        (
            Sites {
                holdings: &[],
                ..Sites::new()
            },
            "sites.visits.site_id",
            "merged",
        ),
    ] {
        let why = sites.registry().unwrap_err().to_string();
        assert!(why.contains(table) && why.contains(lack), "{why}");
    }
}

#[sqlx::test(migrations = false)]
async fn no_database_opens_with_a_table_out_of_the_standards(pool: PgPool) {
    let make = async |sql: String| {
        let registry = Sites::made_by(sql).registry().unwrap();
        let db = db_of(&pool, &registry).await;
        auth::create_tenant(&db, "Tenant", None, Culture::DEFAULT).await
    };
    let other = "CREATE TABLE sites.tools (id uuid PRIMARY KEY);
                 SELECT kernel.track_table('sites.tools');
                 SELECT kernel.guard_records('sites.tools');";
    for (sql, table, lack) in [
        (
            format!("{SQL}{other}"),
            "sites.tools",
            "follows no standard",
        ),
        (
            SQL.replace("updated_at timestamptz NOT NULL DEFAULT now(),", ""),
            "sites.sites",
            "the column updated_at",
        ),
        (
            SQL.replace("assigned_user_id uuid", "assigned_user_id uuid NOT NULL"),
            "sites.sites",
            "the choice of nobody",
        ),
        (
            SQL.replace("NOT NULL REFERENCES sites.sites (id)", ""),
            "sites.visits",
            "its link: site_id",
        ),
    ] {
        let Err(Error::Internal(why)) = make(sql).await else {
            panic!("accepted without {lack}");
        };
        assert!(why.contains(table) && why.contains(lack), "{why}");
    }
    make(SQL.to_owned()).await.unwrap();
}

/// Rows that each follow a record of any type.
#[sqlx::test(migrations = false)]
async fn what_follows_a_record_tells_which_one(pool: PgPool) {
    let make = async |sql: &'static str| {
        let sites = Sites {
            object: Box::leak(Box::new(ObjectType {
                name: "visit",
                table: "sites.visits",
                archivable: false,
                title: &[],
                parts: &[],
                events: VISITS,
                ..OBJECT
            })),
            tables: &[],
            assignments: &[],
            followers: &[Follower {
                object: "visit",
                table: "sites.visits",
                to: &[("object", "record_id")],
            }],
            holdings: const { &[Holding::stays("sites.visits", "record_id", "only a test")] },
            migrations: Box::leak(Box::new([Migration { version: 1, sql }])),
        };
        let db = db_of(&pool, &sites.registry().unwrap()).await;
        auth::create_tenant(&db, "Tenant", None, Culture::DEFAULT).await
    };
    let Err(Error::Internal(why)) = make(
        "CREATE TABLE sites.visits (id uuid PRIMARY KEY, object text NOT NULL, record_id uuid);
         SELECT kernel.track_table('sites.visits', 'record_id');
         SELECT kernel.guard_records('sites.visits');",
    )
    .await
    else {
        panic!("accepted without what it follows");
    };
    assert!(why.contains("record_id must be NOT NULL"), "{why}");
    make(
        "CREATE TABLE sites.visits (id uuid PRIMARY KEY, object text NOT NULL,
                                    record_id uuid NOT NULL);
         SELECT kernel.track_table('sites.visits', 'record_id');
         SELECT kernel.guard_records('sites.visits');",
    )
    .await
    .unwrap();
}
