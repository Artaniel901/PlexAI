//! Finished downloads scanned by Microsoft Defender (Options → Downloads; Windows only, off
//! until the user turns it on). `MpCmdRun.exe` is run as its own program, one file at a time,
//! with `-DisableRemediation`: its code 0 then means "no malware found" (without it, 0 is also
//! "found and removed"), and nothing is deleted or quarantined by this scan. Its code 2 is "a
//! threat, or the scan failed": shown as an alert, never as a certain virus. A scan that finds
//! nothing is not proof a file is safe.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

/// The longest one file's scan may take; then it is ended and counts as not scanned.
const LIMIT: Duration = Duration::from_secs(30 * 60);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Status {
    /// Finished while PlexAI asks whether to scan downloads (the first time): held until the
    /// answer, then scanned or let go.
    Asking,
    Queued,
    Scanning,
    NoThreat,
    Attention,
    Failed,
}

impl Status {
    pub fn blocks_open(&self) -> bool {
        matches!(
            self,
            Status::Asking
                | Status::Queued
                | Status::Scanning
                | Status::Attention
                | Status::Failed
        )
    }

    /// Waiting for its scan: the file must stay where it is (Move/Rename waits).
    pub fn pending(&self) -> bool {
        matches!(self, Status::Asking | Status::Queued | Status::Scanning)
    }

    /// What Download complete, a refused Open and the event log say, in the interface language.
    pub fn text(&self) -> &'static str {
        match self {
            // i18n: about a finished download: PlexAI is asking whether Microsoft Defender (Windows' antivirus) should scan downloads; the file opens once that is answered
            Status::Asking => crate::i18n::t("Answer whether Microsoft Defender should scan downloads first: this file opens after that."),
            Status::Queued | Status::Scanning => {
                // i18n: about a finished download: Microsoft Defender (Windows' antivirus) is checking the file; PlexAI's Open button works again once it is done
                crate::i18n::t("Microsoft Defender is scanning this file. It can be opened when the scan is done.")
            }
            // i18n: about a finished download: the antivirus scan found nothing
            Status::NoThreat => crate::i18n::t("Microsoft Defender found no threats in this file."),
            Status::Attention => {
                // i18n: about a finished download: the antivirus either found malware or failed to scan (its answer doesn't say which); PlexAI refuses to open the file; Windows Security is the name of Windows' app
                crate::i18n::t("Microsoft Defender reported a threat in this file, or could not finish scanning it. PlexAI won't open it: check Windows Security first.")
            }
            // i18n: about a finished download: the antivirus scan did not finish (it timed out or could not be run), so the file was never checked; PlexAI refuses to open it, and the user may open it from its folder if they trust where it came from
            Status::Failed => crate::i18n::t("Microsoft Defender could not finish scanning this file, so it was never checked. PlexAI won't open it: open it from its folder only if you trust where it came from."),
        }
    }
}

/// Whether a finished download opens now, given its scan: not while it is asked about or
/// scanned, nor after an alert, nor after a scan that did not finish (a file never checked must
/// not open because it was asked twice: one made to outlast the scan's limit would). A refusal is
/// said through dialogs::tell. `_warned` is what the old second-click override kept, left for
/// the callers that still hold one.
pub fn may_open(scan: Option<Status>, _warned: &std::cell::Cell<bool>) -> bool {
    match scan {
        Some(s) if s.blocks_open() => {
            // i18n: title of the message when a downloaded file can't be opened
            crate::dialogs::tell(crate::i18n::mark("Open"), s.text().to_owned());
            false
        }
        _ => true,
    }
}

/// A saved scan state at the next start: one that never finished runs again while scans are on
/// (`enabled`), and is forgotten otherwise, so no file stays shut waiting for a scan nobody runs.
pub fn resume(status: Option<Status>, enabled: bool) -> Option<Status> {
    match status {
        Some(s) if s.pending() => enabled.then_some(Status::Queued),
        other => other,
    }
}

/// Microsoft Defender's command-line scanner on this computer: the newest platform's, else the
/// copy Windows ships. None elsewhere, and where it isn't installed.
fn defender() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let dir = |var: &str| std::env::var_os(var).map(PathBuf::from);
        locate_in(
            &dir("ProgramData")?
                .join("Microsoft")
                .join("Windows Defender")
                .join("Platform"),
            &dir("ProgramFiles")?.join("Windows Defender"),
        )
    }
    #[cfg(not(windows))]
    None
}

/// Whether finished downloads can be scanned here (looked up once).
pub fn available() -> bool {
    static THERE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *THERE.get_or_init(|| defender().is_some())
}

/// Scan `path` on a thread of its own; the answer comes on the channel.
pub fn start(path: PathBuf) -> Receiver<Outcome> {
    let (tx, rx) = std::sync::mpsc::channel();
    // No thread: the sender is dropped, which the queue reads as a failed scan.
    let _ = std::thread::Builder::new()
        .name("defender-scan".into())
        .spawn(move || {
            let _ = tx.send(run(&path));
        });
    rx
}

fn run(path: &Path) -> Outcome {
    // A file, or the folder of a download of several files (a torrent's): Defender scans a
    // folder with everything in it.
    if !path.exists() {
        return Outcome::failed("the file is no longer there");
    }
    let Some(exe) = defender() else {
        return Outcome::failed("MpCmdRun.exe was not found");
    };
    let mut child = match defender_command(&exe, path).spawn() {
        Ok(child) => child,
        Err(e) => return Outcome::failed(e.to_string()),
    };
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Outcome::from_code(status.code()),
            Ok(None) if started.elapsed() >= LIMIT => {
                let _ = child.kill();
                let _ = child.wait();
                return Outcome::failed("the scan took too long and was stopped");
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(200)),
            Err(e) => return Outcome::failed(e.to_string()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub status: Status,
    pub detail: Option<String>,
}

impl Outcome {
    pub fn from_code(code: Option<i32>) -> Self {
        let status = classify(code);
        let detail = match status {
            Status::NoThreat => None,
            _ => Some(match code {
                Some(code) => format!("MpCmdRun exit code {code}"),
                None => "MpCmdRun ended without an exit code".into(),
            }),
        };
        Outcome { status, detail }
    }

    fn failed(detail: impl Into<String>) -> Self {
        Outcome {
            status: Status::Failed,
            detail: Some(detail.into()),
        }
    }
}

pub fn classify(code: Option<i32>) -> Status {
    match code {
        Some(0) => Status::NoThreat,
        Some(2) => Status::Attention,
        _ => Status::Failed,
    }
}

pub fn defender_command(exe: &Path, path: &Path) -> Command {
    let mut cmd = Command::new(exe);
    cmd.arg("-Scan")
        .arg("-ScanType")
        .arg("3")
        .arg("-File")
        .arg(path)
        .arg("-DisableRemediation")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

pub fn locate_in(platform: &Path, fallback: &Path) -> Option<PathBuf> {
    let version = |dir: &Path| -> Vec<u64> {
        dir.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
            .split(['.', '-'])
            .map(|part| part.parse().unwrap_or(0))
            .collect()
    };
    let newest = std::fs::read_dir(platform)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|dir| dir.join("MpCmdRun.exe").is_file())
        .max_by_key(|dir| version(dir))
        .map(|dir| dir.join("MpCmdRun.exe"));
    newest.or_else(|| {
        let fallback = fallback.join("MpCmdRun.exe");
        fallback.is_file().then_some(fallback)
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Work {
    pub id: u64,
    pub ticket: u64,
    pub path: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Started {
        id: u64,
        ticket: u64,
    },
    Finished {
        id: u64,
        ticket: u64,
        outcome: Outcome,
    },
}

struct Active {
    work: Work,
    answer: Receiver<Outcome>,
}

#[derive(Default)]
pub struct Queue {
    next_ticket: u64,
    pending: VecDeque<Work>,
    active: Option<Active>,
}

impl Queue {
    pub fn enqueue(&mut self, id: u64, path: PathBuf) -> u64 {
        self.next_ticket += 1;
        let ticket = self.next_ticket;
        self.pending.retain(|work| work.id != id);
        self.pending.push_back(Work { id, ticket, path });
        ticket
    }

    /// A scan runs or waits.
    /// Drop the waiting scan of download `id` (downloaded again: the file is not finished).
    pub fn forget(&mut self, id: u64) {
        self.pending.retain(|work| work.id != id);
    }

    pub fn busy(&self) -> bool {
        self.active.is_some() || !self.pending.is_empty()
    }

    pub fn poll_with(
        &mut self,
        mut start: impl FnMut(&Work) -> Receiver<Outcome>,
    ) -> Vec<Event> {
        let mut events = Vec::new();
        let finished = self.active.as_mut().and_then(|active| {
            match active.answer.try_recv() {
                Ok(outcome) => Some(outcome),
                Err(TryRecvError::Disconnected) => {
                    Some(Outcome::failed("the scan worker ended without an answer"))
                }
                Err(TryRecvError::Empty) => None,
            }
        });
        if let Some(outcome) = finished {
            let active = self.active.take().expect("an answered scan");
            events.push(Event::Finished {
                id: active.work.id,
                ticket: active.work.ticket,
                outcome,
            });
        }
        if self.active.is_none()
            && let Some(work) = self.pending.pop_front()
        {
            let answer = start(&work);
            events.push(Event::Started {
                id: work.id,
                ticket: work.ticket,
            });
            self.active = Some(Active { work, answer });
        }
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::ffi::OsString;
    use std::path::{Path, PathBuf};
    use std::rc::Rc;
    use std::sync::mpsc;

    #[test]
    fn only_a_successful_scan_reports_no_threats() {
        assert_eq!(classify(Some(0)), Status::NoThreat);
        assert_eq!(classify(Some(2)), Status::Attention);
        assert_eq!(classify(Some(1)), Status::Failed);
        assert_eq!(classify(None), Status::Failed);
    }

    #[test]
    fn pending_alert_and_unfinished_results_keep_the_file_from_opening() {
        for status in [
            Status::Asking,
            Status::Queued,
            Status::Scanning,
            Status::Attention,
            Status::Failed,
        ] {
            assert!(status.blocks_open(), "{status:?}");
        }
        assert!(!Status::NoThreat.blocks_open());
    }

    /// SCAN-02: a scan that did not finish (Defender timed out, the worker died, the program
    /// would not start) leaves the file shut. It used to open at the second click, so a file made
    /// to outlast the scan's limit opened never scanned.
    #[test]
    fn a_scan_that_never_finished_keeps_the_file_shut() {
        // The worker ends without an answer: its sender is dropped.
        let mut queue = Queue::default();
        queue.enqueue(1, PathBuf::from("huge.bin"));
        let mut start = |_: &Work| mpsc::channel().1;
        queue.poll_with(&mut start);
        let events = queue.poll_with(&mut start);
        let [Event::Finished { outcome, .. }] = events.as_slice() else {
            panic!("a dead worker ends its scan: {events:?}");
        };
        assert_eq!(outcome.status, Status::Failed);
        // That, a timeout and every exit code but 0 and 2 all end as Failed, never as opened.
        let timeout = Outcome::failed("the scan took too long and was stopped");
        let others = [Outcome::from_code(None), Outcome::from_code(Some(1))];
        let warned = std::cell::Cell::new(false);
        for ended in [outcome, &timeout, &others[0], &others[1]] {
            assert!(ended.status.blocks_open(), "{ended:?}");
            for _ in 0..3 {
                assert!(!may_open(Some(ended.status), &warned), "{ended:?}");
            }
        }
    }

    #[test]
    fn a_scan_cut_short_by_a_restart_runs_again_or_is_forgotten() {
        for pending in [Status::Asking, Status::Queued, Status::Scanning] {
            assert_eq!(resume(Some(pending), true), Some(Status::Queued));
            assert_eq!(resume(Some(pending), false), None);
        }
        for done in [Status::NoThreat, Status::Attention, Status::Failed] {
            assert_eq!(resume(Some(done), true), Some(done));
            assert_eq!(resume(Some(done), false), Some(done));
        }
        assert_eq!(resume(None, true), None);
    }

    #[test]
    fn the_defender_command_scans_one_path_without_remediation() {
        let exe = Path::new("C:\\Defender\\MpCmdRun.exe");
        let file = Path::new("C:\\Downloads\\a file & harmless.txt");
        let cmd = defender_command(exe, file);
        assert_eq!(cmd.get_program(), exe.as_os_str());
        let args: Vec<OsString> = cmd.get_args().map(OsString::from).collect();
        assert_eq!(
            args,
            [
                "-Scan",
                "-ScanType",
                "3",
                "-File",
                "C:\\Downloads\\a file & harmless.txt",
                "-DisableRemediation",
            ]
        );
    }

    #[test]
    fn the_newest_defender_platform_wins_and_the_inbox_copy_is_the_fallback() {
        let dir = tempfile::tempdir().unwrap();
        let platform = dir.path().join("Platform");
        let fallback = dir.path().join("Windows Defender");
        for version in ["4.9.24090.1-0", "4.18.24100.2-0", "not-a-platform"] {
            std::fs::create_dir_all(platform.join(version)).unwrap();
        }
        std::fs::write(
            platform.join("4.9.24090.1-0").join("MpCmdRun.exe"),
            b"old",
        )
        .unwrap();
        std::fs::write(
            platform.join("4.18.24100.2-0").join("MpCmdRun.exe"),
            b"new",
        )
        .unwrap();
        assert_eq!(
            locate_in(&platform, &fallback),
            Some(platform.join("4.18.24100.2-0").join("MpCmdRun.exe"))
        );

        std::fs::create_dir_all(&fallback).unwrap();
        std::fs::write(fallback.join("MpCmdRun.exe"), b"inbox").unwrap();
        assert_eq!(
            locate_in(&dir.path().join("missing"), &fallback),
            Some(fallback.join("MpCmdRun.exe"))
        );
    }

    #[test]
    fn scans_run_one_at_a_time() {
        let mut queue = Queue::default();
        let first = queue.enqueue(1, PathBuf::from("first.bin"));
        let second = queue.enqueue(2, PathBuf::from("second.bin"));
        let starts = Rc::new(RefCell::new(Vec::new()));
        let recorded = starts.clone();
        let mut start = move |work: &Work| {
            let (tx, rx) = mpsc::channel();
            recorded.borrow_mut().push((work.ticket, tx));
            rx
        };
        let events = queue.poll_with(&mut start);
        assert!(matches!(
            events.as_slice(),
            [Event::Started { id: 1, ticket }] if *ticket == first
        ));
        assert!(queue.poll_with(&mut start).is_empty());

        starts
            .borrow_mut()
            .remove(0)
            .1
            .send(Outcome::from_code(Some(0)))
            .unwrap();
        let events = queue.poll_with(&mut start);
        assert!(matches!(
            events.as_slice(),
            [Event::Finished { id: 1, ticket: done, outcome },
             Event::Started { id: 2, ticket: started }]
                if *done == first && *started == second && outcome.status == Status::NoThreat
        ));
        let waiting = starts.borrow();
        assert_eq!(waiting.len(), 1, "the first scan's sender was taken");
        assert_eq!(waiting[0].0, second);
    }

    /// The one rule every Open follows (the list, Download complete, Properties, a torrent's
    /// files): held while asked about or scanned, after an alert and after a scan that did not
    /// finish, however often it is asked.
    #[test]
    fn opening_waits_for_the_scan_and_never_opens_an_unscanned_file() {
        let warned = std::cell::Cell::new(false);
        assert!(may_open(None, &warned));
        assert!(may_open(Some(Status::NoThreat), &warned));
        for held in [
            Status::Asking,
            Status::Queued,
            Status::Scanning,
            Status::Attention,
            Status::Failed,
        ] {
            assert!(!may_open(Some(held), &warned), "{held:?}");
            assert!(!may_open(Some(held), &warned), "{held:?}, asked again");
        }
    }

    #[test]
    fn a_download_downloaded_again_loses_its_waiting_scan() {
        let mut queue = Queue::default();
        queue.enqueue(1, PathBuf::from("a.bin"));
        queue.enqueue(2, PathBuf::from("b.bin"));
        queue.forget(1);
        let events = queue.poll_with(|_| mpsc::channel().1);
        assert!(matches!(events.as_slice(), [Event::Started { id: 2, .. }]));
    }

    #[test]
    fn a_folder_is_scanned_with_what_is_in_it() {
        let dir = tempfile::tempdir().unwrap();
        // A folder that is there is handed to Defender, not refused as "no longer there".
        let outcome = run(dir.path());
        assert_ne!(outcome.detail.as_deref(), Some("the file is no longer there"));
        assert_eq!(
            run(&dir.path().join("gone")).detail.as_deref(),
            Some("the file is no longer there")
        );
    }

    #[test]
    fn a_new_ticket_supersedes_pending_work_for_the_same_download() {
        let mut queue = Queue::default();
        let old = queue.enqueue(7, PathBuf::from("old.bin"));
        let new = queue.enqueue(7, PathBuf::from("new.bin"));
        assert_ne!(old, new);
        let mut start = |work: &Work| {
            assert_eq!(work.ticket, new);
            assert_eq!(work.path, PathBuf::from("new.bin"));
            mpsc::channel().1
        };
        let events = queue.poll_with(&mut start);
        assert!(matches!(
            events.as_slice(),
            [Event::Started { id: 7, ticket }] if *ticket == new
        ));
    }
}
