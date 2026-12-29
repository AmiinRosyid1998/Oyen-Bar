//! Has Claude Code and Codex look up how much of their plans is used. Each signs in by itself, with its own
//! program; Oyen Bar sees the numbers and never a token.
use serde_json::json;
use smooth_core::usage::{self, Plan};
use smooth_platform::{util, wins};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering::SeqCst};
use std::sync::{mpsc, Mutex};
use std::time::Duration;
use windows::Win32::System::Threading::{BELOW_NORMAL_PRIORITY_CLASS, CREATE_NO_WINDOW};

/// Nobody waits longer than that for an answer.
const PATIENCE: Duration = Duration::from_secs(30);

static BUSY: AtomicBool = AtomicBool::new(false);
/// When both were last asked, Unix seconds.
static ASKED: AtomicI64 = AtomicI64::new(0);
/// Asking cost something once, so it is not done again until the next start.
static COSTS: AtomicBool = AtomicBool::new(false);
static CODEX: Mutex<Option<Plan>> = Mutex::new(None);

fn folder(var: &str, rest: &str) -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os(var).filter(|v| !v.is_empty())?).join(rest))
}
/// A program on the path, where its installer puts it, or inside its extension for VS Code.
fn find(name: &str, usual: Option<PathBuf>, extension: &str, inside: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let on_path = std::env::split_paths(&path).map(|d| d.join(name)).find(|p| p.is_absolute() && p.is_file());
    on_path.or_else(|| usual.filter(|p| p.is_file())).or_else(|| {
        let all = std::fs::read_dir(folder("USERPROFILE", r".vscode\extensions")?).ok()?.flatten();
        let ours = all.filter(|d| d.file_name().to_string_lossy().starts_with(extension));
        ours.map(|d| d.path().join(inside)).filter(|p| p.is_file()).max_by_key(|p| p.metadata().and_then(|m| m.modified()).ok())
    })
}
fn claude_exe() -> Option<PathBuf> {
    find("claude.exe", folder("USERPROFILE", r".local\bin\claude.exe"), "anthropic.claude-code-", r"resources\native-binary\claude.exe")
}
fn codex_exe() -> Option<PathBuf> {
    find("codex.exe", folder("LOCALAPPDATA", r"Programs\OpenAI\Codex\bin\codex.exe"), "openai.chatgpt-", r"bin\windows-x86_64\codex.exe")
}
/// Where Claude Code keeps its settings and the last answer.
pub fn claude_kept() -> Option<PathBuf> {
    folder("CLAUDE_CONFIG_DIR", ".claude.json").or_else(|| folder("USERPROFILE", ".claude.json"))
}

fn start(exe: &Path, args: &[&str]) -> Option<Child> {
    let mut c = Command::new(exe);
    c.args(args).current_dir(util::data_dir()).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    c.creation_flags(CREATE_NO_WINDOW.0 | BELOW_NORMAL_PRIORITY_CLASS.0).spawn().ok()
}
/// What `read` makes of the output. The program is ended afterwards, or when it takes too long.
fn hear<T: Send + 'static>(mut p: Child, read: impl FnOnce(&mut Child) -> Option<T>) -> Option<T> {
    let (done, wait) = mpsc::channel::<()>();
    std::thread::scope(|s| {
        let p = &mut p;
        let id = p.id();
        s.spawn(move || {
            if wait.recv_timeout(PATIENCE) == Err(mpsc::RecvTimeoutError::Timeout) {
                wins::end(id);
            }
        });
        let out = read(p);
        drop(done);
        let _ = p.kill();
        let _ = p.wait();
        out
    })
}

/// Claude Code writes what it hears to its settings, where it is read from.
fn claude() {
    let Some(exe) = claude_exe().filter(|_| !COSTS.load(SeqCst)) else { return };
    // Nothing of the user's is loaded, no hook runs and no conversation is kept.
    let args = ["-p", "/usage", "--output-format", "json", "--no-session-persistence", "--setting-sources", "", "--strict-mcp-config", "--tools", "", "--model", "haiku"];
    let Some(p) = start(&exe, &args) else { return };
    let text = hear(p, |p| {
        drop(p.stdin.take());
        let mut t = String::new();
        p.stdout.take()?.read_to_string(&mut t).ok()?;
        Some(t)
    });
    if text.is_some_and(|t| !t.trim().is_empty() && !usage::was_free(&t)) {
        COSTS.store(true, SeqCst);
    }
}
fn codex() -> Option<Plan> {
    hear(start(&codex_exe()?, &["app-server"])?, |p| {
        let mut to = p.stdin.take()?;
        let hello = json!({"id": 1, "method": "initialize", "params": {"clientInfo": {"name": "oyen-bar", "version": env!("CARGO_PKG_VERSION")}}});
        writeln!(to, "{hello}").ok()?;
        for line in BufReader::new(p.stdout.take()?).lines() {
            let line = line.ok()?;
            let id = serde_json::from_str::<serde_json::Value>(&line).ok().and_then(|v| v.get("id")?.as_i64());
            match id {
                Some(1) => {
                    writeln!(to, "{}", json!({"method": "initialized"})).ok()?;
                    writeln!(to, "{}", json!({"id": 2, "method": "account/rateLimits/read"})).ok()?;
                }
                Some(2) => return usage::codex_answer(&line, util::now()),
                _ => {}
            }
        }
        None
    })
}

/// Ask both, unless that was done in the last `age` seconds. `true` when there may be something new.
pub fn ask(with_claude: bool, with_codex: bool, age: i64) -> bool {
    if util::now() - ASKED.load(SeqCst) < age || BUSY.swap(true, SeqCst) {
        return false;
    }
    ASKED.store(util::now(), SeqCst);
    std::thread::scope(|s| {
        if with_claude {
            s.spawn(claude);
        }
        if with_codex {
            if let Some(p) = codex() {
                *CODEX.lock().unwrap() = Some(p);
            }
        }
    });
    BUSY.store(false, SeqCst);
    true
}
/// What Codex last answered, if that was after the last sign-in.
pub fn codex_said(signed_in: Option<i64>) -> Option<Plan> {
    CODEX.lock().unwrap().clone().filter(|p| signed_in.is_none_or(|t| p.seen > t))
}
