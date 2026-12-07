#!/usr/bin/env bash
set -euo pipefail

# =============================================================================
# Push QuickTranslate repository (main branch + release tags) to GitHub
# Default account: hungdd1609 (matching eaa-shield)
# =============================================================================

GITHUB_USERNAME="${1:-hungdd1609}"
REPO_NAME="${2:-quicktranslate}"
REMOTE_URL="https://github.com/${GITHUB_USERNAME}/${REPO_NAME}.git"

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"

cd "$PROJECT_ROOT"

git config user.name "$GITHUB_USERNAME"
git config user.email "${GITHUB_USERNAME}@users.noreply.github.com"

if git remote get-url origin >/dev/null 2>&1; then
  git remote set-url origin "$REMOTE_URL"
else
  git remote add origin "$REMOTE_URL"
fi

echo "==> Pushing 'main' and tags to $REMOTE_URL ..."
git push -u origin main --tags

echo "==> Done! Repository live at: https://github.com/${GITHUB_USERNAME}/${REPO_NAME}"
