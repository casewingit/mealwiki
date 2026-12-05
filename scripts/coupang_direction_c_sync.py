#!/usr/bin/env python3
"""Sync Coupang Partners product links, fallback search links, and recipe links
for MealWiki Direction C (`config/direction_c_affiliates.json`).

Modes:
  - Open API mode (when COUPANG_ACCESS_KEY and COUPANG_SECRET_KEY are set):
      Uses official Partners Open API (`/products/search` and `/deeplink`).
  - CDP browser mode (default on Mac with persistent logged-in Chrome profile):
      Attaches `agent-browser --cdp <port>` to an already-logged-in Chrome window
      (no password files needed; exits with code 42 if session expired).

Examples:
  python3 scripts/coupang_direction_c_sync.py --recipes-only
  python3 scripts/coupang_direction_c_sync.py --products-limit 5 --debug
  python3 scripts/coupang_direction_c_sync.py --refresh-products
"""

from __future__ import annotations

import argparse
import hashlib
import hmac
import json
import os
import re
import subprocess
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_CONFIG = ROOT / "config" / "direction_c_affiliates.json"
DEFAULT_CACHE = ROOT / "data" / "direction-c-sync-cache.json"

AB_BIN = os.environ.get("AGENT_BROWSER_BIN", "/opt/homebrew/bin/agent-browser")
QUICK_LINK_URL = "https://partners.coupang.com/#affiliate/ws/link-to-any-page"
PRODUCT_SEARCH_BASE = "https://partners.coupang.com/#affiliate/ws/link/0/"
API_HOST = "https://api-gateway.coupang.com"
LINK_RE = re.compile(r"https://link\.coupang\.com/a/[A-Za-z0-9]+")

EXIT_AUTH_EXPIRED = 42

# Clean search queries for bulk entries whose display keyword contains slashes/notes
BULK_SEARCH_QUERY = {
    "momstouch-cajun-fries": "맥케인 케이준 후라이 2kg",
    "mcdonalds-hashbrown": "맥케인 해쉬브라운 20입",
    "cinema-nachos-ricos": "리코스 나초칩 454g",
    "cafe-plain-croffle-bridor": "브리도 냉동 크루아상 생지",
    "kfc-hotwing-sase-buffalo": "사세 버팔로 윙봉 1kg",
    "burgerking-onion-ring": "맥케인 어니언링 1kg",
    "yoajung-yogurt-honey-granola": "대용량 요거트 아이스크림",
    "greek-yogurt-bowl": "풀무원다논 그릭요거트 대용량",
    "starbucks-americano-tall": "스타벅스 홀빈 원두 1.13kg",
    "cafe-vanilla-latte": "모닌 바닐라 시럽 1L",
    "cafe-grapefruit-ade": "흥국에프엔비 자몽 베이스 1kg",
    "myungrang-tongmozza-rmr": "명랑핫도그 냉동 통모짜",
}

BRAND_ALIASES = {
    "곰곰": ["곰곰"],
    "탐사": ["탐사"],
    "목우촌": ["목우촌", "주부9단", "주부구단"],
    "파스퇴르": ["파스퇴르", "바른목장"],
    "사조오양": ["사조오양", "오양", "사조", "수라간", "채담"],
    "사조대림": ["사조대림", "대림선", "대림", "크라비아"],
    "사조원": ["사조원", "사조"],
    "진주햄": ["진주햄", "진주", "줄줄이"],
    "남양": ["남양", "드빈치"],
    "연세두유": ["연세두유", "연세"],
    "연세헬스케어": ["연세헬스케어", "연세"],
    "오뚜기": ["오뚜기"],
    "마니커": ["마니커"],
    "선진": ["선진", "선진포크", "선진햄"],
    "선진햄": ["선진햄", "선진", "선진포크"],
    "동원": ["동원", "덴마크"],
    "아워홈": ["아워홈"],
    "세진식품": ["세진식품", "세진", "알통"],
    "롯데웰푸드": ["롯데웰푸드", "롯데", "기린"],
    "롯데햄": ["롯데햄", "롯데", "의성마늘", "스모크하우스"],
    "롯데": ["롯데", "롯데햄", "라퀴진", "롯데웰푸드"],
    "프레시지": ["프레시지"],
    "풀무원다논": ["풀무원다논", "풀무원", "다논"],
    "건국": ["건국", "건국우유"],
    "하림": ["하림"],
    "대림선": ["대림선", "사조대림", "대림"],
    "조흥": ["조흥", "코다노"],
    "okf": ["okf", "오케이에프"],
    "교동": ["교동", "교동식품"],
    "면사랑": ["면사랑"],
    "맥케인": ["맥케인", "mccain"],
    "리코스": ["리코스", "ricos"],
    "브리도": ["브리도", "bridor"],
    "사세": ["사세", "sase"],
    "스타벅스": ["스타벅스", "starbucks"],
    "모닌": ["모닌", "monin"],
    "흥국에프엔비": ["흥국에프엔비", "흥국"],
    "명랑핫도그": ["명랑핫도그", "명랑"],
}

SPELLING_NORMALIZATIONS = [
    ("주부구단", "주부9단"),
    ("주부 9단", "주부9단"),
    ("오리지날", "오리지널"),
    ("후랑크", "프랑크"),
    ("오꼬노미야끼", "오코노미야끼"),
    ("오코노미야키", "오코노미야끼"),
    ("해시브라운", "해쉬브라운"),
    ("크로아상", "크루아상"),
    ("요구르트", "요거트"),
    ("쇠고기", "소고기"),
    ("스파이시", "매콤"),
    ("비엔나소시지", "비엔나 소시지"),
    ("부어스트소시지", "부어스트 소시지"),
    ("프랑크소시지", "프랑크 소시지"),
    ("슬라이스햄", "슬라이스 햄"),
    ("샌드위치햄", "샌드위치 햄"),
    ("김밥햄", "김밥 햄"),
    ("로스구이햄", "로스구이 햄"),
    ("납작떡갈비", "납작 떡갈비"),
    ("왕교자", "교자"),
    ("버팔로윙봉", "버팔로 윙봉"),
    ("버팔로윙", "버팔로 윙"),
    ("국산콩두유", "국산콩 두유"),
    ("아이스티제로", "아이스티 제로"),
    ("제로슈거", "제로"),
]

STOP_TOKENS = {
    "대용량", "냉동", "냉장", "공식", "오리지널", "클래식", "정통", "맛있는",
    "프리미엄", "고소한", "부드러운", "푸짐한", "더큰", "한입", "도톰", "두툼한",
    "한그릇", "한번에먹는", "알찬", "바다향", "듬뿍한", "참나무", "훈연", "건강한",
    "올바른", "실속", "국산", "국산돈", "미국", "태국", "프랑스", "네덜란드",
    "1kg", "2kg", "1l", "20입", "454g", "1.13kg", "720g", "8개입",
}

NEGATIVE_VARIANT_TOKENS = [
    "매운맛", "매콤", "치즈", "불닭", "청양", "갈릭", "마늘", "훈제",
    "저당", "제로", "무가당", "딸기", "초코", "바나나", "블랙", "스모크",
    "어린이", "미니", "김치", "야채", "채소", "고추", "카레", "로제",
    "새우", "홍게", "블루베리", "자스민", "갈비윙", "스틱",
]

EXTRACT_QUICK_JS = """(() => {
  const texts = [document.body ? document.body.innerText : ""];
  for (const el of document.querySelectorAll("input, textarea")) {
    if (el.value) texts.push(el.value);
  }
  const hasUrlInput = !!document.querySelector("#url");
  const hasLoginBtn = Array.from(document.querySelectorAll("button")).some(
    b => (b.innerText || "").replace(/[\\s\\u200b]+/g, "") === "로그인"
  );
  return JSON.stringify({ text: texts.join("\\n"), hasUrlInput, hasLoginBtn, href: location.href });
})()"""

CLICK_QUICK_BTN_JS = """(() => {
  const btns = Array.from(document.querySelectorAll("button"));
  const target = btns.find(
    b => (b.innerText || "").replace(/[\\s\\u200b-\\u200d\\ufeff]+/g, "") === "링크생성"
  );
  if (!target) return "NO_BUTTON";
  if (target.disabled) return "DISABLED";
  target.click();
  return "CLICKED";
})()"""

EXTRACT_CARDS_JS = """(() => {
  const hasLoginBtn = Array.from(document.querySelectorAll("button")).some(
    b => (b.innerText || "").replace(/[\\s\\u200b]+/g, "") === "로그인"
  );
  const items = Array.from(document.querySelectorAll(".product-item")).map((el, idx) => {
    const desc = el.querySelector(".product-description");
    const title = (desc ? desc.innerText : el.innerText || "").replace(/\\s+/g, " ").trim();
    const priceEl = el.querySelector(".sale-price");
    const price = (priceEl ? priceEl.innerText : "").replace(/[^0-9]/g, "");
    const badges = Array.from(el.querySelectorAll(".delivery-badge-block img")).map(i => i.src || "");
    const isRocket = badges.some(s => s.includes("rocket"));
    const isSoldOut = (el.innerText || "").includes("품절") || (el.innerText || "").includes("일시품절");
    const hasGenBtn = !!el.querySelector("button.btn-generate-link");
    return { idx, title, price: price ? parseInt(price, 10) : 0, isRocket, isSoldOut, hasGenBtn };
  });
  const bodySnippet = (document.body ? document.body.innerText : "").slice(0, 500);
  const noResult = bodySnippet.includes("검색 결과가 없습니다") || bodySnippet.includes("상품이 없습니다");
  return JSON.stringify({ hasLoginBtn, count: items.length, noResult, items: items.slice(0, 24), href: location.href });
})()"""


def norm_text(s: str) -> str:
    s = (s or "").lower()
    s = re.sub(r"\([^)]*\)", " ", s)
    s = s.replace("&", " ").replace("/", " ").replace("+", " ").replace(",", " ")
    for src, dst in SPELLING_NORMALIZATIONS:
        s = s.replace(src, dst)
    s = re.sub(r"[^0-9a-z가-힣\s]", " ", s)
    s = re.sub(r"\s+", " ", s).strip()
    return s


def compact(s: str) -> str:
    return re.sub(r"\s+", "", norm_text(s))


def strip_pack_tail(title: str) -> str:
    # Coupang product titles usually follow "Product Name, 500g, 2개"
    parts = [p.strip() for p in title.split(",")]
    kept = []
    for p in parts:
        if re.fullmatch(r"[\d.,]+\s*(g|kg|ml|l|개|개입|팩|입|봉|병|캔|매|구|박스|세트|ea)(\s*x\s*\d+)?", p.lower()):
            break
        kept.append(p)
    return " ".join(kept) if kept else title


def match_candidate(keyword: str, cards: list[dict], debug: bool = False, allow_sold_out: bool = False) -> dict | None:
    kw_norm = norm_text(keyword)
    kw_tokens = [t for t in kw_norm.split() if t]
    if not kw_tokens:
        return None

    brand_token = kw_tokens[0]
    brand_variants = [compact(v) for v in BRAND_ALIASES.get(brand_token, [brand_token])]
    core_tokens = [
        t for t in kw_tokens[1:]
        if t not in STOP_TOKENS and not re.fullmatch(r"\d+(\.\d+)?(g|kg|ml|l|입|개|개입)?", t)
    ]
    # Include all non-brand tokens fallback if core_tokens ended up empty
    if not core_tokens:
        core_tokens = [t for t in kw_tokens[1:] if len(t) >= 2]

    kw_compact = compact(keyword)
    scored = []
    for c in cards:
        if not c.get("title"):
            continue
        if not allow_sold_out and (c.get("isSoldOut") or not c.get("hasGenBtn")):
            continue
        base_title = strip_pack_tail(c["title"])
        title_norm = norm_text(base_title)
        title_compact = compact(base_title)

        # 1. Brand check
        if not any(b in title_compact for b in brand_variants):
            continue

        # 2. Core token coverage (also allow optional generic "소시지" when specific type like 비엔나/부어스트/프랑크 matches)
        matched_core = 0
        for tok in core_tokens:
            if tok in title_compact:
                matched_core += 1
            elif tok == "소시지" and any(s in title_compact for s in ("비엔나", "프랑크", "부어스트")):
                matched_core += 1
            elif len(tok) >= 4:
                # Allow 2-char sub-parts for Korean compound nouns (e.g. "납작떡갈비" -> "납작" + "떡갈비")
                halves = [tok[: len(tok) // 2], tok[len(tok) // 2 :]]
                if all(h in title_compact for h in halves if len(h) >= 2):
                    matched_core += 1
        coverage = matched_core / len(core_tokens) if core_tokens else 1.0

        # Require strict match:
        # - 1~2 core tokens: ALL must match (100%)
        # - 3+ core tokens: at least 75% (e.g. 3/4) must match
        min_cov = 1.0 if len(core_tokens) <= 2 else 0.75
        if coverage < min_cov:
            continue

        # 3. Reject unwanted flavor/variant mismatches not present in query
        variant_penalty = 0
        for neg in NEGATIVE_VARIANT_TOKENS:
            if neg in title_compact and neg not in kw_compact:
                variant_penalty += 1
        if variant_penalty >= 2:
            continue
        # Reject single strong flavor/bundle mismatch on product names
        if "+" in c["title"] and "+" not in keyword:
            continue
        if variant_penalty == 1 and any(
            neg in title_compact and neg not in kw_compact
            for neg in ("매운맛", "불닭", "치즈", "딸기", "초코", "바나나", "카레", "로제", "김치", "새우", "홍게", "블루베리", "자스민")
        ):
            continue

        # 4. Prefer exact token match with fewest extra/unexpected words, rocket shipping, and close title length
        exact_tokens = sum(1 for tok in kw_tokens if tok in title_compact)
        extra_words = sum(
            1 for w in title_norm.split()
            if len(w) >= 2 and w not in kw_compact and not any(b == w for b in brand_variants)
        )
        score = (
            round(coverage, 3),
            -variant_penalty,
            exact_tokens,
            -extra_words,
            1 if c.get("isRocket") else 0,
            -abs(len(title_compact) - len(kw_compact)),
        )
        scored.append((score, c))

    if not scored:
        return None
    scored.sort(key=lambda x: x[0], reverse=True)
    if debug:
        for sc, cand in scored[:3]:
            print(f"    [cand] score={sc} rocket={cand['isRocket']} title={cand['title']}", flush=True)
    return scored[0][1]


class AgentBrowserCDP:
    def __init__(self, session: str, cdp: str):
        self.base = [AB_BIN, "--session", session, "--cdp", cdp]

    def run(self, *args, timeout: int = 30) -> str:
        res = subprocess.run([*self.base, *args], capture_output=True, text=True, timeout=timeout)
        if res.returncode != 0:
            raise RuntimeError(f"agent-browser {' '.join(args)} failed: {(res.stderr or res.stdout).strip()}")
        return res.stdout.strip()

    def eval_json(self, js: str) -> dict:
        out = self.run("eval", js)
        try:
            val = json.loads(out)
            if isinstance(val, str):
                return json.loads(val)
            return val
        except Exception:
            return {"raw": out, "text": out}

    def check_logged_in(self):
        self.run("open", QUICK_LINK_URL)
        time.sleep(2.2)
        state = self.eval_json(EXTRACT_QUICK_JS)
        if state.get("hasLoginBtn") or (not state.get("hasUrlInput") and "login" in state.get("href", "").lower()):
            print("ERROR: Coupang Partners session is not logged in (expired).", file=sys.stderr)
            sys.exit(EXIT_AUTH_EXPIRED)

    def make_quick_link(self, search_url: str, prev_links: set[str]) -> str | None:
        state = self.eval_json(EXTRACT_QUICK_JS)
        if state.get("hasLoginBtn"):
            sys.exit(EXIT_AUTH_EXPIRED)
        if not state.get("hasUrlInput"):
            self.run("open", QUICK_LINK_URL)
            time.sleep(2.0)
            state = self.eval_json(EXTRACT_QUICK_JS)
            if state.get("hasLoginBtn"):
                sys.exit(EXIT_AUTH_EXPIRED)
            prev_links.update(LINK_RE.findall(state.get("text", "")))

        self.run("fill", "#url", search_url)
        time.sleep(0.3)
        self.run("eval", CLICK_QUICK_BTN_JS)
        deadline = time.time() + 12.0
        while time.time() < deadline:
            time.sleep(0.6)
            state = self.eval_json(EXTRACT_QUICK_JS)
            links = LINK_RE.findall(state.get("text", ""))
            fresh = [l for l in links if l not in prev_links]
            if fresh:
                prev_links.update(links)
                return fresh[-1]
        return None

    def find_and_make_product_link(self, keyword: str, debug: bool = False) -> tuple[str | None, str | None, str]:
        encoded = urllib.parse.quote(keyword, safe="")
        self.run("open", PRODUCT_SEARCH_BASE + encoded)

        # Wait for cards or empty state
        cards_state = None
        deadline = time.time() + 10.0
        while time.time() < deadline:
            time.sleep(0.7)
            cards_state = self.eval_json(EXTRACT_CARDS_JS)
            if cards_state.get("hasLoginBtn"):
                sys.exit(EXIT_AUTH_EXPIRED)
            if cards_state.get("count", 0) > 0 or cards_state.get("noResult"):
                break

        if not cards_state or cards_state.get("count", 0) == 0:
            if debug:
                print(f"    [debug] no cards returned for {keyword}", flush=True)
            return None, None, "not_found"

        picked = match_candidate(keyword, cards_state["items"], debug=debug)
        if not picked:
            sold_out = match_candidate(keyword, cards_state["items"], debug=False, allow_sold_out=True)
            if sold_out and sold_out.get("isSoldOut"):
                if debug:
                    print(f"    [debug] sold out match for '{keyword}': {sold_out['title']}", flush=True)
                return None, sold_out["title"], "out_of_stock"
            if debug:
                top_titles = [c["title"] for c in cards_state["items"][:3]]
                print(f"    [debug] no exact match for '{keyword}'; top3={top_titles}", flush=True)
            return None, None, "not_found"

        # Click the generate-link button inside the matched product card
        click_js = f"""(() => {{
          const items = document.querySelectorAll('.product-item');
          const el = items[{picked['idx']}];
          if (!el) return 'NO_ITEM';
          const btn = el.querySelector('button.btn-generate-link');
          if (!btn) return 'NO_BTN';
          btn.click();
          return 'CLICKED';
        }})()"""
        status = self.run("eval", click_js)
        if "CLICKED" not in status:
            return None, None, "not_found"

        # Wait for linkgeneration page to render the short link
        deadline = time.time() + 12.0
        while time.time() < deadline:
            time.sleep(0.6)
            out = self.eval_json(EXTRACT_QUICK_JS)
            if "linkgeneration/PRODUCT" in out.get("href", ""):
                links = LINK_RE.findall(out.get("text", ""))
                if links:
                    return links[0], picked["title"], "in_stock"
        return None, None, "not_found"


def api_auth(access_key: str, secret_key: str, method: str, path: str, query: str = "") -> str:
    signed_date = datetime.now(timezone.utc).strftime("%y%m%dT%H%M%SZ")
    sig = hmac.new(secret_key.encode(), (signed_date + method + path + query).encode(), hashlib.sha256).hexdigest()
    return f"CEA algorithm=HmacSHA256, access-key={access_key}, signed-date={signed_date}, signature={sig}"


def api_deeplinks(urls: list[str], access_key: str, secret_key: str, sub_id: str) -> dict[str, str]:
    path = "/v2/providers/affiliate_open_api/apis/openapi/v1/deeplink"
    mapping = {}
    for i in range(0, len(urls), 10):
        batch = urls[i : i + 10]
        req = urllib.request.Request(
            API_HOST + path,
            data=json.dumps({"coupangUrls": batch, "subId": sub_id}).encode(),
            method="POST",
            headers={
                "Authorization": api_auth(access_key, secret_key, "POST", path),
                "Content-Type": "application/json;charset=UTF-8",
            },
        )
        with urllib.request.urlopen(req, timeout=30) as resp:
            payload = json.loads(resp.read().decode())
        if str(payload.get("rCode")) != "0":
            raise RuntimeError(f"Open API deeplink error: {payload}")
        data = payload.get("data") or []
        for idx, item in enumerate(data):
            short = item.get("shortenUrl", "")
            orig = item.get("originalUrl", "")
            if orig not in batch and len(data) == len(batch):
                orig = batch[idx]
            if LINK_RE.fullmatch(short) and orig in batch:
                mapping[orig] = short
        if i + 10 < len(urls):
            time.sleep(2.0)
    return mapping


def search_url_for(keyword: str) -> str:
    return "https://www.coupang.com/np/search?q=" + urllib.parse.quote_plus(keyword.strip())


def load_cache(path: Path) -> dict:
    if path.exists():
        return json.loads(path.read_text(encoding="utf-8"))
    return {"quick_links": {}, "product_links": {}}


def save_cache(path: Path, cache: dict):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(cache, ensure_ascii=False, indent=2), encoding="utf-8")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--config", type=Path, default=DEFAULT_CONFIG)
    parser.add_argument("--cache", type=Path, default=DEFAULT_CACHE)
    parser.add_argument("--session", default="coupang-cdp")
    parser.add_argument("--cdp", default="9222")
    parser.add_argument("--delay", type=float, default=1.4)
    parser.add_argument("--recipes-only", action="store_true", help="Only fill missing recipe_items quick links")
    parser.add_argument("--refresh-products", action="store_true", help="Re-fetch product links even if already cached")
    parser.add_argument("--products-limit", type=int, default=0, help="Limit number of product keywords to process (0 = all)")
    parser.add_argument("--debug", action="store_true")
    args = parser.parse_args()

    cfg = json.loads(args.config.read_text(encoding="utf-8"))
    cache = load_cache(args.cache)
    if args.refresh_products:
        cache["product_links"] = {}

    access_key = os.environ.get("COUPANG_ACCESS_KEY", "").strip()
    secret_key = os.environ.get("COUPANG_SECRET_KEY", "").strip()
    use_api = bool(access_key and secret_key)

    browser = None if use_api else AgentBrowserCDP(args.session, args.cdp)
    if browser:
        browser.check_logged_in()

    # 1. Fill missing recipe_items quick links & missing fallback_urls
    quick_targets = []
    for name, entry in cfg.get("recipe_items", {}).items():
        if not LINK_RE.fullmatch(entry.get("url", "")):
            kw = entry["search_keyword"].strip()
            quick_targets.append(("recipe", name, kw, search_url_for(kw)))

    for slug, entry in cfg.get("twins", {}).items():
        if entry.get("track_via_api") is True and not LINK_RE.fullmatch(entry.get("pb_fallback_url", "")):
            kw = entry["pb_search_keyword"].strip()
            quick_targets.append(("twins_pb_fb", slug, kw, search_url_for(kw)))
        if not LINK_RE.fullmatch(entry.get("nb_fallback_url", "")):
            kw = entry["nb_search_keyword"].strip()
            quick_targets.append(("twins_nb_fb", slug, kw, search_url_for(kw)))

    for slug, entry in cfg.get("bulk", {}).items():
        if not LINK_RE.fullmatch(entry.get("fallback_url", "")):
            kw = BULK_SEARCH_QUERY.get(slug, entry["search_keyword"].strip())
            quick_targets.append(("bulk_fb", slug, kw, search_url_for(kw)))

    unique_quick = {}
    for _, _, kw, surl in quick_targets:
        if surl not in cache["quick_links"]:
            unique_quick.setdefault(surl, kw)

    if unique_quick:
        print(f"[Phase 1] Generating {len(unique_quick)} quick link(s)...", flush=True)
        if use_api:
            mapping = api_deeplinks(list(unique_quick.keys()), access_key, secret_key, "mealwiki")
            cache["quick_links"].update(mapping)
            save_cache(args.cache, cache)
        else:
            prev_links = set()
            for idx, (surl, kw) in enumerate(unique_quick.items(), 1):
                short = browser.make_quick_link(surl, prev_links)
                if short:
                    cache["quick_links"][surl] = short
                    save_cache(args.cache, cache)
                    print(f"  [quick {idx}/{len(unique_quick)}] OK {kw} -> {short}", flush=True)
                else:
                    print(f"  [quick {idx}/{len(unique_quick)}] FAIL {kw}", file=sys.stderr, flush=True)
                if idx < len(unique_quick):
                    time.sleep(args.delay)

    # Apply quick links to cfg
    for kind, key, kw, surl in quick_targets:
        short = cache["quick_links"].get(surl)
        if not short:
            continue
        if kind == "recipe":
            cfg["recipe_items"][key]["url"] = short
        elif kind == "twins_pb_fb":
            cfg["twins"][key]["pb_fallback_url"] = short
        elif kind == "twins_nb_fb":
            cfg["twins"][key]["nb_fallback_url"] = short
        elif kind == "bulk_fb":
            cfg["bulk"][key]["fallback_url"] = short

    # 2. Fetch exact product links (twins PB where track_via_api=true, all twins NB, all bulk)
    if not args.recipes_only and not use_api:
        prod_slots = []
        unique_prod_kws = []
        for slug, entry in cfg.get("twins", {}).items():
            if entry.get("track_via_api") is True:
                kw = entry["pb_search_keyword"].strip()
                prod_slots.append(("twins", slug, "pb_url", kw))
                if kw not in unique_prod_kws:
                    unique_prod_kws.append(kw)
            nb_kw = entry["nb_search_keyword"].strip()
            prod_slots.append(("twins", slug, "nb_url", nb_kw))
            if nb_kw not in unique_prod_kws:
                unique_prod_kws.append(nb_kw)

        for slug, entry in cfg.get("bulk", {}).items():
            kw = BULK_SEARCH_QUERY.get(slug, entry["search_keyword"].strip())
            prod_slots.append(("bulk", slug, "url", kw))
            if kw not in unique_prod_kws:
                unique_prod_kws.append(kw)

        pending_kws = [kw for kw in unique_prod_kws if kw not in cache["product_links"]]
        if args.products_limit > 0:
            pending_kws = pending_kws[: args.products_limit]

        print(
            f"[Phase 2] Product links: total={len(unique_prod_kws)}, cached={len(cache['product_links'])}, pending={len(pending_kws)}",
            flush=True,
        )
        matched_count = 0
        fallback_count = 0
        for idx, kw in enumerate(pending_kws, 1):
            short, title, stock_status = browser.find_and_make_product_link(kw, debug=args.debug)
            cache["product_links"][kw] = {
                "url": short or "",
                "matched_title": title or "",
                "stock_status": stock_status,
            }
            save_cache(args.cache, cache)
            if short:
                matched_count += 1
                print(f"  [prod {idx}/{len(pending_kws)}] MATCH {kw} => {title} -> {short}", flush=True)
            else:
                fallback_count += 1
                print(f"  [prod {idx}/{len(pending_kws)}] FALLBACK ({stock_status}) {kw}", flush=True)
            if idx < len(pending_kws):
                time.sleep(args.delay)

        # Apply product links and stock status to cfg
        for section, slug, field, kw in prod_slots:
            rec = cache["product_links"].get(kw)
            if rec is None:
                continue
            entry = cfg[section][slug]
            prefix = "" if field == "url" else field.removesuffix("url")
            url_val = rec.get("url", "")
            stock_val = rec.get("stock_status") or ("in_stock" if url_val else "not_found")
            entry[field] = url_val
            entry[f"{prefix}stock_status"] = stock_val
            if stock_val == "in_stock":
                entry[f"{prefix}miss_streak"] = 0
            else:
                entry[f"{prefix}miss_streak"] = int(entry.get(f"{prefix}miss_streak") or 0) + 1
        cfg["stock_checked_at"] = datetime.now().strftime("%Y-%m-%d")

        # Update status fields cleanly
        for slug, entry in cfg["twins"].items():
            has_pb_prod = bool(LINK_RE.fullmatch(entry.get("pb_url", "")))
            has_nb_prod = bool(LINK_RE.fullmatch(entry.get("nb_url", "")))
            if entry.get("track_via_api") is True:
                if has_pb_prod and has_nb_prod:
                    entry["status"] = "product_linked"
                elif has_pb_prod or has_nb_prod:
                    entry["status"] = "partial_product_linked"
                else:
                    entry["status"] = "fallback_linked"
            else:
                entry["status"] = "nb_product_linked" if has_nb_prod else "nb_fallback_linked"

        for slug, entry in cfg["bulk"].items():
            entry["status"] = "product_linked" if LINK_RE.fullmatch(entry.get("url", "")) else "fallback_linked"

        print(f"[Phase 2 Summary] newly matched={matched_count}, fallback={fallback_count}", flush=True)

    cfg["updated_at"] = datetime.now().strftime("%Y-%m-%d")
    args.config.write_text(json.dumps(cfg, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"Saved updated config -> {args.config}", flush=True)


if __name__ == "__main__":
    main()
