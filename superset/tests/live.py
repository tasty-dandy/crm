"""Goes from a real CRM to a real Superset, as people do. Both run already, and the CRM is empty:

    CRM_PUBLIC_URL=… CRM_REPORTS_URL=… CRM_REPORTS_SECRET=… python superset/tests/live.py
"""

import json
import os
import re
import time

import requests

CRM = os.environ["CRM_PUBLIC_URL"]
SUPERSET = os.environ["CRM_REPORTS_URL"]
PASSWORD = "a long enough password"


class Person:
    def __init__(self, session: dict, tenant: str | None = None):
        self.token, self.tenant, self.id = session["token"], tenant, session["user"]["id"]

    def call(self, method: str, path: str, body=None, expected=None):
        headers = {"Authorization": f"Bearer {self.token}"}
        if self.tenant:
            headers["X-Tenant"] = self.tenant
        answer = requests.request(method, f"{CRM}/api{path}", json=body, headers=headers)
        if expected is None:
            assert answer.ok, (method, path, answer.status_code, answer.text)
            return answer.json() if answer.text else None
        assert answer.status_code == expected, (method, path, answer.status_code, answer.text)
        return answer.json()

    def address(self, expected=None):
        body = {"tenant_id": self.tenant, "language": "fr"}
        return self.call("POST", "/auth/report-tool", body, expected)

    def visit(self) -> "Visit":
        visit = Visit()
        answer = visit.get(self.address()["url"].removeprefix(SUPERSET))
        assert answer.url.startswith(SUPERSET), answer.url
        assert answer.ok, (answer.status_code, answer.text[:500])
        return visit


class Visit(requests.Session):
    """A browser, in Superset."""

    def get(self, path, **more):
        more.setdefault("headers", {"Accept": "text/html"})
        return super().get(f"{SUPERSET}{path}", **more)

    def data(self, path, **more):
        answer = self.get(path, headers={"Accept": "application/json"}, **more)
        assert answer.ok, (path, answer.status_code, answer.text[:500])
        return answer.json()

    def me(self) -> dict:
        return self.data("/api/v1/me/")["result"]

    def datasets(self) -> dict[str, dict]:
        found = self.data("/api/v1/dataset/?q=(page_size:100)")["result"]
        return {one["table_name"]: one for one in found}

    def chart(self, dataset: int, **query):
        token = self.data("/api/v1/security/csrf_token/")["result"]
        body = {
            "datasource": {"id": dataset, "type": "table"},
            "queries": [{"row_limit": 100, **query}],
            "result_format": "json",
            "result_type": "full",
        }
        return self.post(
            f"{SUPERSET}/api/v1/chart/data",
            json=body,
            headers={"X-CSRFToken": token, "Referer": SUPERSET},
        )

    def names(self, dataset: int) -> list[str]:
        answer = self.chart(dataset, columns=["name"], metrics=[])
        assert answer.ok, (answer.status_code, answer.text[:800])
        return sorted(row["name"] for row in answer.json()["result"][0]["data"])

    def is_out(self) -> bool:
        page = self.get("/superset/welcome/", allow_redirects=False)
        data = self.get("/api/v1/me/", headers={"Accept": "application/json"})
        out = page.status_code == 302 and page.headers["Location"].startswith(CRM)
        assert out == (data.status_code == 401), (page.status_code, data.status_code)
        return out


def install() -> Person:
    account = {"name": "Ada Martin", "email": "ada@example.com", "password": PASSWORD}
    answer = requests.post(f"{CRM}/api/auth/setup", json=account)
    assert answer.ok, answer.text
    return Person(answer.json())


def company(ada: Person, name: str) -> Person:
    if not ada.call("GET", "/auth/customers"):
        ada.call("POST", "/auth/customers", {"name": "Norelia"})
        customer = ada.call("GET", "/auth/customers")[0]
        given = {"server_id": ada.call("GET", "/auth/servers")[0]["id"], "limits": None}
        ada.call("PUT", f"/auth/customers/{customer['id']}/resources", given)
    customer = ada.call("GET", "/auth/customers")[0]
    made = ada.call(
        "POST", "/auth/tenants", {"name": name, "customer_id": customer["id"]}
    )
    for _ in range(60):
        tenants = ada.call("GET", "/auth/me")["tenants"]
        found = next((one for one in tenants if one["name"] == name), None)
        if found:
            return Person({"token": ada.token, "user": {"id": ada.id}}, found["id"])
        time.sleep(1)
    raise AssertionError((name, made))


def join(admin: Person, name: str, permissions: list[str], own: bool) -> Person:
    role = {"name": name, "permissions": permissions, "scopes": {"accounts.read": "own"} if own else {}}
    role = admin.call("POST", "/roles", role)
    profile = admin.call("POST", "/profiles", {"name": name, "role_id": role["id"]})
    invited = {"email": f"{name}@example.com", "profile_id": profile["id"]}
    invited = admin.call("POST", "/users/invitations", invited)
    answer = requests.post(
        f"{CRM}/api/auth/invitation",
        json={"token": invited["token"], "name": name, "password": PASSWORD},
    )
    assert answer.ok, answer.text
    person = Person(answer.json(), admin.tenant)
    person.role, person.profile = role, profile
    return person


def expose_accounts(admin: Person) -> None:
    for one in admin.call("GET", "/feed/exposure")["objects"]:
        if one["object"] == "account":
            keys = [column for column in one["columns"] if column["key"] is not None]
            objects = [
                {
                    "object": "account",
                    "included": [one["key"] for one in keys if one["included"]],
                    "excluded": [one["key"] for one in keys if not one["included"]],
                }
            ]
            admin.call("PUT", "/feed/exposure", {"objects": objects})


def outside() -> None:
    """Without the CRM, nobody enters."""
    visit = Visit()
    assert visit.is_out()
    for path in ("/login/", "/login/?code=rapport_0", "/superset/sqllab/", "/users/list/"):
        answer = visit.get(path, allow_redirects=False)
        assert answer.status_code == 302, (path, answer.status_code)
        assert answer.headers["Location"].startswith(CRM), path
    for provider in ("db", "ldap"):
        body = {"username": "admin", "password": "admin", "provider": provider}
        answer = requests.post(f"{SUPERSET}/api/v1/security/login", json=body)
        assert answer.status_code == 401, answer.text
    answer = requests.post(
        f"{CRM}/api/incoming/report-tool/check",
        json={"visit": "00000000-0000-0000-0000-000000000000"},
        headers={"Authorization": "Bearer wrong"},
    )
    assert answer.status_code == 401, answer.text


def main() -> None:
    outside()
    ada = install()
    first, second = company(ada, "Norelia"), company(ada, "Dijon")
    for one, names in ((first, ["A", "B"]), (second, ["C"])):
        for name in names:
            one.call("POST", "/accounts", {"name": name, "status": "customer"})
        expose_accounts(one)
    bob = join(first, "bob", ["accounts.write", "reports.create"], True)
    bob.call("POST", "/accounts", {"name": "Of Bob", "status": "customer", "assigned_user_id": bob.id})
    max_ = join(first, "max", ["accounts.write"], False)
    assert max_.call("GET", "/report-tool")["open"] is None
    max_.address(403)

    # Who someone is, what they see, and only in the company that they came for.
    here = first.visit()
    assert here.me()["first_name"] == "Ada Martin", here.me()
    accounts = here.datasets()["account"]["id"]
    assert here.names(accounts) == ["A", "B", "Of Bob"]
    there = second.visit()
    others = there.datasets()["account"]["id"]
    assert accounts != others
    assert there.names(others) == ["C"]
    for visit, hidden in ((here, others), (there, accounts)):
        answer = visit.chart(hidden, columns=["name"], metrics=[])
        assert answer.status_code == 403, answer.text
    of_bob = bob.visit()
    assert of_bob.names(accounts) == ["Of Bob"]
    people = of_bob.data("/api/v1/chart/related/owners?q=(filter:'',page_size:50)")["result"]
    assert sorted(one["text"].strip() for one in people) == ["Ada Martin", "bob"], people

    # A code is good once.
    url = first.address()["url"].removeprefix(SUPERSET)
    assert Visit().get(url).ok
    again = Visit()
    again.get(url, allow_redirects=False)
    assert again.is_out()

    # What someone writes themselves only reads the views.
    counted = {"expressionType": "SQL", "label": "n"}
    for sql, good in (
        ("COUNT(DISTINCT name)", True),
        ("MAX(current_setting('app.actor'))", False),
        ("(SELECT count(*) FROM pg_authid)", False),
        ("(SELECT count(*) FROM crm_accounts.accounts)", False),
        ("MAX(pg_get_viewdef('report.account'::regclass))", False),
        ("COUNT(*)) FROM report.account; DELETE FROM report.account; --", False),
    ):
        answer = of_bob.chart(
            accounts, columns=[], metrics=[{**counted, "sqlExpression": sql}]
        )
        assert answer.ok == good, (sql, answer.status_code, answer.text[:300])
    for path in ("/api/v1/sqllab/", "/api/v1/database/"):
        answer = of_bob.get(path, headers={"Accept": "application/json"})
        text = answer.text
        assert not answer.ok or "Dijon" not in text, (path, text[:300])
    # Nothing tells how the data is entered.
    for path in ("/api/v1/database/1", "/api/v1/database/1/connection"):
        text = of_bob.get(path, headers={"Accept": "application/json"}).text
        assert "postgres" not in text.lower(), (path, text[:300])

    # Only the CRM shows it in its pages.
    headers = of_bob.get("/superset/welcome/").headers
    policy = re.search(r"frame-ancestors ([^;]*)", headers["Content-Security-Policy"])
    assert policy and policy[1].split() == ["'self'", CRM], headers
    assert "X-Frame-Options" not in headers, headers
    # The screens of Superset work with it: what makes a report is there, administration is not.
    page = of_bob.get("/superset/welcome/").text
    boot = page.replace("&#34;", '"').replace("&quot;", '"')
    assert "SQL Lab" not in boot or '"SQL Lab"' not in boot, "SQL Lab"
    assert '"Security"' not in boot, "Security"

    # A new role is followed at once.
    body = {**{key: bob.role[key] for key in ("name",)}, "permissions": ["accounts.write"]}
    body["scopes"] = {"accounts.read": "own"}
    first.call("PUT", f"/roles/{bob.role['id']}", body)
    time.sleep(6)
    assert of_bob.is_out()
    bob.address(403)
    body["permissions"] = ["accounts.write", "reports.create"]
    first.call("PUT", f"/roles/{bob.role['id']}", body)
    of_bob = bob.visit()

    # Who leaves the company is out, and who signs out too.
    first.call("DELETE", f"/users/{bob.id}")
    time.sleep(6)
    assert of_bob.is_out()
    assert not here.is_out() and not there.is_out()
    ada.call("POST", "/auth/logout")
    time.sleep(6)
    assert here.is_out() and there.is_out()
    print("ok")


if __name__ == "__main__":
    main()
