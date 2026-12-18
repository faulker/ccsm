mod app;
mod config;
mod data;
mod keys;
mod live;
mod models;
mod schedule;
mod theme;
mod ui;
mod update;
mod usage;
mod watch;

use anyhow::Result;
use app::App;
use crossterm::{
    event::{self, EnableMouseCapture, DisableMouseCapture, KeyboardEnhancementFlags, PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags},
    terminal::{self, EnterAlternateScreen, LeaveAlternateScreen},
    ExecutableCommand,
};
use ratatui::prelude::CrosstermBackend;
use ratatui::Terminal;
use std::io;
use std::path::PathBuf;

/// Enable raw mode, switch to the alternate screen, request keyboard enhancement flags,
/// and return an initialised ratatui `Terminal`.
fn setup_terminal() -> Result<Terminal<CrosstermBackend<io::Stdout>>> {
    terminal::enable_raw_mode()?;
    io::stdout().execute(EnterAlternateScreen)?;
    io::stdout().execute(EnableMouseCapture)?;
    let _ = io::stdout().execute(PushKeyboardEnhancementFlags(
        KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES
            | KeyboardEnhancementFlags::REPORT_EVENT_TYPES
            | KeyboardEnhancementFlags::REPORT_ALL_KEYS_AS_ESCAPE_CODES,
    ));
    let backend = CrosstermBackend::new(io::stdout());
    let terminal = Terminal::new(backend)?;
    Ok(terminal)
}

/// Pop keyboard enhancement flags, disable raw mode, and leave the alternate screen.
fn restore_terminal() -> Result<()> {
    let _ = io::stdout().execute(PopKeyboardEnhancementFlags);
    io::stdout().execute(DisableMouseCapture)?;
    terminal::disable_raw_mode()?;
    io::stdout().execute(LeaveAlternateScreen)?;
    Ok(())
}

/// Build the argv for a brand-new Claude session. The worktree name is given
/// explicitly rather than relying on `-w`'s optional value, so the following
/// `--name` is never parsed as the worktree's name.
fn new_session_argv(claude: &str, name: &str, dangerous: bool, worktree: bool) -> Vec<String> {
    let mut argv = vec![claude.to_string()];
    if dangerous {
        argv.push("--dangerously-skip-permissions".to_string());
    }
    if worktree {
        argv.push("--worktree".to_string());
        argv.push(name.to_string());
    }
    argv.push("--name".to_string());
    argv.push(name.to_string());
    argv
}

/// Build the argv for a brand-new Cursor Agent session.
///
/// Always includes `--trust`: without it an unseen workspace prints
/// "Workspace Trust Required" and waits, which looks like a hang in tmux.
/// Cursor has no `--name` flag; `name` is only used for `--worktree`.
fn cursor_new_session_argv(agent: &str, name: &str, dangerous: bool, worktree: bool) -> Vec<String> {
    let mut argv = vec![agent.to_string(), "--trust".to_string()];
    if dangerous {
        argv.push("--force".to_string());
    }
    if worktree {
        argv.push("--worktree".to_string());
        argv.push(name.to_string());
    }
    argv
}

/// Build the argv to resume a Cursor chat (`agent --trust --resume <id>`).
fn cursor_resume_argv(agent: &str, session_id: &str) -> Vec<String> {
    vec![
        agent.to_string(),
        "--trust".to_string(),
        "--resume".to_string(),
        session_id.to_string(),
    ]
}

/// Run the main TUI event loop. Spawns a background update check, handles session
/// launches and in-place binary updates, and returns `true` if the process should
/// exec-restart itself (e.g. after a self-update).
fn run_app(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    sessions: Vec<data::SessionInfo>,
    filter_path: Option<String>,
    flat: bool,
    live_start: bool,
    new_session: bool,
) -> Result<bool> {
    let config = config::Config::load();
    let mut app = App::new(sessions, filter_path.clone(), config);
    if flat {
        app.tree_view = false;
    }
    if live_start {
        app.live_filter = true;
        app.recompute_flat_rows();
    }
    if new_session {
        let cwd = std::env::current_dir()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|_| ".".to_string());
        let name = live::generate_auto_name(&cwd, &app.live_sessions);
        // `--new` stays Claude-only for backward compatibility.
        app.launch_session = Some(app::LaunchRequest::NewLive {
            name,
            cwd,
            dangerous: false,
            worktree: false,
            backend: data::AgentBackend::ClaudeCode,
        });
    }

    // A daemon left over from an older ccsm keeps running code this binary no
    // longer contains, so replace it before the event loop starts rather than
    // letting it quietly mis-manage jobs for the rest of the session.
    app.restart_outdated_watcher();

    // Skip update checks in debug builds (`cargo run`) so local development
    // is never interrupted by a release prompt against a different binary.
    if update::updates_enabled() {
        let (tx, rx) = std::sync::mpsc::channel();
        app.update_receiver = Some(rx);
        std::thread::spawn(move || {
            if let Some(info) = update::check_for_update() {
                let _ = tx.send(info);
            }
            let mut config = config::Config::load();
            // Silently ignore save failures — this is a non-critical background task
            // and eprintln would corrupt the TUI in raw/alternate screen mode
            let _ = config.mark_update_checked();
        });
    }

    // Wall-clock throttle for reconciling the live-session list against tmux.
    let mut last_live_poll = std::time::Instant::now();
    const LIVE_POLL_INTERVAL: std::time::Duration = std::time::Duration::from_millis(1500);

    loop {
        app.tick = app.tick.wrapping_add(1);

        if app.needs_redraw {
            terminal.draw(|frame| ui::draw(frame, &mut app))?;
            app.needs_redraw = false;
        }

        let has_live_sessions = !app.live_sessions.is_empty();
        let poll_timeout = if has_live_sessions {
            std::time::Duration::from_millis(500)
        } else {
            std::time::Duration::from_millis(1000)
        };

        if event::poll(poll_timeout)? {
            app.needs_redraw = true;
            app.handle_event()?;
        } else if has_live_sessions {
            let activity_changed = app.poll_all_activity();
            // Only redraw when activity state changed or pulse animation boundary crossed
            let prev_pulse = ((app.tick.wrapping_sub(1)) / 2) % 2;
            let curr_pulse = (app.tick / 2) % 2;
            if activity_changed || prev_pulse != curr_pulse {
                app.needs_redraw = true;
            }
        }

        // Keep the live-session list honest: a session can end without the TUI
        // doing anything (its pane exited, or the watch daemon stopped a job
        // after `x`), and a row that still says "running" is the confusing case.
        if last_live_poll.elapsed() >= LIVE_POLL_INTERVAL {
            last_live_poll = std::time::Instant::now();
            if app.poll_live_sessions() {
                app.needs_redraw = true;
            }
        }

        // Keep job state live: the watch daemon owns schedule.json, so poll its
        // cheap stamp each tick and redraw when it (or the daemon's own state
        // file) changed. This runs on every tab, not just Jobs, because the tab
        // strip's usage chip reads the same state and would otherwise freeze at
        // whatever was on disk when the Sessions tab was opened.
        {
            let before = (
                app.jobs.len(),
                app.schedule_stamp.clone(),
                app.watch_stamp.clone(),
            );
            app.poll_schedule_changed();
            if before != (app.jobs.len(), app.schedule_stamp.clone(), app.watch_stamp.clone()) {
                app.needs_redraw = true;
            }
        }

        // Read account usage ourselves rather than only mirroring what the watch
        // daemon persisted. The daemon may not be running at all, and the chip
        // must not freeze on its last write when it isn't. Self-rate-limited, so
        // calling it every tick is cheap.
        if app.poll_usage() {
            app.needs_redraw = true;
        }

        // Check for background update result
        if let Some(rx) = &app.update_receiver {
            if let Ok(info) = rx.try_recv() {
                app.update_status = update::UpdateStatus::Available(info);
                app.update_receiver = None;
                app.needs_redraw = true;
                // Only show popup if user isn't in a modal (filter, rename, dir browser)
                if app.mode == app::AppMode::Normal && !app.filter_active {
                    app.mode = app::AppMode::UpdatePrompt;
                }
            }
        }

        // Check for background session names result
        if let Some(rx) = &app.names_receiver {
            if let Ok(names) = rx.try_recv() {
                app.names_receiver = None;
                app.apply_session_names(names);
                app.needs_redraw = true;
            }
        }

        // Periodically re-check session names on disk (~every 30 ticks)
        if app.tick % 30 == 0 && app.names_receiver.is_none() {
            app.spawn_load_session_names();
        }

        if app.should_quit {
            break;
        }

        if let Some(req) = app.launch_session.take() {
            restore_terminal()?;
            let cfg = config::Config::load();
            let tmux = cfg.tmux_bin().to_string();
            let claude = cfg.claude_bin().to_string();
            let agent = cfg.agent_bin().to_string();
            // A launch failure (most often attaching to a session that died
            // between selecting it and exiting the TUI) must not take the whole
            // app down: report it in the status bar and stay in the TUI.
            let outcome: anyhow::Result<()> = (|| {
                match req {
                    app::LaunchRequest::Resume {
                        session_id,
                        cwd,
                        backend,
                    } => {
                        let dir = if std::path::Path::new(&cwd).exists() { &cwd } else { "." };
                        let live_sessions = live::discover_live_sessions(&tmux);
                        let tmux_name = live::generate_auto_name(dir, &live_sessions);
                        match backend {
                            data::AgentBackend::ClaudeCode => {
                                live::start_live_session(
                                    &tmux,
                                    &tmux_name,
                                    dir,
                                    &[&claude, "--resume", &session_id],
                                    Some(backend),
                                )?;
                            }
                            data::AgentBackend::CursorAgent => {
                                let argv = cursor_resume_argv(&agent, &session_id);
                                let argv_refs: Vec<&str> =
                                    argv.iter().map(|s| s.as_str()).collect();
                                live::start_live_session(
                                    &tmux,
                                    &tmux_name,
                                    dir,
                                    &argv_refs,
                                    Some(backend),
                                )?;
                                live::ensure_live_pane_stays_up(
                                    &tmux,
                                    &tmux_name,
                                    &format!("Cursor Agent resume ({session_id})"),
                                    live::CURSOR_STARTUP_WATCH,
                                )?;
                            }
                        }
                        live::attach_to_session(&tmux, &tmux_name)?;
                    }
                    app::LaunchRequest::Direct {
                        session_id,
                        cwd,
                        backend,
                    } => {
                        let dir = if std::path::Path::new(&cwd).exists() { &cwd } else { "." };
                        match backend {
                            data::AgentBackend::ClaudeCode => {
                                std::process::Command::new(&claude)
                                    .arg("--resume")
                                    .arg(&session_id)
                                    .current_dir(dir)
                                    .status()?;
                            }
                            data::AgentBackend::CursorAgent => {
                                let argv = cursor_resume_argv(&agent, &session_id);
                                let mut cmd = std::process::Command::new(&argv[0]);
                                cmd.args(&argv[1..]).current_dir(dir);
                                live::clear_cursor_parent_env(&mut cmd);
                                let status = cmd.status()?;
                                if !status.success() {
                                    return Err(live::CursorResumeFailure {
                                        detail: format!("exited with {status}"),
                                    }
                                    .into());
                                }
                            }
                        }
                    }
                    app::LaunchRequest::AttachLive { tmux_name } => {
                        live::attach_to_session(&tmux, &tmux_name)?;
                    }
                    app::LaunchRequest::NewLive {
                        name,
                        cwd,
                        dangerous,
                        worktree,
                        backend,
                    } => {
                        let argv = match backend {
                            data::AgentBackend::ClaudeCode => {
                                new_session_argv(&claude, &name, dangerous, worktree)
                            }
                            data::AgentBackend::CursorAgent => {
                                cursor_new_session_argv(&agent, &name, dangerous, worktree)
                            }
                        };
                        let argv_refs: Vec<&str> = argv.iter().map(|s| s.as_str()).collect();
                        live::start_live_session(&tmux, &name, &cwd, &argv_refs, Some(backend))?;
                        live::attach_to_session(&tmux, &name)?;
                    }
                    app::LaunchRequest::NewDirect { cwd, backend } => {
                        let dir = if std::path::Path::new(&cwd).exists() { &cwd } else { "." };
                        match backend {
                            data::AgentBackend::ClaudeCode => {
                                std::process::Command::new(&claude)
                                    .current_dir(dir)
                                    .status()?;
                            }
                            data::AgentBackend::CursorAgent => {
                                let mut cmd = std::process::Command::new(&agent);
                                cmd.arg("--trust").current_dir(dir);
                                live::clear_cursor_parent_env(&mut cmd);
                                let status = cmd.status()?;
                                if !status.success() {
                                    anyhow::bail!(
                                        "Cursor Agent exited with {status}"
                                    );
                                }
                            }
                        }
                    }
                }
                Ok(())
            })();
            if let Err(e) = outcome {
                if e.downcast_ref::<live::CursorResumeFailure>().is_some() {
                    app.open_cursor_resume_failed();
                } else {
                    app.status_error = Some(format!("{e:#}"));
                }
            }
            // Reload sessions after returning from any launch
            if let Ok(sessions) = data::load_all_sessions(filter_path.as_deref()) {
                app.reload_sessions(sessions);
            }
            app.reload_live_sessions();
            *terminal = setup_terminal()?;
            app.needs_redraw = true;
        }

        if let Some(info) = app.perform_update.take() {
            restore_terminal()?;
            eprintln!("Downloading {}...", info.tag);
            match update::perform_update(&info) {
                Ok(()) => {
                    app.should_restart = true;
                    app.should_quit = true;
                }
                Err(e) => {
                    let msg = format!("{:#}", e);
                    eprintln!("Update failed: {}", msg);
                    app.update_status = update::UpdateStatus::Failed(msg);
                    std::thread::sleep(std::time::Duration::from_secs(2));
                    *terminal = setup_terminal()?;
                    app.needs_redraw = true;
                }
            }
        }
    }

    Ok(app.should_restart)
}

/// Text for `--help`. `--job-complete` is absent because only the stop hook uses it.
const HELP: &str = "\
Browse, resume, and manage Claude Code and Cursor Agent sessions

Usage: ccsm [OPTIONS] [PATH]

Arguments:
  [PATH]              Show only the sessions for this path

Options:
      --flat          Start in flat view
      --live          Show only running tmux sessions (implies --flat)
      --new           Skip the TUI; start a live Claude session here and attach
      --spawn         From a live session, start a new Claude session and switch to it
      --watch         Run the watcher daemon in the foreground (usually not needed)
      --watch-status  Print the watcher health and a job summary, then exit
      --usage         Print the 5-hour and 7-day usage, then exit
  -h, --help          Print this help, then exit";

fn wants_help(args: &[String]) -> bool {
    args.iter().any(|a| a == "--help" || a == "-h")
}

const FLAGS: &[&str] = &[
    "--flat", "--live", "--new", "--spawn", "--watch", "--watch-status", "--usage", "--help", "-h",
];

/// Returns the first argument that is not a known flag or the single optional path.
fn invalid_arg(args: &[String]) -> Option<&str> {
    let mut path_seen = false;
    args.iter().map(String::as_str).find(|arg| {
        if arg.starts_with('-') {
            !FLAGS.contains(arg)
        } else {
            std::mem::replace(&mut path_seen, true)
        }
    })
}

/// Entry point. Parses CLI arguments, loads sessions, sets up the terminal and runs the TUI.
/// On `--new` starts the TUI and immediately launches a new live session (like pressing `n`).
fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let new_session = args.iter().any(|a| a == "--new");
    let spawn_session = args.iter().any(|a| a == "--spawn");
    let live_start = args.iter().any(|a| a == "--live");
    let flat = args.iter().any(|a| a == "--flat") || live_start;
    let watch_daemon = args.iter().any(|a| a == "--watch");
    let watch_status = args.iter().any(|a| a == "--watch-status");
    let usage_report = args.iter().any(|a| a == "--usage");
    let filter_path = args.iter().find(|a| !a.starts_with('-')).map(|arg| {
        std::fs::canonicalize(arg)
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|_| arg.clone())
    });

    // The `Stop` hook ccsm installs on every job it launches. Runs in the
    // agent's own process tree when a turn ends, so it must stay silent and
    // always exit 0: a hook that fails or writes to stderr surfaces as an
    // error inside the user's session.
    if let Some(idx) = args.iter().position(|a| a == "--job-complete") {
        if let Some(job_id) = args.get(idx + 1) {
            let _ = schedule::completion::record_stop(job_id);
        }
        return Ok(());
    }

    if wants_help(&args) {
        println!("{HELP}");
        return Ok(());
    }

    if let Some(arg) = invalid_arg(&args) {
        eprintln!("error: unexpected argument '{arg}'\n\nRun 'ccsm --help' to see the options.");
        std::process::exit(2);
    }

    if watch_daemon {
        return watch::run();
    }

    if watch_status {
        println!("{}", watch::status_report());
        return Ok(());
    }

    // The same read the watch daemon makes, printed once. This is what replaces
    // reaching for a separate usage CLI when checking limits by hand.
    if usage_report {
        let cfg = config::Config::load();
        match usage::fetch(
            &cfg.usage_source,
            cfg.usage_max_age_seconds,
            cfg.usage_history_override(),
        ) {
            Ok(snapshot) => println!("{}", usage::render(&snapshot)),
            Err(e) => {
                eprintln!("error: {e:#}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }

    if spawn_session {
        let cfg = config::Config::load();
        let tmux = cfg.tmux_bin().to_string();
        let cwd = std::env::current_dir()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|_| ".".to_string());
        let live_sessions = live::discover_live_sessions(&tmux);
        let tmux_name = live::generate_auto_name(&cwd, &live_sessions);
        let claude = cfg.claude_bin().to_string();
        live::start_live_session(
            &tmux,
            &tmux_name,
            &cwd,
            &[&claude],
            Some(data::AgentBackend::ClaudeCode),
        )?;
        live::switch_to_session(&tmux, &tmux_name)?;
        return Ok(());
    }

    let sessions = data::load_all_sessions(filter_path.as_deref())?;
    if sessions.is_empty() && !live::is_server_running(&config::Config::load().tmux_bin().to_string()) {
        if filter_path.is_some() {
            eprintln!("No agent sessions found for the specified path");
        } else {
            let claude_history = dirs::home_dir()
                .map(|h| h.join(".claude").join("history.jsonl"))
                .unwrap_or_else(|| PathBuf::from("~/.claude/history.jsonl"));
            let cursor_chats = dirs::home_dir()
                .map(|h| h.join(".cursor").join("chats"))
                .unwrap_or_else(|| PathBuf::from("~/.cursor/chats"));
            eprintln!(
                "No agent sessions found in {} or {}",
                claude_history.display(),
                cursor_chats.display()
            );
        }
        return Ok(());
    }

    // Install panic hook to restore terminal on panic
    let original_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic_info| {
        let _ = restore_terminal();
        original_hook(panic_info);
    }));

    let mut terminal = setup_terminal()?;
    let should_restart = run_app(&mut terminal, sessions, filter_path, flat, live_start, new_session)?;
    restore_terminal()?;

    if should_restart {
        let exe = std::env::current_exe()?;
        let args: Vec<String> = std::env::args().skip(1).collect();

        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            let err = std::process::Command::new(&exe).args(&args).exec();
            return Err(err.into());
        }

        #[cfg(windows)]
        {
            match std::process::Command::new(&exe).args(&args).spawn() {
                Ok(_) => std::process::exit(0),
                Err(e) => {
                    eprintln!("Failed to restart: {e}");
                    std::process::exit(1);
                }
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        cursor_new_session_argv, cursor_resume_argv, invalid_arg, new_session_argv, wants_help,
        FLAGS, HELP,
    };

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|a| a.to_string()).collect()
    }

    #[test]
    fn help_is_requested_by_either_form_in_any_position() {
        assert!(wants_help(&args(&["--help"])));
        assert!(wants_help(&args(&["-h"])));
        assert!(wants_help(&args(&["--watch", "--help"])));
        assert!(!wants_help(&args(&[])));
        assert!(!wants_help(&args(&["--flat", "help"])));
    }

    #[test]
    fn help_lists_every_public_flag_and_hides_the_internal_one() {
        for flag in FLAGS {
            assert!(
                HELP.split_whitespace().any(|word| word.trim_end_matches(',') == *flag),
                "{flag} is missing from the help text"
            );
        }
        assert!(!HELP.contains("--job-complete"));
    }

    #[test]
    fn known_flags_and_one_path_are_valid() {
        assert_eq!(invalid_arg(&args(&[])), None);
        assert_eq!(invalid_arg(&args(FLAGS)), None);
        assert_eq!(invalid_arg(&args(&["--flat", "/tmp/project"])), None);
        assert_eq!(invalid_arg(&args(&["/tmp/project", "--live"])), None);
    }

    #[test]
    fn unknown_flags_and_extra_paths_are_invalid() {
        assert_eq!(invalid_arg(&args(&["--flt"])), Some("--flt"));
        assert_eq!(invalid_arg(&args(&["--flat", "-x"])), Some("-x"));
        assert_eq!(invalid_arg(&args(&["--flat=1"])), Some("--flat=1"));
        assert_eq!(invalid_arg(&args(&["/tmp/a", "/tmp/b"])), Some("/tmp/b"));
    }

    #[test]
    fn plain_new_session_only_names_itself() {
        assert_eq!(
            new_session_argv("claude", "ccsm-A", false, false),
            vec!["claude", "--name", "ccsm-A"]
        );
    }

    #[test]
    fn dangerous_new_session_skips_permissions() {
        assert_eq!(
            new_session_argv("claude", "ccsm-A", true, false),
            vec!["claude", "--dangerously-skip-permissions", "--name", "ccsm-A"]
        );
    }

    #[test]
    fn worktree_new_session_names_the_worktree_explicitly() {
        // The worktree name must be passed as its own argument: `-w` takes an
        // optional value, so leaving it bare would swallow `--name`.
        assert_eq!(
            new_session_argv("claude", "ccsm-A", false, true),
            vec!["claude", "--worktree", "ccsm-A", "--name", "ccsm-A"]
        );
    }

    #[test]
    fn worktree_and_dangerous_compose() {
        assert_eq!(
            new_session_argv("/opt/claude", "x", true, true),
            vec![
                "/opt/claude",
                "--dangerously-skip-permissions",
                "--worktree",
                "x",
                "--name",
                "x"
            ]
        );
    }

    #[test]
    fn cursor_plain_new_session_always_trusts() {
        assert_eq!(
            cursor_new_session_argv("agent", "ccsm-A", false, false),
            vec!["agent", "--trust"]
        );
    }

    #[test]
    fn cursor_danger_uses_force() {
        assert_eq!(
            cursor_new_session_argv("agent", "ccsm-A", true, false),
            vec!["agent", "--trust", "--force"]
        );
    }

    #[test]
    fn cursor_worktree_names_the_worktree() {
        assert_eq!(
            cursor_new_session_argv("agent", "ccsm-A", false, true),
            vec!["agent", "--trust", "--worktree", "ccsm-A"]
        );
    }

    #[test]
    fn cursor_resume_always_trusts() {
        assert_eq!(
            cursor_resume_argv("agent", "275655ab-96cf-4235-8df0-5b3890b431da"),
            vec![
                "agent",
                "--trust",
                "--resume",
                "275655ab-96cf-4235-8df0-5b3890b431da"
            ]
        );
    }

    #[test]
    fn cursor_trust_is_present_on_every_new_mode() {
        for (dangerous, worktree) in [(false, false), (true, false), (false, true), (true, true)] {
            let argv = cursor_new_session_argv("/opt/agent", "n", dangerous, worktree);
            assert_eq!(argv[1], "--trust", "missing --trust for d={dangerous} w={worktree}");
        }
    }
}
