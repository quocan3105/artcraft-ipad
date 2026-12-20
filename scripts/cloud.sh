#!/usr/bin/env bash
# Quick CLI for Craft Studio Cloud Workspace (works on GitHub Codespaces / Tab S8 browser / Linux)
set -euo pipefail

CMD="${1:-help}"
ARG="${2:-}"

case "$CMD" in
  status)
    echo "=== Live Hub versions.txt ==="
    curl -fsSL "https://quocan3105.github.io/artcraft-ipad/versions.txt" || echo "(offline)"
    echo ""
    echo ""
    for app in photocraft vectorcraft lightcraft cadcraft; do
      printf "%-12s: " "$app"
      gh run list -R "quocan3105/$app" -L 1 --json databaseId,status,conclusion,url \
        --jq '.[0] | "#\(.databaseId) [\(.status)/\(.conclusion // "-")] \(.url)"' 2>/dev/null || echo "no runs"
    done
    printf "%-12s: " "hub"
    gh run list -R "quocan3105/artcraft-ipad" -L 1 --json databaseId,status,conclusion,url \
      --jq '.[0] | "#\(.databaseId) [\(.status)/\(.conclusion // "-")] \(.url)"' 2>/dev/null || echo "no runs"
    ;;
  build)
    if [[ "$ARG" == "all" ]]; then
      for app in photocraft vectorcraft lightcraft cadcraft; do
        echo "Triggering $app ipad-web.yml..."
        gh workflow run ipad-web.yml -R "quocan3105/$app" --ref ipad-2020
      done
    elif [[ "$ARG" =~ ^(photocraft|vectorcraft|lightcraft|cadcraft)$ ]]; then
      echo "Triggering $ARG ipad-web.yml..."
      gh workflow run ipad-web.yml -R "quocan3105/$ARG" --ref ipad-2020
    else
      echo "Usage: $0 build <photocraft|vectorcraft|lightcraft|cadcraft|all>"
      exit 1
    fi
    ;;
  deploy)
    echo "Triggering Hub deploy.yml..."
    gh workflow run deploy.yml -R quocan3105/artcraft-ipad
    ;;
  logs)
    repo="quocan3105/$ARG"
    [[ "$ARG" == "hub" ]] && repo="quocan3105/artcraft-ipad"
    run_id="$(gh run list -R "$repo" -L 1 --json databaseId --jq '.[0].databaseId')"
    echo "Latest run for $repo: #$run_id"
    gh run view "$run_id" -R "$repo" --log-failed | tail -n 80
    ;;
  *)
    cat <<'EOF'
Usage: ./scripts/cloud.sh <command>
  status                          Xem phien ban live & luot build cloud moi nhat cua 4 app + Hub
  build <app|all>                 Kich hoat build cloud (photocraft|vectorcraft|lightcraft|cadcraft|all)
  deploy                          Deploy lai Hub GitHub Pages ngay lap tuc
  logs <app|hub>                  Xem 80 dong log loi cuoi cung cua app hoac hub
EOF
    ;;
esac
