"""How Superset is set up for the CRM. Why: « Superset » in the README, and `crm.py`."""

from urllib.parse import urlsplit

import crm
from flask_appbuilder.security.manager import AUTH_REMOTE_USER

SECRET_KEY = crm.secret_for("sessions")
SQLALCHEMY_DATABASE_URI = crm.own_database()
# The CRM and its server of databases are busy too.
SQLALCHEMY_ENGINE_OPTIONS = {"pool_size": 5, "max_overflow": 5, "pool_pre_ping": True}

# Nobody has a password here: the CRM lets people in, and only the CRM.
AUTH_TYPE = AUTH_REMOTE_USER
AUTH_USER_REGISTRATION = False
CUSTOM_SECURITY_MANAGER = crm.security_manager()
FLASK_APP_MUTATOR = crm.guard
AUTH_RATE_LIMITED = False
FAB_ADD_SECURITY_API = False
# Who someone finds when they look for people: those of their company.
EXTRA_RELATED_QUERY_FILTERS = {"user": crm.same_company, "role": crm.nothing}

# Each one reads with an account of their own, that only has the records they see.
DB_CONNECTION_MUTATOR = crm.as_the_person
SQL_QUERY_MUTATOR = crm.only_reads
DISALLOWED_SQL_FUNCTIONS = {"postgresql": crm.FUNCTIONS}
DISALLOWED_SQL_TABLES = {"postgresql": crm.TABLES}
PREVENT_UNSAFE_DB_CONNECTIONS = True
ROW_LIMIT = 10_000
SQL_MAX_ROW = 50_000

FEATURE_FLAGS = {
    "DASHBOARD_RBAC": True,
    "CACHE_IMPERSONATION": True,
    "CACHE_QUERY_BY_USER": True,
}
# What someone sees changes with their role: nothing that was read is kept.
DATA_CACHE_CONFIG = {"CACHE_TYPE": "NullCache"}
CACHE_CONFIG = {"CACHE_TYPE": "NullCache"}

LANGUAGES = {
    "fr": {"flag": "fr", "name": "Français"},
    "en": {"flag": "us", "name": "English"},
    "es": {"flag": "es", "name": "Español"},
    "de": {"flag": "de", "name": "Deutsch"},
    "it": {"flag": "it", "name": "Italiano"},
}

# Its address is that of Cloudflare, or of whatever is in front.
ENABLE_PROXY_FIX = True
SESSION_COOKIE_NAME = "crm_reports"
SESSION_COOKIE_SECURE = crm.PUBLIC_URL.startswith("https://")
SESSION_COOKIE_SAMESITE = "Lax"
SUPERSET_WEBSERVER_TIMEOUT = 60

_crm = urlsplit(crm.PUBLIC_URL)
# Only the CRM shows what is here inside its pages. Nothing is asked to other sites, but maps.
TALISMAN_CONFIG = {
    "content_security_policy": {
        "base-uri": ["'self'"],
        "default-src": ["'self'"],
        "img-src": ["'self'", "blob:", "data:"],
        "worker-src": ["'self'", "blob:"],
        "connect-src": ["'self'", "https://tile.openstreetmap.org"],
        "object-src": "'none'",
        "style-src": ["'self'", "'unsafe-inline'"],
        "font-src": ["'self'"],
        "script-src": ["'self'", "'strict-dynamic'"],
        "frame-ancestors": ["'self'", f"{_crm.scheme}://{_crm.netloc}"],
    },
    "content_security_policy_nonce_in": ["script-src"],
    # The line above says it better.
    "frame_options": None,
    "force_https": False,
    "session_cookie_secure": SESSION_COOKIE_SECURE,
}
