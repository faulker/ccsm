# Source from the project root. Builds a fake HOME with made-up Claude sessions,
# so the demo never touches your real history, config, network, or Keychain.
BIN="$PWD/target/debug/ccsm"
H=$(mktemp -d)
export HOME="$H" CCSM_CONFIG_DIR="$H/cfg"
mkdir -p "$H/cfg" "$H/.claude/projects"
NOW=$(date +%s)000
mk() { # project session minutes-ago branch user-text assistant-text
  local proj="$1" sid="$2" ago="$3" br="$4" u="$5" a="$6"
  local ts=$(( ${NOW%000} - ago*60 ))
  local iso; iso=$(date -u -r "$ts" +%Y-%m-%dT%H:%M:%SZ)
  local dir="$H/.claude/projects/$(echo "$proj" | sed 's/[^A-Za-z0-9]/-/g')"
  mkdir -p "$dir"
  printf '{"display":"%s","timestamp":%s000,"project":"%s","sessionId":"%s"}\n' "$u" "$ts" "$proj" "$sid" >> "$H/.claude/history.jsonl"
  printf '{"type":"user","cwd":"%s","gitBranch":"%s","timestamp":"%s","message":{"role":"user","content":"%s"}}\n' "$proj" "$br" "$iso" "$u" >> "$dir/$sid.jsonl"
  printf '{"type":"assistant","cwd":"%s","gitBranch":"%s","timestamp":"%s","message":{"role":"assistant","content":[{"type":"text","text":"%s"}]}}\n' "$proj" "$br" "$iso" "$a" >> "$dir/$sid.jsonl"
}
P="/home/me/projects"
mk "$P/web-shop" 11111111-aaaa-4aaa-8aaa-000000000001 8 main "Add a checkout page with a cart summary" "Done. I added /checkout with a cart summary and wired it to the existing cart store."
mk "$P/web-shop" 11111111-aaaa-4aaa-8aaa-000000000002 95 fix/login "Fix the login redirect loop" "The loop came from a stale cookie check. I removed it and added a test."
mk "$P/api-server" 22222222-bbbb-4bbb-8bbb-000000000001 40 main "Write migrations for the orders table" "Created two migrations: orders and order_items, with indexes on user_id."
mk "$P/api-server" 22222222-bbbb-4bbb-8bbb-000000000002 600 main "Why is the health endpoint slow?" "It was running a full table count on every call. I switched it to a cached value."
mk "$P/notes-app" 33333333-cccc-4ccc-8ccc-000000000001 1500 main "Add dark mode" "Dark mode is in. It follows the system setting and can be toggled in Settings."
printf '{"usage_source":"local","watch_autostart":false,"last_update_check":%s}\n' "${NOW%000}" > "$H/cfg/config.json"
cd "$H"
ccsm() { "$BIN" "$@"; }
