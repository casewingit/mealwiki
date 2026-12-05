# 밀위키 (`mealwiki.wingcraft.co`) Setup & 배포 운영 가이드

> **서비스 주소**: https://mealwiki.wingcraft.co
> **서버 경로 / 포트**: `/srv/users/hyojin/mealwiki` / `127.0.0.1:9004` → 컨테이너 `8000`
> **컨테이너명 / DB**: `hyojin-mealwiki` / SQLite WAL (`/srv/users/hyojin/mealwiki/data/mealwiki.db`)
> **최종 갱신**: 2026-12-01

---

## 1. 로컬 개발 환경 세팅

### 사전 요구사항
- Node.js 22+ (`npm`)
- Rust stable (`cargo`, `rustc`)

### 프론트엔드 실행 (`http://localhost:5174`)
```bash
cd mealwiki/frontend
npm ci
npm run dev
```

### 백엔드 실행 (`http://127.0.0.1:8000`)
```bash
cd mealwiki/backend
PUBLIC_BASE_URL="http://localhost:5174" \
DATABASE_PATH="../data/mealwiki-dev.db" \
MEALWIKI_STATIC_DIR="../frontend/dist" \
MEALWIKI_AFFILIATES_PATH="../config/affiliates.json" \
AUTH_PEPPER="dev-only-pepper-at-least-32-characters-long" \
cargo run
```

### 테스트 & 프로덕션 빌드 검증
```bash
# 프론트엔드 타입체크 + 번들 빌드
cd mealwiki/frontend && npm run build

# 백엔드 단위, 통합 테스트 (보안 헤더, CSRF, 계산기, 공유 SSR, 계정 삭제 연쇄 파기)
cd ../backend && cargo test --locked
```

---

## 2. 홈서버 배포

평소에는 자동 배포입니다. `main`에 머지하면 CI가 GHCR에 이미지를 올리고, 홈서버의 `home-deployer`가 5분 안에 받아서 교체합니다. 설명은 [linux-server-setting `deployer/`](https://github.com/casewingit/linux-server-setting/tree/main/deployer)에 있습니다. 아래 수동 절차는 자동 배포가 멈췄을 때 쓰는 비상용입니다.

> 수동 배포 전에 자동 배포를 멈춥니다: `sudo systemctl stop home-deployer@hyojin.timer`. 끝나면 다시 켭니다: `sudo systemctl start home-deployer@hyojin.timer`.

### A. 비상 수동 배포: 로컬 Mac에서 `main`을 동기화해 서버에서 빌드
홈서버 폴더는 git 체크아웃이 아니라 파일 복사본입니다. 머지된 `main`을 뽑아 `.env`·`data/`를 남긴 채 덮어쓰고 컨테이너를 다시 빌드합니다.

```bash
# 1. 로컬 Mac에서 머지된 main 추출
cd /Users/case/Documents/my-project/home-server/mealwiki
git fetch origin && git switch main && git pull --ff-only
rm -rf /tmp/mealwiki-export && mkdir -p /tmp/mealwiki-export
git archive HEAD | tar -x -C /tmp/mealwiki-export

# 2. DB 백업 (WAL-안전, sqlite3가 없으면 파일 복사)
ssh home-server 'set -euo pipefail
d=/srv/users/hyojin/mealwiki; b=/srv/users/hyojin/mealwiki-backups; mkdir -p "$b"
if [ -f "$d/data/mealwiki.db" ]; then
  f="$b/pre-$(date +%Y%m%d-%H%M%S).db"
  if command -v sqlite3 >/dev/null; then sqlite3 "$d/data/mealwiki.db" ".timeout 5000" ".backup $f"; else cp "$d/data/mealwiki.db" "$f"; fi
  find "$b" -maxdepth 1 -name "pre-*.db" -mtime +14 -delete || true
fi'

# 3. 코드 동기화 (.env, data/, 빌드 산출물은 서버 것을 유지)
rsync -a --delete \
  --exclude='.git/' --exclude='.env' --exclude='data/' \
  --exclude='config/affiliates.json' \
  --exclude='frontend/node_modules/' --exclude='frontend/dist/' --exclude='backend/target/' \
  /tmp/mealwiki-export/ home-server:/srv/users/hyojin/mealwiki/

# 4. 빌드·재시작 (10분 이상 걸릴 수 있음) 및 헬스체크
ssh home-server 'cd /srv/users/hyojin/mealwiki && docker compose up -d --build && docker image prune -f'
ssh home-server 'curl -fsS http://127.0.0.1:9004/api/health'
curl -fsS https://mealwiki.wingcraft.co/api/health
```

- `npm ci` 단계가 네트워크 문제로 가끔 실패합니다. 실패해도 기존 컨테이너는 그대로 동작하므로 4단계를 다시 실행하면 됩니다.
- 첫 배포라 `.env`가 없으면 `cp .env.example .env` 후 `AUTH_PEPPER`에 `openssl rand -hex 32` 값을 넣고 `chmod 600 .env` 합니다.

### B. Cloudflare Tunnel 라우팅 확인
- Cloudflare 대시보드 → **Tunnels → `home-server` → Public Hostname**:
  - `mealwiki.wingcraft.co` → `HTTP` → `127.0.0.1:9004`
- 외부 HTTPS 헬스체크:
  ```bash
  curl -fsSI https://mealwiki.wingcraft.co/api/health
  ```

---

## 3. GitHub Actions CI/CD

워크플로 파일: [`.github/workflows/ci.yml`](../.github/workflows/ci.yml)

- **`verify`** (PR과 `main` 푸시, `ubuntu-latest`)
  - `frontend`: `npm ci && npm run build` (`tsc -b && vite build`)
  - `backend`: `cargo test --locked`
- **`publish`** (`main` 푸시에서 `verify` 통과 후)
  - `ghcr.io/casewingit/mealwiki:sha-<커밋>`, `:main` 이미지를 빌드해 올립니다. 인증은 기본 `GITHUB_TOKEN`이라 추가 비밀값이 없습니다.
  - 패키지 버전은 최근 10개만 남깁니다.
- **홈서버 반영:** `home-deployer`가 맡습니다. 백업 → 동기화 → 이미지 교체 → 헬스체크 순서로 진행하고, 실패하면 이전 버전으로 되돌립니다. 결과는 이 저장소 이슈로 남습니다.

---

## 4. 운영 환경변수 (`.env`) & 외부 연동 설정

홈서버 파일 위치: `/srv/users/hyojin/mealwiki/.env` (`chmod 600` 필수)

| 변수명 | 필수 여부 | 설명 |
| :--- | :---: | :--- |
| `AUTH_PEPPER` | **필수** | 64자리 랜덤 Hex (`openssl rand -hex 32`). 변경 시 기존 로그인 계정의 `user_key`가 달라지므로 최초 생성 후 고정 |
| `PUBLIC_BASE_URL` | 필수 | `https://mealwiki.wingcraft.co` |
| `GA4_MEASUREMENT_ID` | 선택 | Google Analytics 4 측정 ID (`G-XXXXXXXXXX`). 미설정 시 스크립트 미로드 |
| `CLARITY_PROJECT_ID` | 선택 | Microsoft Clarity 프로젝트 ID. 개인 메모/닉네임은 `data-clarity-mask` 자동 마스킹 |
| `GOOGLE_CLIENT_ID` | 선택 | Google OAuth 2.0 클라이언트 ID (캘린더/요리가계부 동기화) |
| `GOOGLE_CLIENT_SECRET` | 선택 | Google OAuth 2.0 클라이언트 시크릿 |
| `KAKAO_JS_KEY` | 선택 | Kakao Developers JavaScript 키 (미설정 시 모바일 네이티브 공유 + 카톡용 요약 복사로 동작) |
| `ADS_TXT_CONTENT` | 선택 | Google AdSense 승인 후 `/ads.txt` 응답 내용 |
| `COUPANG_ACCESS_KEY` | 선택 | 쿠팡 파트너스 OpenAPI 액세스 키 (서버 전용) |
| `COUPANG_SECRET_KEY` | 선택 | CEA HMAC 서명 키 (서버 전용) |
| `COUPANG_SUB_ID` | 선택 | 서브 ID. 기본값 `mealwiki` |

### `.env` 수정 후 반영
```bash
ssh home-server "cd /srv/users/hyojin/mealwiki && docker compose up -d"
```

### Google OAuth 2.0 등록 값
- **승인된 자바스크립트 원본**: `https://mealwiki.wingcraft.co`
- **승인된 리디렉션 URI**: `https://mealwiki.wingcraft.co/api/auth/google/callback`
- **요청 스코프**: `openid email profile` *(DB에는 표시 이름, 프로필 사진, 마스킹된 이메일 `ab***@gmail.com`, HMAC-SHA256 키만 저장하며 원문 이메일, OAuth 토큰은 저장하지 않음)*

---

## 5. 쿠팡 파트너스 링크 관리

`config/direction_c_affiliates.json`의 `twins.<slug>` 및 `bulk.<slug>`만 가격 트래커와 연결됩니다. 키가 하나라도 없으면 요청하지 않습니다. 두 키가 있으면 `track_via_api: true` 슬롯의 검색어를 순환합니다. 모든 상품과 PB/NB 양쪽을 합쳐 최소 600초 간격, 시간당 최대 6회입니다. 429 또는 403이면 전체 호출을 24시간 중단합니다. 다음 허용 시각과 확인 가격은 SQLite에 보존되며, 조회 화면은 외부 API를 호출하지 않습니다. 가격은 확인 시점의 참고값입니다.

수동 딥링크는 `pb_url`, `nb_url` 또는 업소용 `url`에 검수된 `https://link.coupang.com/...`을 입력하세요. API 결과가 없어도 유효한 링크와 수수료 고지는 표시하지만 확인하지 않은 가격은 표시하지 않습니다. 중량을 검증할 수 없으면 100g 단가를 계산하지 않습니다. API 대상에서 빼려면 `track_via_api: false`로 설정합니다. 이미지가 없으면 로컬 카테고리 아이콘을 표시합니다.

기존 계산기의 `config/affiliates.json`은 별개입니다. 배포 시 두 파일 모두 기존 운영본이 보존됩니다. 이전 버전의 방향 C 설정이 있는 서버는 자동 덮어쓰기되지 않으므로 운영자가 백업 후 승인된 v2 슬롯으로 이관해야 합니다. 키와 비밀값은 저장소에 넣지 마세요.

기존 계산기 설정:

- 위치: `/srv/users/hyojin/mealwiki/config/affiliates.json`
- **제자리 수정(`nano` 등)** 시 매 요청마다 다시 읽으므로 **재빌드/재시작 없이 즉시 반영**됩니다.
- **새 파일로 교체(`scp`, `mv`)**한 경우 Docker 단일 파일 바인드 마운트 특성상 아래 명령으로 1회 재시작하세요:
  ```bash
  ssh home-server "cd /srv/users/hyojin/mealwiki && docker compose restart"
  ```
- 교체 항목:
  - `price_updated_at`: 가격 기준일 갱신
  - `products.<key>.url` / `fallback_url`: 식재료 팩(`pkg-*`) 및 밀키트(`mk-*`) 단축 링크
  - `kitchen_essentials[]`: 밀프랩 주방 필수템 교차 추천 링크
  - `coupang_banner.enabled`: `true` 설정 시 하단 다이내믹 캐러셀 배너 활성화

---

## 6. DB 백업 & 복구 (`db-backup` 통합 허브 연동)

- `mealwiki.db`는 홈서버 `db-backup` 컨테이너가 매일 새벽 `04:00 KST`에:
  1. `sqlite3 .backup` 온라인 스냅샷 → `PRAGMA integrity_check` 검증
  2. `age` 공개키 종단간 암호화 (비밀키는 개인 맥북 오프라인 보관)
  3. 로컬 7일 보관 + **Google Drive(`drive.file` 최소 권한) 30일 자동 복제**
- 상세 설치 및 복구 명령은 `db-backup/README.md`를 참고하세요.

---

## 7. 장애 대응 & 점검 치트시트

```bash
# 컨테이너 상태 및 메모리 사용량 확인
ssh home-server "docker ps --filter name=hyojin-mealwiki && docker stats --no-stream hyojin-mealwiki"

# 최근 로그 확인
ssh home-server "docker logs --tail 100 hyojin-mealwiki"

# SQLite 무결성 수동 점검
ssh home-server "sqlite3 /srv/users/hyojin/mealwiki/data/mealwiki.db 'PRAGMA integrity_check;'"

# 보안 감사 스크립트 실행
ssh home-server "sudo bash /usr/local/sbin/security-audit.sh"
```
