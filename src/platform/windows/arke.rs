//! Bounded client for Arke's local integration API (v1).
//!
//! Arke's search command is a command-line/pipe request, not an HTTP endpoint.
//! The worker owns the child process so the UI thread never waits on Arke.

use std::collections::HashSet;
use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::core::file_search::{self, FileHit, SearchError};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const ARKE_QUERY_TIMEOUT: Duration = Duration::from_secs(5);

type Notify = dyn Fn(u64, String, Result<(Vec<FileHit>, usize), SearchError>) + Send + Sync;

struct Request {
    query: String,
    generation: u64,
}
struct Pending {
    latest: Option<Request>,
    closed: bool,
}
struct Mailbox {
    pending: Mutex<Pending>,
    wake: Condvar,
}

pub struct Worker {
    mailbox: Arc<Mailbox>,
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    pub fn start(
        executable: String,
        notify: impl Fn(u64, String, Result<(Vec<FileHit>, usize), SearchError>) + Send + Sync + 'static,
    ) -> std::io::Result<Self> {
        let mailbox = Arc::new(Mailbox {
            pending: Mutex::new(Pending {
                latest: None,
                closed: false,
            }),
            wake: Condvar::new(),
        });
        let worker_mailbox = mailbox.clone();
        let thread = thread::Builder::new()
            .name("velo-arke-search".into())
            .spawn(move || worker(worker_mailbox, executable, Box::new(notify)))?;
        Ok(Self {
            mailbox,
            thread: Some(thread),
        })
    }

    pub fn query(&self, query: String, generation: u64) -> bool {
        let Ok(mut pending) = self.mailbox.pending.lock() else {
            return false;
        };
        if pending.closed {
            return false;
        }
        pending.latest = Some(Request { query, generation });
        self.mailbox.wake.notify_one();
        true
    }

    pub fn cancel(&self) {
        if let Ok(mut pending) = self.mailbox.pending.lock() {
            pending.latest = None;
        }
    }

    pub fn request_stop(&self) {
        if let Ok(mut pending) = self.mailbox.pending.lock() {
            pending.closed = true;
            pending.latest = None;
            self.mailbox.wake.notify_all();
        }
    }

    pub fn is_finished(&self) -> bool {
        self.thread.as_ref().is_none_or(JoinHandle::is_finished)
    }

    pub fn accepting(&self) -> bool {
        self.mailbox
            .pending
            .lock()
            .is_ok_and(|pending| !pending.closed)
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.request_stop();
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            eprintln!("event=arke_worker_shutdown_error");
        }
    }
}

fn take_request(mailbox: &Mailbox, timeout: Duration) -> Option<Request> {
    let deadline = Instant::now() + timeout;
    let mut pending = mailbox.pending.lock().ok()?;
    loop {
        if pending.closed {
            return None;
        }
        if let Some(request) = pending.latest.take() {
            return Some(request);
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            pending.closed = true;
            return None;
        }
        let (next, result) = mailbox.wake.wait_timeout(pending, remaining).ok()?;
        pending = next;
        if result.timed_out() && pending.latest.is_none() {
            pending.closed = true;
            return None;
        }
    }
}

fn coalesce(mailbox: &Mailbox, mut request: Request) -> Option<Request> {
    let deadline = Instant::now() + file_search::QUERY_DEBOUNCE;
    let mut pending = mailbox.pending.lock().ok()?;
    loop {
        if pending.closed {
            return None;
        }
        if let Some(latest) = pending.latest.take() {
            request = latest;
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Some(request);
        }
        let (next, _) = mailbox.wake.wait_timeout(pending, remaining).ok()?;
        pending = next;
    }
}

fn worker(mailbox: Arc<Mailbox>, executable: String, notify: Box<Notify>) {
    while let Some(request) = take_request(&mailbox, file_search::IDLE_SHUTDOWN)
        .and_then(|request| coalesce(&mailbox, request))
    {
        if request.query.is_empty() {
            continue;
        }
        let result = search(&executable, &request.query);
        notify(request.generation, request.query, result);
    }
    if let Ok(mut pending) = mailbox.pending.lock() {
        pending.closed = true;
        pending.latest = None;
    }
}

fn search(executable: &str, query: &str) -> Result<(Vec<FileHit>, usize), SearchError> {
    let path = resolve_executable(executable)?;
    let request = serde_json::json!({
        "v": 1,
        "cmd": "search",
        "query": query,
        "limit": file_search::MAX_RESULTS,
        "scope": "computer",
    })
    .to_string();
    let mut command = Command::new(&path);
    command
        .args(["--api", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    command.creation_flags(CREATE_NO_WINDOW);
    let mut child = command.spawn().map_err(|_| SearchError::NotRunning)?;
    if let Some(mut stdin) = child.stdin.take()
        && stdin.write_all(request.as_bytes()).is_err()
    {
        let _ = child.kill();
        let _ = child.wait();
        return Err(SearchError::Ipc);
    }
    let stdout = child.stdout.take().ok_or(SearchError::Ipc)?;
    let stderr = child.stderr.take().ok_or(SearchError::Ipc)?;
    let stdout_reader = thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stdout.take(4 * 1024 * 1024).read_to_end(&mut bytes);
        bytes
    });
    let stderr_reader = thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stderr.take(64 * 1024).read_to_end(&mut bytes);
        bytes
    });
    let deadline = Instant::now() + ARKE_QUERY_TIMEOUT;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(10));
            }
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = stdout_reader.join();
                let _ = stderr_reader.join();
                return Err(SearchError::Timeout);
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(SearchError::Ipc);
            }
        }
    };
    let stdout = stdout_reader.join().map_err(|_| SearchError::Ipc)?;
    let stderr = stderr_reader.join().map_err(|_| SearchError::Ipc)?;
    let text = String::from_utf8(stdout).map_err(|_| SearchError::Protocol)?;
    if let Ok(value) = serde_json::from_str::<Value>(text.trim()) {
        if let Some(error) = value.get("error") {
            return Err(map_error(error));
        }
        if value.get("v").and_then(Value::as_i64) == Some(1)
            && let Some(hits) = value.get("hits").and_then(Value::as_array)
        {
            return parse_hits(query, hits);
        }
    }
    if !status.success() || text.trim().is_empty() {
        let _ = stderr;
        return Err(SearchError::Ipc);
    }
    Err(SearchError::Protocol)
}

fn map_error(error: &Value) -> SearchError {
    match error.get("code").and_then(Value::as_str) {
        Some("unavailable") => SearchError::Unavailable,
        Some("bad_request") => SearchError::BadRequest,
        Some("unsupported_version") | Some("unknown_command") | Some("not_allowed") => {
            SearchError::Incompatible
        }
        _ => SearchError::Ipc,
    }
}

fn parse_hits(query: &str, values: &[Value]) -> Result<(Vec<FileHit>, usize), SearchError> {
    let mut hits = Vec::with_capacity(values.len().min(file_search::MAX_RESULTS));
    let mut seen = HashSet::new();
    for value in values.iter().take(file_search::MAX_RESULTS) {
        let path = value
            .get("path")
            .and_then(Value::as_str)
            .ok_or(SearchError::Protocol)?;
        if path.is_empty() || path.contains('\0') || !Path::new(path).is_absolute() {
            return Err(SearchError::Protocol);
        }
        if seen.insert(path.to_owned()) {
            hits.push(FileHit {
                path: path.to_owned(),
                is_folder: value
                    .get("is_dir")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
            });
        }
    }
    file_search::rank_hits(query, &mut hits);
    let total = hits.len();
    Ok((hits, total))
}

fn resolve_executable(configured: &str) -> Result<PathBuf, SearchError> {
    let path = if configured.trim().is_empty() {
        default_executable().ok_or(SearchError::NotConfigured)?
    } else {
        PathBuf::from(configured.trim())
    };
    if !path.is_absolute()
        || !path.is_file()
        || !path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("exe"))
    {
        return Err(SearchError::NotConfigured);
    }
    Ok(path)
}

pub fn default_executable() -> Option<PathBuf> {
    let roots = [
        std::env::var_os("ProgramW6432"),
        std::env::var_os("ProgramFiles"),
        std::env::var_os("ProgramFiles(x86)"),
        std::env::var_os("LOCALAPPDATA"),
    ]
    .into_iter()
    .flatten()
    .map(PathBuf::from);
    for root in roots {
        for candidate in [
            root.join("Arke").join("Arke.exe"),
            root.join("Programs").join("Arke").join("Arke.exe"),
        ] {
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|root| root.join("Arke.exe"))
        .find(|candidate| candidate.is_file())
}

pub fn launch(executable: &str) -> Result<(), SearchError> {
    let path = resolve_executable(executable)?;
    let mut command = Command::new(path);
    command.creation_flags(CREATE_NO_WINDOW);
    command
        .spawn()
        .map(|_| ())
        .map_err(|_| SearchError::NotRunning)
}

pub fn site_url() -> &'static str {
    "https://github.com/Koimsurai/Arke/releases"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(path: &str, is_dir: bool) -> Value {
        serde_json::json!({"path": path, "is_dir": is_dir, "size": null})
    }

    #[test]
    fn search_reply_preserves_and_ranks_arke_hits() {
        let values = vec![
            hit("C:/work/FIRST_report.txt", false),
            hit("C:/work/report.txt", false),
            hit("C:/work/report", true),
        ];
        let (hits, total) = parse_hits("report", &values).unwrap();
        assert_eq!(total, 3);
        assert_eq!(hits[0].name(), "report");
        assert_eq!(hits[1].name(), "report.txt");
    }

    #[test]
    #[ignore = "requires a running Arke instance with its computer index ready"]
    fn live_search_uses_the_running_arke_index() {
        let executable = default_executable().expect("Arke.exe should be discoverable");
        let (hits, total) =
            search(&executable.to_string_lossy(), "README").expect("Arke search should succeed");
        assert!(total > 0, "the live index should contain README files");
        assert!(hits.iter().all(|hit| Path::new(&hit.path).is_absolute()));
    }

    #[test]
    fn arke_error_codes_map_to_provider_neutral_errors() {
        assert_eq!(
            map_error(&serde_json::json!({"code": "unavailable"})),
            SearchError::Unavailable
        );
        assert_eq!(
            map_error(&serde_json::json!({"code": "bad_request"})),
            SearchError::BadRequest
        );
        assert_eq!(
            map_error(&serde_json::json!({"code": "unsupported_version"})),
            SearchError::Incompatible
        );
    }
}
