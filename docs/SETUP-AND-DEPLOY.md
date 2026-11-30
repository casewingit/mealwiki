# 밀위키 (`mealwiki.wingcraft.co`) Setup & 배포 운영 가이드

> **서비스 주소**: https://mealwiki.wingcraft.co  
> **서버 경로 / 포트**: `/srv/users/hyojin/mealwiki` · `127.0.0.1:9004` → 컨테이너 `8000`  
> **컨테이너명 / DB**: `hyojin-mealwiki` · SQLite WAL (`/srv/users/hyojin/mealwiki/data/mealwiki.db`)  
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

# 백엔드 단위·통합 테스트 (보안 헤더, CSRF, 계산기, 공유 SSR, 계정 삭제 연쇄 파기)
cd ../backend && cargo test --locked
```

---

## 2. 홈서버 배포 절차 (수동 / 초기 배포)

### A. 로컬 Mac에서 아카이브 전송 후 배포 (현재 방식)
```bash
# 1. 로컬 Mac에서 최신 커밋 패키징 & 전송
git -C /Users/case/Documents/my-project/home-server/mealwiki archive --format=tar.gz -o /tmp/mealwiki-deploy.tar.gz HEAD
scp /tmp/mealwiki-deploy.tar.gz home-server:/tmp/mealwiki-deploy.tar.gz

# 2. 홈서버 배포 및 헬스체크
ssh home-server 'set -euo pipefail
mkdir -p /srv/users/hyojin/mealwiki/data
tar -xzf /tmp/mealwiki-deploy.tar.gz -C /srv/users/hyojin/mealwiki
rm -f /tmp/mealwiki-deploy.tar.gz
cd /srv/users/hyojin/mealwiki
if [ ! -f .env ]; then
  cp .env.example .env
  pepper="$(openssl rand -hex 32)"
  sed -i "s|^AUTH_PEPPER=.*|AUTH_PEPPER=${pepper}|" .env
  chmod 600 .env
fi
docker compose up -d --build
curl -fsS http://127.0.0.1:9004/api/health
'
```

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
   - `.env`, `data/`를 유지한 채 최신 코드 `rsync`
   - `docker compose up -d --build` + `docker image prune -f`
   - `http://127.0.0.1:9004/api/health` 최대 40초 헬스체크

### 최초 1회 설정 (체크리스트)
1. **로컬 Mac에서 워크플로 푸시 권한 갱신** *(OAuth 토큰에 `workflow` 스코프 필요)*:
   ```bash
   gh auth refresh -s workflow
   git -C /Users/case/Documents/my-project/home-server/mealwiki push origin main
   ```
2. **홈서버(`hyojin`)에 Self-Hosted Runner 등록** *(외부 SSH 포트 개방 불필요)*:
   - GitHub 저장소 → **Settings → Actions → Runners → New self-hosted runner (Linux x64)**
   - 홈서버에 접속해 안내 명령을 실행하고, 라벨 지정 단계에서 **`home-server`** 추가
   - 상시 서비스 등록:
     ```bash
     sudo ./svc.sh install hyojin
     sudo ./svc.sh start
     ```
   - *(보안 원칙)* 저장소를 **Private**으로 유지하고, `deploy` 잡은 `push` to `main` / `workflow_dispatch`에서만 실행됩니다.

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

### `.env` 수정 후 반영
```bash
ssh home-server "cd /srv/users/hyojin/mealwiki && docker compose up -d"
```

### Google OAuth 2.0 등록 값
- **승인된 자바스크립트 원본**: `https://mealwiki.wingcraft.co`
- **승인된 리디렉션 URI**: `https://mealwiki.wingcraft.co/api/auth/google/callback`
- **요청 스코프**: `openid email profile` *(DB에는 표시 이름·프로필 사진·마스킹된 이메일 `ab***@gmail.com`·HMAC-SHA256 키만 저장하며 원문 이메일·OAuth 토큰은 저장하지 않음)*

---

## 5. 쿠팡 파트너스 링크 관리 (`config/affiliates.json`)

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

- `mealwiki.db`는 `/Users/case/Documents/my-project/home-server/db-backup` 컨테이너가 매일 새벽 `04:00 KST`에:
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
