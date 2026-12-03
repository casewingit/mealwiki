# 밀위키 / MealWiki (`mealwiki.wingcraft.co`)

**같은 공장, 다른 브랜드.** 식약처에 신고된 원재료로 검수한 1:1 비교 77쌍, 공장 39곳, 쿠팡 자체상품 전수조사 6개, 업소용 쟁여템 12선을 제공합니다. 가격은 선택적 쿠팡 파트너스 연동으로 확인하고, 연동 전에도 원재료와 영양성분을 비교할 수 있습니다. 기존 밀프랩 계산기와 요리가계부는 `/calculator`에서 이용하세요.

---

## 1. 기술 스택 선정 이유 (Rust + SQLite + React 19)

- **Backend: Rust (`axum 0.8` + `sqlx` SQLite WAL + `rustls`)**
  - 메모리 안전성, 컴파일 타임 타입 검증으로 취약점 표면을 최소화하고, 단일 바이너리로 2015 MacBook Pro 홈서버에서 **약 25MB RAM** 이내로 안정 동작합니다.
  - 별도 DB 컨테이너가 필요 없는 SQLite WAL 모드(`./data/mealwiki.db`, `chmod 600`)로 공격 표면과 메모리 부담을 동시에 줄였습니다.
- **Frontend: React 19 + TypeScript + Vite 6 + Tailwind CSS v4**
  - 자매 사이트인 `tripwiki.wingcraft.co`와 통일된 Pretendard 기반 에디토리얼 라이트 UI 톤을 유지하면서 카탈로그에 노랑/딥잉크 컬러를 적용했습니다.
  - 서버(Rust)가 `/`, `/menu/{id}`, `/share/{code}` 경로에 동적 `<title>`, `og:*` 메타 태그를 직접 주입하므로 카카오톡, 네이버, 구글 미리보기와 SEO가 완벽하게 동작합니다.

---

## 2. 보안 & 개인정보 최소보관 (Zero-PII) 설계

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

## 3. 홈서버 배포 방법 (`127.0.0.1:9004` → `mealwiki.wingcraft.co`)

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

### GitHub Actions 자동 배포 (`main` 머지 시 자동 실행)
- 워크플로: [`.github/workflows/ci-deploy.yml`](.github/workflows/ci-deploy.yml)
  - PR, `main` 푸시 시 `ubuntu-latest`에서 프론트엔드 빌드(`tsc -b && vite build`) + Rust `cargo test` 자동 검증
  - `main`에 머지되면 홈서버의 Self-Hosted Runner(`labels: home-server`)가 `.env`, `data/`를 보존한 채 자동 백업 → `docker compose up -d --build` → `/api/health` 헬스체크까지 수행합니다 (외부 SSH 포트 개방 불필요).
- 홈서버에 Self-Hosted Runner 최초 1회 등록:
  1. GitHub 저장소 → **Settings → Actions → Runners → New self-hosted runner (Linux x64)**
  2. 홈서버(`hyojin`)에서 안내 명령 실행 시 라벨에 **`home-server`** 추가 후 `sudo ./svc.sh install && sudo ./svc.sh start`로 상시 서비스 등록.

---

## 4. 선택 연동 설정 (`.env`)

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

## 5. 쿠팡 파트너스 링크 교체 방법 (재빌드 불필요)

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

## 6. 상세 Setup / 배포 / 운영 가이드

로컬 실행, GitHub Actions Self-Hosted Runner 등록, `.env` 키 관리, Google Drive 암호화 백업, 복구, 장애 대응 명령어는 [`docs/SETUP-AND-DEPLOY.md`](docs/SETUP-AND-DEPLOY.md)에 정리되어 있습니다.
