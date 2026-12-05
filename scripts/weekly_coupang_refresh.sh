#!/usr/bin/env bash
# 매주 토요일 오전 03:00 (KST) Mac Mini에서 실행되는 MealWiki 쿠팡 파트너스 링크 정기 갱신 스크립트
# - 비밀번호 파일 없이 영구 Chrome 프로필($HOME/.mealwiki-coupang-chrome) 로그인 세션을 재사용
# - 향후 Open API 키($HOME/.config/mealwiki/coupang-api.env) 등록 시 브라우저 없이 API 모드로 자동 전환
# - 변경 시 cargo test --locked 검증 후 origin/main에 자동 커밋·푸시 (-> CI -> home-deployer 자동 배포)
# - 실패 또는 로그인 세션 만료(exit 42) 시 GitHub 이슈를 열어 남겨두고, 성공 시 새 이슈 없이 통과(기존 열린 실패 이슈가 있으면 자동 종료)

set -euo pipefail

export PATH="/opt/homebrew/bin:/Users/case/.cargo/bin:/usr/local/bin:/usr/bin:/bin"

REPO_SLUG="casewingit/mealwiki"
REPO_DIR="${MEALWIKI_REPO_DIR:-/Users/case/Documents/my-project/home-server/mealwiki}"
CHROME_BIN="/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
CHROME_PROFILE="${MEALWIKI_CHROME_PROFILE:-$HOME/.mealwiki-coupang-chrome}"
CDP_PORT="${MEALWIKI_CDP_PORT:-9222}"
API_ENV_FILE="${MEALWIKI_API_ENV:-$HOME/.config/mealwiki/coupang-api.env}"
LOG_DIR="$HOME/Library/Logs/mealwiki-coupang-refresh"
PUSH_MODE="${MEALWIKI_PUSH_MODE:-main}" # "main" 또는 "pr"

mkdir -p "$LOG_DIR"
RUN_LOG="${LOG_DIR}/refresh-$(date '+%Y%m%d-%H%M%S').log"
exec > >(tee -a "$RUN_LOG") 2>&1

# 최근 20개 로그만 유지
ls -1t "${LOG_DIR}"/refresh-*.log 2>/dev/null | tail -n +21 | xargs -r rm -f

echo "=================================================="
echo " [MealWiki Weekly Coupang Sync] $(date '+%Y-%m-%d %H:%M:%S %Z')"
echo "=================================================="

CHROME_PID=""
CURRENT_STEP="초기화"
REPORTED_ISSUE="0"
SUCCEEDED="0"

close_chrome() {
  if [ -n "$CHROME_PID" ] && kill -0 "$CHROME_PID" 2>/dev/null; then
    echo "[Sync] Closing Chrome (PID $CHROME_PID)..."
    kill "$CHROME_PID" 2>/dev/null || true
    wait "$CHROME_PID" 2>/dev/null || true
  fi
  CHROME_PID=""
}

open_or_comment_issue() {
  local search_key="$1"
  local title="$2"
  local body="$3"
  command -v gh >/dev/null 2>&1 || return 0

  local existing_num
  existing_num="$(gh issue list -R "$REPO_SLUG" --state open --search "${search_key} in:title" --json number -q '.[0].number // empty' 2>/dev/null || true)"
  if [ -n "$existing_num" ]; then
    gh issue comment "$existing_num" -R "$REPO_SLUG" --body "$body" >/dev/null 2>&1 || true
  else
    gh issue create -R "$REPO_SLUG" --title "$title" --body "$body" >/dev/null 2>&1 || true
  fi
}

close_open_failure_issues() {
  command -v gh >/dev/null 2>&1 || return 0
  local key num
  for key in "주간 쿠팡 링크 갱신 실패" "쿠팡 파트너스 재로그인 필요"; do
    num="$(gh issue list -R "$REPO_SLUG" --state open --search "${key} in:title" --json number -q '.[0].number // empty' 2>/dev/null || true)"
    if [ -n "$num" ]; then
      gh issue close "$num" -R "$REPO_SLUG" \
        --comment "$(date '+%Y-%m-%d %H:%M %Z') 주간 쿠팡 링크 자동 갱신이 정상 완료되어 이슈를 자동 종료합니다." >/dev/null 2>&1 || true
    fi
  done
}

on_exit() {
  local rc=$?
  close_chrome
  if [ "$SUCCEEDED" != "1" ] && [ "$REPORTED_ISSUE" != "1" ] && [ "$rc" -ne 0 ]; then
    local tail_log
    tail_log="$(tail -n 35 "$RUN_LOG" 2>/dev/null || true)"
    open_or_comment_issue \
      "주간 쿠팡 링크 갱신 실패" \
      "[자동점검] 주간 쿠팡 링크 갱신 실패 ($(date '+%Y-%m-%d'))" \
      "$(cat <<EOF
매주 토요일 03:00 주간 쿠팡 파트너스 링크 자동 갱신 중 오류가 발생했습니다.

- **실패 단계**: \`${CURRENT_STEP}\`
- **종료 코드**: \`${rc}\`
- **실행 시각**: $(date '+%Y-%m-%d %H:%M:%S %Z')
- **로그 파일**: \`${RUN_LOG}\`

<details>
<summary>최근 실행 로그 (마지막 35줄)</summary>

\`\`\`text
${tail_log}
\`\`\`
</details>
EOF
)"
  fi
}
trap on_exit EXIT

if [ -f "$API_ENV_FILE" ]; then
  set -a
  # shellcheck disable=SC1090
  source "$API_ENV_FILE"
  set +a
fi

CURRENT_STEP="저장소 상태 확인"
cd "$REPO_DIR"

# 로컬 작업 중인 변경사항이 있으면 안전하게 중단 (사용자 작업 보호)
if [ -n "$(git status --porcelain)" ]; then
  echo "[Sync] Working tree is dirty in $REPO_DIR; skipping automated refresh."
  REPORTED_ISSUE="1"
  open_or_comment_issue \
    "주간 쿠팡 링크 갱신 실패" \
    "[자동점검] 주간 쿠팡 링크 갱신 실패 ($(date '+%Y-%m-%d'))" \
    "Mac Mini의 \`${REPO_DIR}\`에 커밋되지 않은 로컬 변경사항이 있어 주간 쿠팡 링크 자동 갱신을 건너뛰었습니다. 변경사항 정리 후 필요 시 \`bash scripts/weekly_coupang_refresh.sh\`로 수동 실행해 주세요."
  exit 1
fi

CURRENT_STEP="git main 최신화"
ORIG_BRANCH="$(git rev-parse --abbrev-ref HEAD)"
git fetch origin main
git switch main
git pull --ff-only origin main

# Open API 키가 없을 때만 영구 프로필로 일반 Chrome 실행
if [ -z "${COUPANG_ACCESS_KEY:-}" ] || [ -z "${COUPANG_SECRET_KEY:-}" ]; then
  CURRENT_STEP="Chrome CDP 실행"
  echo "[Sync] Launching persistent Chrome profile ($CHROME_PROFILE) on CDP :${CDP_PORT}..."
  "$CHROME_BIN" \
    --remote-debugging-port="$CDP_PORT" \
    --user-data-dir="$CHROME_PROFILE" \
    --no-first-run \
    --no-default-browser-check \
    "https://partners.coupang.com/#affiliate/ws/link" >/dev/null 2>&1 &
  CHROME_PID=$!

  READY=0
  for _ in $(seq 1 20); do
    if curl -fsS "http://127.0.0.1:${CDP_PORT}/json/version" >/dev/null 2>&1; then
      READY=1
      break
    fi
    sleep 1
  done
  if [ "$READY" -ne 1 ]; then
    echo "[Sync] ERROR: Chrome CDP port ${CDP_PORT} did not become ready."
    exit 1
  fi
fi

CURRENT_STEP="쿠팡 링크 동기화"
set +e
python3 scripts/coupang_direction_c_sync.py \
  --cdp "$CDP_PORT" \
  --refresh-products \
  --delay 1.5
SYNC_RC=$?
set -e

close_chrome

if [ "$SYNC_RC" -eq 42 ]; then
  echo "[Sync] Coupang Partners login session expired (exit 42)."
  REPORTED_ISSUE="1"
  open_or_comment_issue \
    "쿠팡 파트너스 재로그인 필요" \
    "[자동점검] 쿠팡 파트너스 재로그인 필요 ($(date '+%Y-%m-%d'))" \
    "$(cat <<'EOF'
매주 토요일 03:00 정기 쿠팡 상품링크 갱신 중 파트너스 로그인 세션이 만료되어 안전하게 중단했습니다.

### 재로그인 방법 (1분 소요)
Mac Mini에서 아래 명령으로 전용 Chrome을 열어 **로그인 유지** 체크 후 로그인하고 창을 닫아 주세요:

```bash
"/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" \
  --user-data-dir="$HOME/.mealwiki-coupang-chrome" \
  https://partners.coupang.com/
```
EOF
)"
  exit 0
elif [ "$SYNC_RC" -ne 0 ]; then
  echo "[Sync] ERROR: sync script exited with code $SYNC_RC"
  exit "$SYNC_RC"
fi

if git diff --quiet config/direction_c_affiliates.json; then
  echo "[Sync] No changes in config/direction_c_affiliates.json."
  [ "$ORIG_BRANCH" != "main" ] && git switch "$ORIG_BRANCH" || true
  SUCCEEDED="1"
  close_open_failure_issues
  exit 0
fi

CURRENT_STEP="백엔드 테스트 (cargo test --locked)"
echo "[Sync] Running backend tests before push..."
(cd backend && cargo test --locked)

CURRENT_STEP="git 커밋 및 푸시"
TODAY="$(date '+%Y-%m-%d')"
if [ "$PUSH_MODE" = "pr" ]; then
  BRANCH="chore/weekly-coupang-links-${TODAY}"
  git switch -C "$BRANCH"
  git add config/direction_c_affiliates.json
  git commit -m "chore(affiliate): weekly Coupang Partners product link refresh (${TODAY})"
  git push -u origin "$BRANCH" --force-with-lease
  if command -v gh >/dev/null 2>&1; then
    gh pr create -R "$REPO_SLUG" --base main --head "$BRANCH" \
      --title "chore(affiliate): 주간 쿠팡 상품링크 자동 갱신 (${TODAY})" \
      --body "매주 토요일 03:00 자동 갱신으로 품절 상품 fallback 및 정확한 상품링크를 최신화했습니다." || true
  fi
  git switch main
else
  git add config/direction_c_affiliates.json
  git commit -m "chore(affiliate): weekly Coupang Partners product link refresh (${TODAY})"
  git push origin main
fi

SUCCEEDED="1"
close_open_failure_issues
echo "[Sync] Done!"
