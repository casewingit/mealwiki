# 밀위키 / MealWiki (`mealwiki.wingcraft.co`)

**같은 공장, 다른 브랜드.** 밀위키는 소비자가 이미 알고 있는 유명 브랜드 식품과 **같은 제조사에서 만든 대체품**을 식약처 공공데이터로 직접 찾아 모아둔 장보기 큐레이션 서비스입니다. 기존 밀프랩 계산기와 요리가계부는 `/calculator`에서 그대로 이용할 수 있습니다.

---

## 1. 서비스 정체성 (Product Identity)

> **"유명 브랜드 대신 살 만한 같은 제조사 대체품, 우리가 식약처 자료로 찾아서 모아놨습니다."**

### ① 기준(앵커) 중심의 대체품 발견 UX
- 소비자는 낯선 자체상품(PB) 이름을 외워서 찾지 않습니다. 평소 장바구니에 담던 **유명 브랜드 제품**(예: 목우촌 주부9단, 파스퇴르 바른목장, 사조대림 크라비아, 사조오양 베이컨)을 기준으로 삼습니다.
- 밀위키는 텍스트 위주의 단순 데이터베이스 나열을 지양하고, **유명 브랜드 제품을 기준(앵커)으로 세운 뒤 그 아래 우리가 찾아낸 같은 제조사 대체품을 그룹으로 묶어 제시**합니다.
- 각 대체품은 **최근 확인 시점, 제조사, 신고 원재료 대조 결과, 실시간 가격(쿠팡 연동 시), 구매 바로가기 CTA**를 한 흐름으로 연결해 "왜 클릭하고 확인해야 하는지"를 직관적으로 전달합니다.

### ② 역할을 분리한 두 가지 유입 트랙
- **트랙 1 (검색 / AI 인용 유입 — 팩트 상세 및 제조사 페이지)**: 구글, 빙 롱테일 검색과 대화형 AI 웹검색 출처 인용을 통해 특정 상품이나 제조사를 확인하러 들어온 사용자에게 품목보고번호, 제조원, 신고 원재료, 영양성분 근거를 투명하게 제공합니다.
- **트랙 2 (탐색 / 구경 유입 — 홈 및 엄선 큐레이션)**: 커뮤니티와 SNS 등에서 실패 없는 가성비 대체품을 탐색하는 사용자가 훑어보며 새로운 대체품을 발견하고 바로 구매 판단으로 이어질 수 있는 큐레이션 경험을 제공합니다.

### ③ 식약처 팩트체크 4단계 기준 (과장 배제)
- 식약처 공공 API의 신고 원재료명에는 배합 비율이 공개되지 않으므로, 백분율(%)을 앞세워 맛과 레시피가 완전히 같다고 단정하지 않습니다.
- 모든 대조 결과는 신고 원재료 목록 기준으로 4단계로 정직하게 구분하며, `같은 제조사여도 배합 비율과 중량은 다를 수 있음`을 상시 고지합니다.
  1. **원재료 목록 일치**: 신고 원재료 항목이 모두 동일
  2. **원재료 대부분 일치**: 주요 원재료 대부분이 공통
  3. **원재료 일부 차이**: 일부 원재료 구성에 차이 존재
  4. **같은 제조사, 다른 레시피**: 제조사는 같으나 원재료 구성이 상이

### ④ 핵심 범위와 전환 동선
- 메인 구조는 **대체품 원재료 대조 / 쿠팡 자체상품 제조사 / 제조사별 목록** 3개 축에 집중합니다.
- 쿠팡 파트너스 공식 API와 딥링크는 개별 상품 단위의 가격 조회 및 전환을 지원하므로(다중 상품 일괄 장바구니 담기 미지원), 대체품 발견 후 **개별 상품의 최신 가격과 판매 페이지로 즉시 연결하는 CTA**를 핵심 전환 동선으로 삼습니다.

---

## 2. 기술 스택 선정 이유 (Rust + SQLite + React 19)

- **Backend: Rust (`axum 0.8` + `sqlx` SQLite WAL + `rustls`)**
  - 메모리 안전성, 컴파일 타임 타입 검증으로 취약점 표면을 최소화하고, 단일 바이너리로 2015 MacBook Pro 홈서버에서 **약 25MB RAM** 이내로 안정 동작합니다.
  - 별도 DB 컨테이너가 필요 없는 SQLite WAL 모드(`./data/mealwiki.db`, `chmod 600`)로 공격 표면과 메모리 부담을 동시에 줄였습니다.
- **Frontend: React 19 + TypeScript + Vite 6 + Tailwind CSS v4**
  - 자매 사이트인 `tripwiki.wingcraft.co`와 통일된 Pretendard 기반 에디토리얼 라이트 UI 톤을 유지하면서 카탈로그에 노랑/딥잉크 컬러를 적용했습니다.
  - 서버(Rust)가 `/`, `/menu/{id}`, `/share/{code}` 경로에 동적 `<title>`, `og:*` 메타 태그를 직접 주입하므로 카카오톡, 네이버, 구글 미리보기와 SEO가 완벽하게 동작합니다.

---

## 3. 보안 & 개인정보 최소보관 (Zero-PII) 설계

1. **비로그인 즉시 사용**: 계산기, 밀키트 비교, 장보기 체크리스트, 로컬 요리가계부는 로그인 없이 브라우저(`localStorage`)에서 바로 동작합니다.
2. **Google OAuth 2.0 + PKCE(S256) + 개인정보 최소화 (`openid email profile`)**:
   - 표시 이름, 프로필 사진, **마스킹된 이메일(`ab***@gmail.com`)**만 계정 식별 표시용으로 저장합니다.
   - **원문 이메일, Google 고유 ID(`sub`), OAuth 액세스/리프레시 토큰, IP 주소는 DB에 일절 저장하지 않으며**, 계정 키는 서버 비밀키(`AUTH_PEPPER`)로 **HMAC-SHA256 단방향 해시**해 보호합니다.
   - 세션 쿠키는 `HttpOnly; SameSite=Lax; Secure`로 발급되고 DB에는 세션 토큰의 SHA-256 해시만 보관합니다.
   - 계정 설정 모달에서 클릭 한 번으로 모든 클라우드 데이터(`users`, `sessions`, `ledger_entries`, `saved_plans`)를 `ON DELETE CASCADE`로 영구 삭제할 수 있습니다.
3. **웹, 컨테이너 하드닝**:
   - 모든 변경 API(`POST`/`PUT`/`DELETE`)에 `Origin`/`Referer` 검증 + `X-Requested-With: MealWiki` CSRF 이중 방어 적용.
   - 엄격한 CSP(`script-src`에 `'unsafe-inline'` 미허용), `X-Frame-Options: DENY`, `X-Content-Type-Options: nosniff`, HSTS, IP별 Rate Limit, 64KiB 바디 크기 제한.
   - Docker: `127.0.0.1:9004:8000` 루프백 전용, `user: "1000:1000"`, `read_only: true`, `cap_drop: ALL`, `no-new-privileges: true`, 메모리 제한 `256M`.

---

## 4. 홈서버 배포 방법 (`127.0.0.1:9004` → `mealwiki.wingcraft.co`)

```bash
cd /srv/users/hyojin/mealwiki
mkdir -p data
cp .env.example .env

# 필수: 64자리 랜덤 AUTH_PEPPER 생성 후 .env에 입력
openssl rand -hex 32
nano .env
chmod 600 .env

# 빌드 및 실행
docker compose up -d --build

# 헬스체크 확인
docker compose ps
curl -s http://127.0.0.1:9004/api/health
```

### Cloudflare Tunnel 연결
- `mealwiki.wingcraft.co` → `HTTP` → `127.0.0.1:9004`

### CI/CD (main 머지 → 5분 안에 자동 배포)
- 워크플로: [`.github/workflows/ci.yml`](.github/workflows/ci.yml)
  - PR과 `main` 푸시 때 `ubuntu-latest`에서 프론트엔드 빌드(`tsc -b && vite build`)와 Rust `cargo test`로 검증합니다.
  - `main` 푸시에서 테스트를 통과하면 Docker 이미지를 `ghcr.io/casewingit/mealwiki:sha-<커밋>`과 `:main`으로 GHCR에 올립니다.
- 홈서버의 `home-deployer`가 5분마다 확인해, 새 이미지가 있으면 받아서 교체합니다. 서버에서는 빌드하지 않습니다.
  - 결과는 이 저장소 이슈(`deploy:success` / `deploy:failed`)로 남습니다.
  - 배포기 설명: [casewingit/linux-server-setting `deployer/`](https://github.com/casewingit/linux-server-setting/tree/main/deployer)
- 비상시 수동 배포는 [docs/SETUP-AND-DEPLOY.md](docs/SETUP-AND-DEPLOY.md) 2장을 따릅니다.

---

## 5. 선택 연동 설정 (`.env`)

### A. Google 로그인 (캘린더/요리가계부 기기 간 동기화)
1. Google Cloud Console → **API 및 서비스 → 사용자 인증 정보 → OAuth 2.0 클라이언트 ID (웹 애플리케이션)** 생성
2. **승인된 리디렉션 URI**에 아래 주소 등록:
   ```text
   https://mealwiki.wingcraft.co/api/auth/google/callback
   ```
3. `.env`에 `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET` 입력 후 `docker compose up -d`

### B. GA4 & Microsoft Clarity (트래픽 / 계산기 행동 분석)
- `.env`에 아래 두 값을 넣으면 CSP를 유지한 채 안전하게 자동 로드됩니다 (비워두면 외부 스크립트 0개 로드).
  ```env
  GA4_MEASUREMENT_ID=G-XXXXXXXXXX
  CLARITY_PROJECT_ID=abcdefghij
  ```
- 개인 메모/닉네임 입력 영역은 `data-clarity-mask="true"`로 마스킹되어 프라이버시를 보호합니다.
- 자동 추적 이벤트: `page_view`, `select_preset`, `calculate_plan`, `toggle_owned_ingredient`, `click_coupang_link`, `share_plan`, `ledger_add_entry`.

### C. 카카오톡 공유 강화 (선택)
- 기본 상태에서도 **모바일 네이티브 공유 시트 + 카톡용 장보기 요약 텍스트 복사 + 동적 OG 카드 링크(`/share/{code}`)**가 즉시 동작합니다.
- `.env`에 Kakao Developers **JavaScript 키(`KAKAO_JS_KEY`)**를 넣으면 카카오톡 피드 카드 직접 전송으로 자동 업그레이드됩니다.

---

## 6. 쿠팡 파트너스 링크 교체 방법 (재빌드 불필요)

[config/affiliates.json](config/affiliates.json)은 컨테이너에 읽기 전용으로 마운트되어 매 요청 시 즉시 반영됩니다.

- `products.<key>.url`: 각 식재료 팩(`pkg-*`) 및 밀키트(`mk-*`)의 쿠팡 파트너스 단축 링크(`https://link.coupang.com/a/...`) 입력
- `products.<key>.fallback_url`: 품절 대비 대체 상품 링크
- `kitchen_essentials`: 객단가가 높은 밀프랩 주방 필수템(도시락 용기, 주방 저울, 소분 큐브, 지퍼백) 교차 추천 링크
- `coupang_banner.enabled`: `true`로 변경 시 하단 쿠팡 파트너스 다이내믹 캐러셀 배너 활성화
- `price_updated_at`: 가격 기준일 갱신

### 새 항목의 파트너스 링크 만들기

`url`, `fallback_url`에 쿠팡 검색 URL(`https://www.coupang.com/np/search?q=...`)을 넣은 뒤, 아직 파트너스 링크가 아닌 항목만 CSV로 뽑아 변환합니다.

```bash
python3 scripts/coupang_deeplinks.py --export-csv data/coupang-links.csv
# 쿠팡 파트너스 > 링크 생성 > 간편 링크 만들기에서 "쿠팡 URL" 열을 하나씩 변환해 마지막 열에 기록
python3 scripts/coupang_deeplinks.py --import-csv data/coupang-links.csv
```

파트너스 Open API 키가 발급되면 `python3 scripts/coupang_deeplinks.py` 한 번으로 일괄 변환할 수 있습니다(키는 실행 시 화면에 표시되지 않게 입력).

---

## 6. SEO / GEO(AI 검색 크롤러) / 검색 등록

- **크롤러 엔드포인트**:
  - [`/robots.txt`](https://mealwiki.wingcraft.co/robots.txt) (`/api/` 차단, 사이트맵 명시)
  - [`/sitemap.xml`](https://mealwiki.wingcraft.co/sitemap.xml) (홈, 원재료 대조, 제조사별 목록, 쿠팡 자체상품, 장보기 모음 레시피, 정책 페이지)
  - [`/llms.txt`](https://mealwiki.wingcraft.co/llms.txt) (AI 검색 및 에이전트용 서비스 요약과 전체 대조/레시피 디렉터리)
- **검색 등록**:
  - **Google Search Console**: `wingcraft.co` 도메인 속성(Cloudflare DNS TXT 인증)에서 `https://mealwiki.wingcraft.co/sitemap.xml` 제출
  - **네이버 서치어드바이저**: SSR `<head>`의 `<meta name="naver-site-verification" ... />`로 소유 확인 후 `https://mealwiki.wingcraft.co/sitemap.xml` 제출
- **Cloudflare AI 봇 설정 (GEO)**:
  - Cloudflare `AI Crawl Control`에서 `OAI-SearchBot`, `ChatGPT-User`, `PerplexityBot`, `Claude-SearchBot`, `Google-Extended` 등 **검색 및 인용 봇 허용(Allow)** 및 **Cloudflare Managed `robots.txt` 끄기(Off)** 권장
  - `Security → Events`에서 네이버 `Yeti`나 AI 검색봇이 `Bot Fight Mode`에 차단되지 않는지 점검

---

## 7. 상세 Setup / 배포 / 운영 가이드

- 로컬 실행, 수동 배포, `.env` 키 관리, Google Drive 암호화 백업 및 복구, 장애 대응 명령어는 [`docs/SETUP-AND-DEPLOY.md`](docs/SETUP-AND-DEPLOY.md)에 정리되어 있습니다.
- 신규 서비스 런칭, `home-deployer` 합류, GA4/Clarity, 검색 등록, Cloudflare AI 봇 설정 공통 체크리스트는 [casewingit/linux-server-setting `docs/09-launch-seo-analytics-and-ops-playbook.md`](https://github.com/casewingit/linux-server-setting/blob/main/docs/09-launch-seo-analytics-and-ops-playbook.md)를 참고합니다.
