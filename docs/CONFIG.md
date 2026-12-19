# ccsm configuration

Config file location and every setting.

[Back to README](../README.md)

## Configuration

Most settings are on the Config tab (`o`). They save as you change them.

Config directory:

- **macOS:** `~/Library/Application Support/ccsm/`
- **Linux:** `~/.config/ccsm/`
- **Windows:** `%APPDATA%\ccsm\`

The file is `config.json` in that directory. A few scheduler knobs are JSON-only (not on the Config tab).

| Field | Default | Description |
|---|---|---|
| `tree_view` | `true` | Tree (grouped by project) vs flat list |
| `display_mode` | `"name"` | How project groups are labeled: `"name"`, `"short_dir"`, `"full_dir"` |
| `hide_empty` | `true` | Hide sessions with no data, and exit-only sessions |
| `group_chains` | `true` | Group chained (parent → child) sessions as one row |
| `live_filter` | `false` | Show only running live sessions |
| `source_filter` | `"both"` | `"both"`, `"claude"`, or `"cursor"` |
| `favorites` | `[]` | Project directories pinned to the top |
| `claude_path` / `agent_path` / `tmux_path` | unset | Override binaries; unset means look on `PATH` |
| `usage_pause_percent` | `95.0` | Pause jobs once 5-hour usage reaches this % |
| `usage_resume_percent` | `50.0` | Resume only once usage falls to this % |
| `pause_mode` | `"soft"` | `soft` sends Escape; `hard` kills the session and later `--resume` |
| `watch_autostart` | `true` | Start the watcher when a job is created |
| `watch_seven_day` | `true` | Also pause on the 7-day window |
| `usage_poll_seconds` | `60` | How often to sample usage while a job is active |
| `usage_max_age_seconds` | `300` | Older than this counts as stale |
| `usage_source` | `"auto"` | `"auto"`, `"local"`, or `"api"` |
| `usage_history_path` | unset | Override path to `plan-usage-history.json` |
| `defer_while_attached` | `true` | Do not auto-complete a job while you are attached |
| `continue_prompt` | `"Continue where you left off."` | Default text pasted to wake a paused job |
| `idle_complete_seconds` | `900` | Mark a job done after this many idle seconds (`0` disables) |
| `max_restart_attempts` | `5` | Give up after this many consecutive failures |
