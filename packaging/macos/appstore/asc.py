#!/usr/bin/env python3
"""App Store Connect API steps the App Store workflow runs with the team's API key.

    asc.py provision --bundle-id ID --name NAME --certs PEM --sha1 HASH --out FILE
        Registers the bundle ID if it is missing and makes a fresh "Mac App Store Connect"
        provisioning profile for it, signed by the distribution certificate whose SHA-1 is HASH
        (one of the certificates in PEM). Writes the profile to FILE.
    asc.py withdraw --bundle-id ID --version V
        Pulls the macOS version V out of App Review, if it is there, and waits until it can be
        edited again.
    asc.py submit --bundle-id ID --version V [--wait MINUTES]
        Waits for the newest processed build of version V, chooses it for the version and submits
        the version to App Review.

Environment: APPSTORE_API_KEY_ID, APPSTORE_API_ISSUER, APPSTORE_API_KEY_P8 (the .p8 text).
Needs PyJWT and cryptography. The log is public, so names, team and serial numbers stay out of it.
"""

import argparse
import base64
import json
import os
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

import jwt
from cryptography import x509
from cryptography.hazmat.primitives import hashes

API = "https://api.appstoreconnect.apple.com/v1"


def token():
    now = int(time.time())
    return jwt.encode(
        {"iss": os.environ["APPSTORE_API_ISSUER"], "iat": now, "exp": now + 1100, "aud": "appstoreconnect-v1"},
        os.environ["APPSTORE_API_KEY_P8"],
        algorithm="ES256",
        headers={"kid": os.environ["APPSTORE_API_KEY_ID"], "typ": "JWT"},
    )


def call(method, path, body=None, query=None):
    url = API + path
    if query:
        url += "?" + urllib.parse.urlencode(query)
    data = json.dumps(body).encode() if body is not None else None
    req = urllib.request.Request(url, data=data, method=method)
    req.add_header("Authorization", "Bearer " + token())
    if data is not None:
        req.add_header("Content-Type", "application/json")
    try:
        with urllib.request.urlopen(req, timeout=60) as r:
            raw = r.read()
            return json.loads(raw) if raw else {}
    except urllib.error.HTTPError as e:
        detail = e.read().decode(errors="replace")
        try:
            errs = json.loads(detail).get("errors", [])
            parts = []
            for x in errs:
                parts.append(f"{x.get('title')}: {x.get('detail')}")
                # What App Review still needs (missing fields), listed per resource.
                for errors in (x.get("meta", {}).get("associatedErrors") or {}).values():
                    for a in errors:
                        parts.append(f"  - {a.get('code')}: {a.get('detail')}")
            detail = "\n".join(parts) or detail
        except ValueError:
            pass
        fail(f"{method} {path} -> HTTP {e.code}: {detail}")


def fail(message):
    first, _, rest = message.partition("\n")
    print(f"::error::{first}")
    if rest:
        print(rest)
    sys.exit(1)


def app_id(bundle_id, required=True):
    apps = call("GET", "/apps", query={"filter[bundleId]": bundle_id, "limit": 5})["data"]
    apps = [a for a in apps if a["attributes"]["bundleId"] == bundle_id]
    if not apps:
        if required:
            fail(f"no app with bundle ID {bundle_id} in App Store Connect: create it there first (Apps › + › New App)")
        return None
    return apps[0]["id"]


def version(app, version_string):
    found = call(
        "GET",
        f"/apps/{app}/appStoreVersions",
        query={"filter[platform]": "MAC_OS", "filter[versionString]": version_string, "limit": 5},
    )["data"]
    if not found:
        fail(f"version {version_string} for macOS is not in App Store Connect")
    return found[0]


def provision(args):
    # The distribution certificate the build signs with, by the SHA-1 `security` reports.
    serial = None
    pem = open(args.certs, "rb").read()
    for block in pem.split(b"-----END CERTIFICATE-----"):
        if b"-----BEGIN CERTIFICATE-----" not in block:
            continue
        cert = x509.load_pem_x509_certificate(block + b"-----END CERTIFICATE-----\n")
        if cert.fingerprint(hashes.SHA1()).hex().upper() == args.sha1.upper():
            serial = format(cert.serial_number, "X")
    if serial is None:
        fail("the signing certificate was not found among the imported certificates")

    bundles = call("GET", "/bundleIds", query={"filter[identifier]": args.bundle_id, "limit": 20})["data"]
    bundles = [b for b in bundles if b["attributes"]["identifier"] == args.bundle_id]
    if bundles:
        bundle = bundles[0]["id"]
        print("bundle ID: already registered")
    else:
        bundle = call(
            "POST",
            "/bundleIds",
            {"data": {"type": "bundleIds", "attributes": {"identifier": args.bundle_id, "name": args.name, "platform": "MAC_OS"}}},
        )["data"]["id"]
        print("bundle ID: registered")

    certs = call(
        "GET",
        "/certificates",
        query={"filter[certificateType]": "DISTRIBUTION,MAC_APP_DISTRIBUTION", "limit": 200},
    )["data"]
    match = [c for c in certs if c["attributes"].get("serialNumber", "").lstrip("0").upper() == serial.lstrip("0")]
    if not match:
        fail("the distribution certificate in APPSTORE_APP_CERT_P12 is not in this team's account (revoked or another team)")
    cert_id = match[0]["id"]

    profile_name = f"{args.name} App Store (CI)"
    old = call("GET", "/profiles", query={"filter[name]": profile_name, "limit": 20})["data"]
    for p in old:
        if p["attributes"]["name"] == profile_name:
            call("DELETE", f"/profiles/{p['id']}")
    created = call(
        "POST",
        "/profiles",
        {
            "data": {
                "type": "profiles",
                "attributes": {"name": profile_name, "profileType": "MAC_APP_STORE"},
                "relationships": {
                    "bundleId": {"data": {"type": "bundleIds", "id": bundle}},
                    "certificates": {"data": [{"type": "certificates", "id": cert_id}]},
                },
            }
        },
    )["data"]
    with open(args.out, "wb") as f:
        f.write(base64.b64decode(created["attributes"]["profileContent"]))
    print("provisioning profile: created")
    print("app record in App Store Connect: " + ("present" if app_id(args.bundle_id, required=False) else "MISSING (create it: Apps › + › New App)"))


EDITABLE = {"PREPARE_FOR_SUBMISSION", "READY_FOR_REVIEW", "DEVELOPER_REJECTED", "REJECTED", "METADATA_REJECTED", "INVALID_BINARY"}


def withdraw(args):
    app = app_id(args.bundle_id)
    subs = call("GET", "/reviewSubmissions", query={"filter[app]": app, "filter[platform]": "MAC_OS", "limit": 50})["data"]
    for s in subs:
        state = s["attributes"].get("state")
        if state in {"WAITING_FOR_REVIEW", "IN_REVIEW", "UNRESOLVED_ISSUES"}:
            call("PATCH", f"/reviewSubmissions/{s['id']}", {"data": {"type": "reviewSubmissions", "id": s["id"], "attributes": {"canceled": True}}})
            print(f"review submission ({state}): canceled")
    for _ in range(60):
        v = version(app, args.version)
        state = v["attributes"].get("appVersionState") or v["attributes"].get("appStoreState")
        print(f"version {args.version}: {state}")
        if state in EDITABLE:
            return
        time.sleep(30)
    fail(f"version {args.version} did not become editable in 30 minutes")


REVIEW_FIELDS = ("contactFirstName", "contactLastName", "contactPhone", "contactEmail", "demoAccountRequired", "notes")


def prepare(app, v, review_from):
    """Fills what App Review needs that the API can set: the content rights declaration and the
    review contact, copied from another app of the team (the contact stays out of the log)."""
    attrs = call("GET", f"/apps/{app}")["data"]["attributes"]
    if not attrs.get("contentRightsDeclaration"):
        call("PATCH", f"/apps/{app}", {"data": {"type": "apps", "id": app, "attributes": {"contentRightsDeclaration": "DOES_NOT_USE_THIRD_PARTY_CONTENT"}}})
        print("content rights: no third-party content")
    detail = call("GET", f"/appStoreVersions/{v['id']}/appStoreReviewDetail").get("data")
    if detail or not review_from:
        return
    source_app = app_id(review_from, required=False)
    if not source_app:
        return
    for sv in call("GET", f"/apps/{source_app}/appStoreVersions", query={"filter[platform]": "MAC_OS", "limit": 10})["data"]:
        src = call("GET", f"/appStoreVersions/{sv['id']}/appStoreReviewDetail").get("data")
        if not src:
            continue
        copied = {k: src["attributes"][k] for k in REVIEW_FIELDS if src["attributes"].get(k) is not None}
        call(
            "POST",
            "/appStoreReviewDetails",
            {
                "data": {
                    "type": "appStoreReviewDetails",
                    "attributes": copied,
                    "relationships": {"appStoreVersion": {"data": {"type": "appStoreVersions", "id": v["id"]}}},
                }
            },
        )
        print("App Review contact: copied from the other app")
        return


def submit(args):
    app = app_id(args.bundle_id)
    v = version(app, args.version)
    prepare(app, v, args.review_from)
    deadline = time.time() + args.wait * 60
    build = None
    while True:
        builds = call(
            "GET",
            "/builds",
            query={"filter[app]": app, "filter[preReleaseVersion.version]": args.version, "sort": "-uploadedDate", "limit": 1},
        )["data"]
        if builds:
            state = builds[0]["attributes"].get("processingState")
            print(f"newest build {builds[0]['attributes'].get('version')}: {state}")
            if state == "VALID":
                build = builds[0]
                break
            if state in {"FAILED", "INVALID"}:
                fail("the newest build failed processing")
        else:
            print("no build of this version yet")
        if time.time() > deadline:
            fail("no processed build in time")
        time.sleep(60)
    if build["attributes"].get("usesNonExemptEncryption") is None:
        call("PATCH", f"/builds/{build['id']}", {"data": {"type": "builds", "id": build["id"], "attributes": {"usesNonExemptEncryption": False}}})
    call("PATCH", f"/appStoreVersions/{v['id']}/relationships/build", {"data": {"type": "builds", "id": build["id"]}})
    print(f"version {args.version}: build {build['attributes'].get('version')} chosen")

    subs = call("GET", "/reviewSubmissions", query={"filter[app]": app, "filter[platform]": "MAC_OS", "filter[state]": "READY_FOR_REVIEW", "limit": 5})["data"]
    if subs:
        sub = subs[0]["id"]
    else:
        sub = call(
            "POST",
            "/reviewSubmissions",
            {"data": {"type": "reviewSubmissions", "attributes": {"platform": "MAC_OS"}, "relationships": {"app": {"data": {"type": "apps", "id": app}}}}},
        )["data"]["id"]
    items = call("GET", f"/reviewSubmissions/{sub}/items", query={"limit": 20})["data"]
    if not items:
        call(
            "POST",
            "/reviewSubmissionItems",
            {
                "data": {
                    "type": "reviewSubmissionItems",
                    "relationships": {
                        "reviewSubmission": {"data": {"type": "reviewSubmissions", "id": sub}},
                        "appStoreVersion": {"data": {"type": "appStoreVersions", "id": v["id"]}},
                    },
                }
            },
        )
    call("PATCH", f"/reviewSubmissions/{sub}", {"data": {"type": "reviewSubmissions", "id": sub, "attributes": {"submitted": True}}})
    print(f"version {args.version}: submitted for review")


def status(args):
    app = app_id(args.bundle_id, required=False)
    if not app:
        print(f"{args.bundle_id}: no app record in App Store Connect")
        return
    for v in call("GET", f"/apps/{app}/appStoreVersions", query={"filter[platform]": "MAC_OS", "limit": 5})["data"]:
        a = v["attributes"]
        build = call("GET", f"/appStoreVersions/{v['id']}/build").get("data")
        number = build["attributes"].get("version") if build else "none"
        print(f"{args.bundle_id} {a.get('versionString')}: {a.get('appVersionState') or a.get('appStoreState')}, build {number}")
    for s in call("GET", "/reviewSubmissions", query={"filter[app]": app, "filter[platform]": "MAC_OS", "limit": 10})["data"]:
        a = s["attributes"]
        print(f"  review submission: {a.get('state')} (submitted {a.get('submittedDate') or '-'})")


def main():
    for v in ("APPSTORE_API_KEY_ID", "APPSTORE_API_ISSUER", "APPSTORE_API_KEY_P8"):
        if not os.environ.get(v):
            fail(f"{v} is missing")
    p = argparse.ArgumentParser()
    sub = p.add_subparsers(dest="cmd", required=True)
    a = sub.add_parser("provision")
    a.add_argument("--bundle-id", required=True)
    a.add_argument("--name", required=True)
    a.add_argument("--certs", required=True)
    a.add_argument("--sha1", required=True)
    a.add_argument("--out", required=True)
    w = sub.add_parser("withdraw")
    w.add_argument("--bundle-id", required=True)
    w.add_argument("--version", required=True)
    s = sub.add_parser("submit")
    s.add_argument("--bundle-id", required=True)
    s.add_argument("--version", required=True)
    s.add_argument("--wait", type=int, default=90)
    s.add_argument("--review-from", default="", help="bundle ID of an app whose App Review contact to copy")
    st = sub.add_parser("status")
    st.add_argument("--bundle-id", required=True)
    args = p.parse_args()
    {"provision": provision, "withdraw": withdraw, "submit": submit, "status": status}[args.cmd](args)


if __name__ == "__main__":
    main()
