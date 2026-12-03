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

## 2. 홈서버 배포 절차 (수동 / 초기 배포)

### A. 최초 배포와 수동 실행
운영자의 배포 승인 후, 저장소 Actions에서 `CI & Deploy to Home Server`를 선택하고 `main`으로 수동 실행합니다. 아래 3절의 검증, 파일 보존 및 최초 시드 절차를 그대로 사용합니다. 기존 서버 폴더에 저장소 아카이브를 바로 풀면 제휴 설정을 덮어쓸 수 있으므로 사용하지 않습니다.

### B. Cloudflare Tunnel 라우팅 확인
- Cloudflare 대시보드 → **Tunnels → `home-server` → Public Hostname**:
  - `mealwiki.wingcraft.co` → `HTTP` → `127.0.0.1:9004`
- 외부 HTTPS 헬스체크:
  ```bash
  curl -fsSI https://mealwiki.wingcraft.co/api/health
  ```

---

## 3. GitHub Actions 자동 배포 (`main` 머지 시 자동 실행)

워크플로 파일: [`.github/workflows/ci-deploy.yml`](../.github/workflows/ci-deploy.yml)

### 동작 흐름
1. **PR / `main` 푸시 시 (`verify` 잡, `ubuntu-latest`)**:
   - `frontend`: `npm ci && npm run build` (`tsc -b && vite build`)
   - `backend`: `cargo test --locked`
2. **`main` 머지/푸시 통과 후 (`deploy` 잡, `self-hosted` 홈서버)**:
   - 기존 SQLite DB를 `/srv/users/hyojin/mealwiki-backups/pre-<sha>-<시각>.db`로 WAL-안전 백업
   - `.env`, 루트 `data/` 및 두 제휴 설정 파일을 유지한 채 최신 코드 `rsync`
   - `docker compose up -d --build` + `docker image prune -f`
   - `http://127.0.0.1:9004/api/health` 최대 40초 헬스체크

### 최초 1회 설정 (체크리스트)
1. **저장소 관리자**: `main` 보호 규칙과 워크플로 변경 권한을 확인합니다. 푸시는 자동 배포로 연결되므로 러너 설정을 시험하려고 `main`에 푸시하지 않습니다.
2. **홈서버(`hyojin`)에 Self-Hosted Runner 등록** *(외부 SSH 포트 개방 불필요)*:
   - GitHub 저장소 → **Settings → Actions → Runners → New self-hosted runner (Linux x64)**
   - 홈서버에 접속해 안내 명령을 실행하고, 라벨 지정 단계에서 **`home-server`** 추가
   - 상시 서비스 등록:
     ```bash
     sudo ./svc.sh install hyojin
     sudo ./svc.sh start
     ```
   - *(보안 원칙)* Public 저장소이므로 `.env`, 비밀값, 개인 로컬 경로를 커밋하지 않습니다. `deploy`는 `main` 푸시 또는 `main`에서의 수동 실행만 허용하며 PR 검증은 GitHub 호스팅 러너에서 실행합니다.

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
