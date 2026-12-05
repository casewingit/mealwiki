#!/usr/bin/env bash
# Mac Mini에 매주 토요일 오전 03:00 (KST) 쿠팡 파트너스 링크 자동 갱신 launchd 에이전트를 등록합니다.
# 실행: bash scripts/install_mac_weekly_launchd.sh

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
RUNNER="${SCRIPT_DIR}/weekly_coupang_refresh.sh"
LABEL="co.wingcraft.mealwiki.coupang-refresh"
PLIST_DIR="${HOME}/Library/LaunchAgents"
PLIST_PATH="${PLIST_DIR}/${LABEL}.plist"
LOG_DIR="${HOME}/Library/Logs/mealwiki-coupang-refresh"

chmod +x "${RUNNER}" "${SCRIPT_DIR}/coupang_direction_c_sync.py"
mkdir -p "${PLIST_DIR}" "${LOG_DIR}"

cat <<EOF > "${PLIST_PATH}"
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>${LABEL}</string>

  <key>ProgramArguments</key>
  <array>
    <string>/bin/bash</string>
    <string>${RUNNER}</string>
  </array>

  <key>WorkingDirectory</key>
  <string>${REPO_DIR}</string>

  <key>EnvironmentVariables</key>
  <dict>
    <key>MEALWIKI_REPO_DIR</key>
    <string>${REPO_DIR}</string>
    <key>MEALWIKI_PUSH_MODE</key>
    <string>main</string>
    <key>PATH</key>
    <string>/opt/homebrew/bin:${HOME}/.cargo/bin:/usr/local/bin:/usr/bin:/bin</string>
  </dict>

  <!-- 매주 토요일 오전 03:00 (Mac 로컬 시각 = KST) -->
  <key>StartCalendarInterval</key>
  <dict>
    <key>Weekday</key>
    <integer>6</integer>
    <key>Hour</key>
    <integer>3</integer>
    <key>Minute</key>
    <integer>0</integer>
  </dict>

  <key>StandardOutPath</key>
  <string>${LOG_DIR}/launchd-stdout.log</string>
  <key>StandardErrorPath</key>
  <string>${LOG_DIR}/launchd-stderr.log</string>
</dict>
</plist>
EOF

launchctl bootout "gui/$(id -u)/${LABEL}" 2>/dev/null || true
launchctl bootstrap "gui/$(id -u)" "${PLIST_PATH}"

echo "Installed and loaded: ${PLIST_PATH}"
echo "Schedule: Every Saturday 03:00 (local KST)"
echo "Check status: launchctl print gui/$(id -u)/${LABEL}"
echo "Manual test : bash ${RUNNER}"
