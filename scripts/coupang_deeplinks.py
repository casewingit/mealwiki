#!/usr/bin/env python3
"""Convert plain Coupang URLs in config/affiliates.json into Coupang Partners short links.

Uses the official Coupang Partners Open API deeplink endpoint. Only `url` and
`fallback_url` values that are not already `https://link.coupang.com/` links are sent.
The file is edited by exact string replacement, so formatting and key order stay intact.

Keys are read from COUPANG_ACCESS_KEY / COUPANG_SECRET_KEY, or prompted for without echo.

    python3 scripts/coupang_deeplinks.py --dry-run   # list what would be converted
    python3 scripts/coupang_deeplinks.py             # convert and rewrite the file

Without Open API access, make the links by hand in the Partners dashboard instead:

    python3 scripts/coupang_deeplinks.py --export-csv data/coupang-links.csv
    # fill the last column with link.coupang.com links, then
    python3 scripts/coupang_deeplinks.py --import-csv data/coupang-links.csv
"""

import argparse
import csv
import getpass
import hashlib
import hmac
import json
import os
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from datetime import datetime, timezone
from pathlib import Path

API_HOST = "https://api-gateway.coupang.com"
DEEPLINK_PATH = "/v2/providers/affiliate_open_api/apis/openapi/v1/deeplink"
SHORT_PREFIX = "https://link.coupang.com/"
BATCH_SIZE = 10
PAUSE_SECONDS = 2.0  # stay well under the deeplink rate limit

DEFAULT_CONFIG = Path(__file__).resolve().parent.parent / "config" / "affiliates.json"
CSV_HEADER = ["키", "구분", "검색어", "쿠팡 URL (간편 링크 만들기에 붙여넣기)", "파트너스 링크"]


def iter_links(cfg):
    """Yield (key, field, url) for every link that is not yet a Partners short link."""
    entries = [(e.get("id", ""), e) for e in cfg.get("kitchen_essentials", [])]
    entries += list(cfg.get("products", {}).items())
    for key, entry in entries:
        for field in ("url", "fallback_url"):
            value = (entry.get(field) or "").strip()
            if value and not value.startswith(SHORT_PREFIX):
                yield key, field, value


def collect_urls(cfg):
    urls = []
    for _, _, value in iter_links(cfg):
        if value not in urls:
            urls.append(value)
    return urls


def search_keyword(url):
    query = urllib.parse.parse_qs(urllib.parse.urlsplit(url).query).get("q", [""])
    return query[0]


def export_csv(cfg, path):
    with path.open("w", encoding="utf-8-sig", newline="") as fh:
        writer = csv.writer(fh)
        writer.writerow(CSV_HEADER)
        count = 0
        for key, field, url in iter_links(cfg):
            kind = "주 링크" if field == "url" else "대체 링크"
            writer.writerow([key, kind, search_keyword(url), url, ""])
            count += 1
    print(f"Wrote {count} row(s) to {path}")


def read_csv_mapping(path):
    mapping, skipped = {}, 0
    with path.open(encoding="utf-8-sig", newline="") as fh:
        for row in csv.DictReader(fh):
            original = (row.get(CSV_HEADER[3]) or "").strip()
            short = (row.get(CSV_HEADER[4]) or "").strip()
            if original and short.startswith(SHORT_PREFIX) and " " not in short:
                mapping[original] = short
            elif original:
                skipped += 1
    return mapping, skipped


def apply_mapping(path, raw, mapping):
    updated = raw
    for original, short in mapping.items():
        updated = updated.replace(json.dumps(original, ensure_ascii=False), json.dumps(short))
    json.loads(updated)  # refuse to write a broken file
    path.write_text(updated, encoding="utf-8")
    print(f"Wrote {len(mapping)} Partners link(s) to {path}")


def authorization(access_key, secret_key, method, path, query=""):
    signed_date = datetime.now(timezone.utc).strftime("%y%m%dT%H%M%SZ")
    message = signed_date + method + path + query
    signature = hmac.new(secret_key.encode(), message.encode(), hashlib.sha256).hexdigest()
    return (
        f"CEA algorithm=HmacSHA256, access-key={access_key}, "
        f"signed-date={signed_date}, signature={signature}"
    )


def request_deeplinks(urls, access_key, secret_key, sub_id):
    body = json.dumps({"coupangUrls": urls, "subId": sub_id}).encode()
    req = urllib.request.Request(
        API_HOST + DEEPLINK_PATH,
        data=body,
        method="POST",
        headers={
            "Authorization": authorization(access_key, secret_key, "POST", DEEPLINK_PATH),
            "Content-Type": "application/json;charset=UTF-8",
        },
    )
    try:
        with urllib.request.urlopen(req, timeout=30) as resp:
            payload = json.loads(resp.read().decode())
    except urllib.error.HTTPError as err:
        detail = err.read().decode(errors="replace")[:500]
        raise SystemExit(f"Open API HTTP {err.code}: {detail}")

    if str(payload.get("rCode")) != "0":
        raise SystemExit(f"Open API error rCode={payload.get('rCode')}: {payload.get('rMessage')}")

    data = payload.get("data") or []
    mapping = {}
    for index, item in enumerate(data):
        short = item.get("shortenUrl", "")
        if not short.startswith(SHORT_PREFIX):
            continue
        original = item.get("originalUrl", "")
        if original not in urls and len(data) == len(urls):
            original = urls[index]  # API may return a normalized URL; results keep request order
        if original in urls:
            mapping[original] = short
    return mapping


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--config", type=Path, default=DEFAULT_CONFIG)
    parser.add_argument("--sub-id", default="mealwiki", help="Partners subId for channel tracking")
    parser.add_argument("--dry-run", action="store_true")
    parser.add_argument("--export-csv", type=Path, help="write links still to convert to a CSV")
    parser.add_argument("--import-csv", type=Path, help="apply Partners links filled in a CSV")
    args = parser.parse_args()

    raw = args.config.read_text(encoding="utf-8")
    cfg = json.loads(raw)

    if args.export_csv:
        export_csv(cfg, args.export_csv)
        return
    if args.import_csv:
        mapping, skipped = read_csv_mapping(args.import_csv)
        apply_mapping(args.config, raw, mapping)
        remaining = collect_urls(json.loads(args.config.read_text(encoding="utf-8")))
        print(f"{skipped} row(s) without a valid link were skipped; {len(remaining)} URL(s) still plain")
        return

    urls = collect_urls(cfg)
    print(f"{len(urls)} URL(s) to convert in {args.config}")
    if args.dry_run or not urls:
        for url in urls:
            print("  " + url)
        return

    access_key = os.environ.get("COUPANG_ACCESS_KEY") or getpass.getpass("COUPANG_ACCESS_KEY: ")
    secret_key = os.environ.get("COUPANG_SECRET_KEY") or getpass.getpass("COUPANG_SECRET_KEY: ")
    if not access_key or not secret_key:
        raise SystemExit("Access key and secret key are required.")

    mapping = {}
    for start in range(0, len(urls), BATCH_SIZE):
        batch = urls[start : start + BATCH_SIZE]
        result = request_deeplinks(batch, access_key, secret_key, args.sub_id)
        mapping.update(result)
        print(f"  {start + len(batch)}/{len(urls)} requested, {len(mapping)} converted")
        if start + BATCH_SIZE < len(urls):
            time.sleep(PAUSE_SECONDS)

    missing = [u for u in urls if u not in mapping]
    apply_mapping(args.config, raw, mapping)
    if missing:
        print(f"{len(missing)} URL(s) were not converted and were left unchanged:", file=sys.stderr)
        for url in missing:
            print("  " + url, file=sys.stderr)
        sys.exit(1)


if __name__ == "__main__":
    main()
