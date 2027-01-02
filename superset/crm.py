"""What ties Superset to the CRM.

- Someone comes with a code that the CRM gave them (`/login/?code=…`). The CRM says who it is, and
  which company they came for: see `crates/kernel/src/auth/report_tool.rs`.
- The CRM is asked about the visit again and again. Once it says no, the person is out.
- Each company has a connection to its database, a role that opens it, and a dataset for each view.
- Each person reads with an account of their own in PostgreSQL, that the CRM makes: see
  `crates/kernel/src/report_readers.rs`. What they see is decided there, not here.

Nobody is an administrator of Superset, and nobody has a password.
"""

import hashlib
import hmac
import json
import logging
import os
import sys
import threading
import time
import urllib.error
import urllib.request
import uuid

logger = logging.getLogger(__name__)

PUBLIC_URL = os.environ.get("CRM_PUBLIC_URL", "").rstrip("/")
INTERNAL_URL = os.environ.get("CRM_INTERNAL_URL", "http://app:3000").rstrip("/")
# Where the CRM shows the reports.
REPORTS = f"{PUBLIC_URL}/rapports"
# The schema of the views, in the database of each company.
SCHEMA = "report"
# In seconds: how long the last answer of the CRM about a visit is good.
TRUSTED = 5
# In seconds.
PATIENCE = 5
# Nobody: an account that PostgreSQL does not have.
NOBODY = "crm_r_nobody"

# Besides those that Superset refuses by itself. An account of a person could not do much with
# them: this is one more barrier.
FUNCTIONS = {
    "current_database", "current_schema", "current_schemas", "current_user", "session_user",
    "current_role", "user", "current_catalog", "current_setting", "set_config", "version",
    "inet_client_addr", "inet_client_port", "inet_server_addr", "inet_server_port",
    "pg_read_file", "pg_read_binary_file", "pg_ls_dir", "pg_stat_file", "pg_sleep",
    "pg_sleep_for", "pg_sleep_until", "pg_terminate_backend", "pg_cancel_backend", "pg_notify",
    "pg_get_viewdef", "pg_get_functiondef", "has_database_privilege", "pg_advisory_lock",
    "pg_advisory_xact_lock", "pg_try_advisory_lock", "pg_try_advisory_xact_lock",
    "pg_advisory_lock_shared", "pg_advisory_xact_lock_shared", "pg_advisory_unlock_all",
    "lo_import", "lo_export", "lo_create", "lo_creat", "lo_open", "lo_from_bytea", "lo_put",
    "lo_get", "lo_unlink", "database_to_xml", "database_to_xmlschema",
    "database_to_xml_and_xmlschema", "schema_to_xml", "schema_to_xmlschema", "query_to_xml",
    "query_to_xmlschema", "query_to_xml_and_xmlschema", "table_to_xml", "table_to_xmlschema",
    "table_to_xml_and_xmlschema", "cursor_to_xml", "dblink", "dblink_exec",
}  # fmt: skip
TABLES = {
    "pg_stat_activity", "pg_roles", "pg_shadow", "pg_authid", "pg_settings", "pg_config",
    "pg_hba_file_rules", "pg_stat_ssl", "pg_stat_replication", "pg_stat_wal_receiver", "pg_user",
    "pg_database", "pg_stat_database", "pg_db_role_setting", "pg_group", "pg_shdescription",
    "pg_auth_members", "pg_proc", "pg_views", "pg_rewrite",
}  # fmt: skip


def sign(key: str, what: str) -> str:
    return hmac.new(key.encode(), what.encode(), hashlib.sha256).hexdigest()


def secret_for(purpose: str) -> str:
    """One for each use, as the CRM makes them."""
    secret = os.environ.get("CRM_REPORTS_SECRET", "")
    if len(secret) < 32:
        sys.exit("CRM_REPORTS_SECRET : 32 caractères au moins")
    return sign(secret, purpose)


def own_database() -> str:
    """Where Superset keeps what people make. The CRM makes it."""
    name = os.environ.get("SUPERSET_DATABASE", "crm_superset")
    host = os.environ.get("SUPERSET_DATABASE_HOST", "postgres:5432")
    return f"postgresql+psycopg2://{name}:{secret_for('database')}@{host}/{name}"


# The CRM.


class Refused(Exception):
    """The CRM does not let this person in, or not any more."""


class Silent(Exception):
    """The CRM does not answer."""


def ask(what: str, body: dict) -> dict | None:
    request = urllib.request.Request(
        f"{INTERNAL_URL}/api/incoming/report-tool/{what}",
        data=json.dumps(body).encode(),
        headers={
            "Authorization": f"Bearer {secret_for('calls')}",
            "Content-Type": "application/json",
        },
    )
    # On the network of the server: never by a proxy.
    direct = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    try:
        with direct.open(request, timeout=PATIENCE) as answer:
            text = answer.read()
    except urllib.error.HTTPError as error:
        if error.code in (401, 403, 404, 409):
            raise Refused from error
        raise Silent from error
    except OSError as error:
        raise Silent from error
    return json.loads(text) if text else None


class Visits:
    """Those that the CRM said yes to a moment ago."""

    def __init__(self) -> None:
        self._until: dict[str, float] = {}
        self._lock = threading.Lock()

    def check(self, visit: str) -> None:
        now = time.monotonic()
        with self._lock:
            if self._until.get(visit, 0) > now:
                return
        ask("check", {"visit": visit})
        with self._lock:
            self._until = {one: until for one, until in self._until.items() if until > now}
            self._until[visit] = now + TRUSTED


visits = Visits()


# Who reads, and what.


def username(tenant: str, person: str) -> str:
    return f"{uuid.UUID(tenant).hex}_{uuid.UUID(person).hex}"


def account(person: str, database: str) -> tuple[str, str]:
    """The account of a person in the database of a company, as the CRM names it, and its password."""
    role = f"crm_r_{person}_{hashlib.md5(database.encode()).hexdigest()[:16]}"
    return role, sign(secret_for("readers"), role)


def as_the_person(uri, params, username, security_manager, source):
    """The connection of a company only has the id of the company: nobody enters with it."""
    tenant, _, person = (username or "").partition("_")
    role, password = NOBODY, "-"
    if person and tenant == uri.username:
        role, password = account(person, uri.database)
    return uri.set(username=role, password=password), params


def only_reads(sql: str, **_) -> str:
    """Refuses whatever is more than reading the views, in what someone writes themselves."""
    from superset.exceptions import SupersetSecurityException
    from superset.errors import ErrorLevel, SupersetError, SupersetErrorType
    from superset.sql.parse import SQLScript

    script = SQLScript(sql, "postgresql")
    tables = {table for statement in script.statements for table in statement.tables}
    allowed = (
        len(script.statements) == 1
        and script.statements[0].is_select()
        and not script.has_mutation()
        and not script.check_functions_present(FUNCTIONS)
        and not script.check_tables_present(TABLES)
        and all(table.schema == SCHEMA and not table.catalog for table in tables)
    )
    if not allowed:
        raise SupersetSecurityException(
            SupersetError(
                message="Un rapport ne lit que les données de l'entreprise.",
                error_type=SupersetErrorType.DATASOURCE_SECURITY_ACCESS_ERROR,
                level=ErrorLevel.ERROR,
            )
        )
    return sql


def same_company(query):
    from flask_login import current_user
    from superset import security_manager

    user = security_manager.user_model
    tenant = getattr(current_user, "username", "").partition("_")[0]
    return query.filter(user.username.startswith(f"{tenant}_", autoescape=True))


def nothing(query):
    from sqlalchemy import false

    return query.filter(false())


# What a company has here.


def _settle_company(session, security_manager, entered: dict):
    """Its connection, its role and its datasets, as the CRM tells them. Gives the role."""
    from superset.models.core import Database

    tenant = uuid.UUID(entered["tenant"])
    database = session.query(Database).filter_by(uuid=tenant).one_or_none()
    if database is None:
        database = Database(uuid=tenant, database_name="")
    name = entered["tenant_name"]
    same_name = session.query(Database).filter(
        Database.database_name == name, Database.uuid != tenant
    )
    if session.query(same_name.exists()).scalar():
        name = f"{name} ({tenant.hex[-8:]})"
    port = entered["port"]
    uri = (
        f"postgresql+psycopg2://{tenant.hex}@{entered['host']}:{port}/{entered['database']}"
    )
    params = {"connect_args": {"sslmode": "require"}} if entered["encrypted"] else {}
    wanted = {
        "database_name": name,
        "sqlalchemy_uri": uri,
        "extra": json.dumps({"engine_params": params, "schemas_allowed_for_csv_upload": []}),
        # It would put the name of the person in the address, where the company is.
        "impersonate_user": False,
        "expose_in_sqllab": False,
        "allow_run_async": False,
        "allow_ctas": False,
        "allow_cvas": False,
        "allow_dml": False,
        "allow_file_upload": False,
    }
    for key, value in wanted.items():
        if getattr(database, key) != value:
            setattr(database, key, value)
    session.add(database)
    session.flush()
    role = security_manager.add_role(f"company_{tenant.hex}")
    opens = security_manager.add_permission_view_menu("database_access", database.perm)
    if opens not in role.permissions:
        role.permissions.append(opens)
    _settle_datasets(session, database, tenant, entered["tables"])
    return role


def _settle_datasets(session, database, tenant: uuid.UUID, tables: list[dict]) -> None:
    """One for each view. One whose view is gone stays, for the reports to work if it comes back."""
    from superset.connectors.sqla.models import SqlaTable, SqlMetric, TableColumn

    known = {
        one.table_name: one
        for one in session.query(SqlaTable).filter_by(database_id=database.id, schema=SCHEMA)
    }
    for table in tables:
        name = table["name"]
        dataset = known.get(name)
        if dataset is None:
            dataset = SqlaTable(
                # The same one in every copy of this installation.
                uuid=uuid.uuid5(tenant, name),
                table_name=name,
                schema=SCHEMA,
                database=database,
                metrics=[SqlMetric(metric_name="count", expression="COUNT(*)", metric_type="count")],
            )
            session.add(dataset)
        columns = {one.column_name: one for one in dataset.columns}
        kinds = {column["name"]: column["kind"].upper() for column in table["columns"]}
        for column, kind in kinds.items():
            dated = kind.startswith(("DATE", "TIMESTAMP"))
            one = columns.get(column)
            if one is None:
                one = TableColumn(column_name=column, groupby=True, filterable=True)
                dataset.columns.append(one)
            if (one.type, bool(one.is_dttm)) != (kind, dated):
                one.type, one.is_dttm = kind, dated
        for column, one in columns.items():
            if column not in kinds and not one.expression:
                dataset.columns.remove(one)
        dates = [column for column, kind in kinds.items() if kind.startswith(("DATE", "TIMESTAMP"))]
        if dataset.main_dttm_col not in dates:
            first = "created_at" if "created_at" in dates else next(iter(dates), None)
            dataset.main_dttm_col = first


def _settle_person(session, security_manager, entered: dict):
    """Gives the person, with what anyone may do here, and the role of their company."""
    from sqlalchemy import text

    tenant = uuid.UUID(entered["tenant"])
    # Two people of a new company may come at the same time.
    session.execute(
        text("SELECT pg_advisory_xact_lock(hashtextextended(:tenant, 0))"), {"tenant": tenant.hex}
    )
    company = _settle_company(session, security_manager, entered)
    name = username(entered["tenant"], entered["person"])
    user = security_manager.find_user(username=name)
    if user is None:
        user = security_manager.user_model(username=name, email=f"{name}@crm.invalid", roles=[])
        session.add(user)
    user.first_name, user.last_name = entered["person_name"][:64], ""
    user.active = True
    for role in (security_manager.find_role("Gamma"), company):
        if role not in user.roles:
            user.roles.append(role)
    session.commit()
    return user


# The way in.


def security_manager():
    from flask import redirect, request, session
    from flask_appbuilder import expose
    from flask_appbuilder.security.decorators import no_cache
    from flask_appbuilder.security.views import AuthRemoteUserView
    from flask_login import login_user, logout_user
    from superset.security import SupersetSecurityManager

    class FromTheCrm(AuthRemoteUserView):
        route_base = "/login"

        @expose("/")
        @no_cache
        def login(self, *_, **__):
            code = request.args.get("code")
            if not code:
                return redirect(REPORTS)
            # Whoever was there is out, even if it was the same person in another company.
            logout_user()
            session.clear()
            try:
                entered = ask("enter", {"code": code})
            except Refused:
                return redirect(REPORTS)
            except Silent:
                return _try_later()
            manager = self.appbuilder.sm
            user = _settle_person(manager.session, manager, entered)
            login_user(user)
            session["visit"] = entered["visit"]
            language = request.args.get("lang")
            if language in self.appbuilder.languages:
                session["locale"] = language
            return redirect(self.appbuilder.get_url_for_index)

    class Manager(SupersetSecurityManager):
        authremoteuserview = FromTheCrm
        register_superset_auth_view = False
        register_superset_registeruser_view = False

    return Manager


def _try_later():
    from flask import Response

    return Response("Le CRM ne répond pas. Réessayez dans un instant.", status=503)


def guard(app) -> None:
    """Nothing is shown outside of a visit that the CRM still allows."""
    from flask import jsonify, redirect, request, session
    from flask_login import logout_user

    def outside():
        logout_user()
        session.clear()
        page = request.method == "GET" and "text/html" in request.headers.get("Accept", "")
        if page:
            return redirect(REPORTS)
        return jsonify(message="Connectez-vous au CRM."), 401

    def check():
        if request.path in ("/health", "/login/") or request.path.startswith("/static/"):
            return None
        visit = session.get("visit")
        if not visit:
            return outside()
        try:
            visits.check(visit)
        except Refused:
            return outside()
        except Silent:
            return _try_later()
        return None

    # Before any other: nobody is known yet.
    app.before_request_funcs.setdefault(None, []).insert(0, check)


def wait() -> None:
    """Until the CRM made the database."""
    import psycopg2

    address = own_database().replace("postgresql+psycopg2", "postgresql")
    told = False
    while True:
        try:
            psycopg2.connect(address, connect_timeout=PATIENCE).close()
            return
        except psycopg2.OperationalError as error:
            if not told:
                print(f"En attente de la base de Superset, que le CRM crée : {error}", flush=True)
                told = True
            time.sleep(2)


if __name__ == "__main__" and sys.argv[1:] == ["wait"]:
    wait()
