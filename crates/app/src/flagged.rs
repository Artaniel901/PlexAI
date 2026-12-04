//! Offering to delete a download Microsoft Defender flagged (crate::scan, status `Attention`).
//! Nothing here deletes by itself: only a click on "Delete file" (or "Delete N files") does, Keep
//! is the default answer, and only the download's own files are ever touched (never a folder
//! whole, never a path the download does not own).

use std::path::{Path, PathBuf};

use crate::model::{Item, Status};
use crate::scan::Status as Scan;

/// How a deleted download can be had again, for the text that says so.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WayBack {
    Redownload,
    Torrent,
    Video,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Offer {
    /// Nothing to offer: not a Microsoft Defender alert, or already dealt with.
    None,
    /// `files` of its own are there now (0: they are gone).
    Delete { files: usize, back: WayBack },
    /// The download's folder may hold other files: PlexAI only shows where it is.
    FolderOnly,
}

/// Whether a download is one Microsoft Defender raised an alert about, whose file is still the
/// user's to decide on: finished, alert, not deleted already, not running (`running`: a
/// Redownload is).
fn applies(i: &Item, running: bool) -> bool {
    i.status == Status::Complete && i.scan == Some(Scan::Attention) && !i.file_deleted && !running
}

/// The only gate for the box, the right-click menu entry and the deletion itself.
pub fn offer(i: &Item) -> Offer {
    if !applies(i, i.live.is_some()) {
        return Offer::None;
    }
    // A gallery's folder may hold other files (#58); Remove with files leaves it too.
    if i.gallery.is_some() {
        return Offer::FolderOnly;
    }
    match own_files(i) {
        Some(files) => Offer::Delete {
            files: files.len(),
            back: way_back(i),
        },
        None => Offer::FolderOnly,
    }
}

fn way_back(i: &Item) -> WayBack {
    if i.torrent.is_some() || i.remote.is_some() {
        WayBack::Torrent
    } else if i.video.is_some() {
        WayBack::Video
    } else {
        WayBack::Redownload
    }
}

/// The download's own files that exist now, each checked to lie inside what the row stands for
/// (`dest`): one file for a web or video download, a torrent's files as its .torrent lists them.
/// None when nothing says which files are its own (a gallery's folder, a debrid download's):
/// such a folder is never emptied.
pub fn own_files(i: &Item) -> Option<Vec<PathBuf>> {
    let listing = i
        .torrent
        .as_ref()
        .filter(|_| i.dest.is_dir())
        .and_then(|t| torrent_listing(&t.hash));
    own_files_listed(i, listing)
}

fn torrent_listing(hash: &str) -> Option<Vec<mdm_torrent::FileEntry>> {
    let bytes = std::fs::read(crate::torrents::torrent_file(hash)?).ok()?;
    mdm_torrent::files_from_bytes(&bytes).ok()
}

fn own_files_listed(
    i: &Item,
    listing: Option<Vec<mdm_torrent::FileEntry>>,
) -> Option<Vec<PathBuf>> {
    if i.gallery.is_some() {
        return None;
    }
    let dest = &i.dest;
    let meta = match std::fs::metadata(dest) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(Vec::new()),
        Err(_) => return None,
    };
    if meta.is_file() {
        return Some(vec![dest.clone()]);
    }
    // A folder: only a torrent's, and only the files its metadata names.
    i.torrent.as_ref()?;
    let canon = std::fs::canonicalize(dest).ok()?;
    // Only the files the user chose to download (indexes into the whole list, as `dest_for`).
    let chosen = i.torrent.as_ref().and_then(|t| t.files.as_deref());
    let mut files = Vec::new();
    let mut refused = 0;
    for (n, entry) in listing?.into_iter().enumerate() {
        if entry.padding || chosen.is_some_and(|c| !c.contains(&n)) {
            continue;
        }
        let path = dest.join(&entry.path);
        // Never a path that climbs out of the folder (or starts anew); resolved, it must be a
        // file inside the folder (a link out of it is not its own).
        let inside = entry
            .path
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_)))
            && std::fs::canonicalize(&path).is_ok_and(|c| c.starts_with(&canon) && c.is_file());
        if inside {
            files.push(path);
        } else if std::fs::symlink_metadata(&path).is_ok() {
            refused += 1;
        }
    }
    // Files are there but none may be touched: not "gone", the folder is only shown.
    if files.is_empty() && refused > 0 {
        return None;
    }
    Some(files)
}

/// What the user chose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Delete,
    Keep,
}

/// The box's buttons, in order: Delete file, Keep.
const DELETE: usize = 0;
const KEEP: usize = 1;

/// The answer for what was pressed in one frame: Enter, Escape and the window's close are Keep
/// (also when Delete file has the focus: Enter clicks a focused button), only the Delete button
/// itself is Delete.
pub fn choice(enter: bool, escape: bool, closed: bool, hit: Option<usize>) -> Option<Choice> {
    crate::dialogs::pick(enter, escape, closed, hit, KEEP).map(|i| {
        if i == DELETE {
            Choice::Delete
        } else {
            Choice::Keep
        }
    })
}

#[derive(Debug, PartialEq, Eq)]
pub enum Deleted {
    /// Every file it had is deleted.
    Done,
    /// There was nothing to delete: the files were not there.
    Gone,
    /// Another program has this file open; it stays. The count: the files already deleted.
    Locked(PathBuf, usize),
    /// As Locked, for any other reason (its text); the count: the files already deleted.
    Failed(PathBuf, String, usize),
}

/// Delete these files permanently (not to the Recycle Bin), files only, one by one: those that
/// can go, go; the first that can't is the answer, and it stays where it is.
pub fn delete_files(paths: &[PathBuf]) -> Deleted {
    let mut deleted = 0;
    let mut first_left: Option<(PathBuf, bool, String)> = None;
    for path in paths {
        let result = if std::fs::symlink_metadata(path).is_ok_and(|m| m.is_dir()) {
            Err(std::io::Error::other("it is a folder"))
        } else {
            std::fs::remove_file(path)
        };
        match result {
            Ok(()) => deleted += 1,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                first_left.get_or_insert_with(|| {
                    // ERROR_SHARING_VIOLATION (32), ERROR_LOCK_VIOLATION (33), access denied (5).
                    let locked = matches!(e.raw_os_error(), Some(32 | 33 | 5))
                        || e.kind() == std::io::ErrorKind::PermissionDenied;
                    (path.clone(), locked, e.to_string())
                });
            }
        }
    }
    match first_left {
        Some((path, true, _)) => Deleted::Locked(path, deleted),
        Some((path, false, error)) => Deleted::Failed(path, error, deleted),
        None if deleted > 0 => Deleted::Done,
        None => Deleted::Gone,
    }
}

/// The torrent's own sub-folders (and its folder) that its deleted files left empty. A folder
/// with anything in it stays: `remove_dir` fails there.
fn tidy_folders(dest: &Path, deleted: &[PathBuf]) {
    if !dest.is_dir() {
        return;
    }
    for file in deleted {
        let mut dir = file.parent();
        while let Some(d) = dir {
            if !d.starts_with(dest) || std::fs::remove_dir(d).is_err() || d == dest {
                break;
            }
            dir = d.parent();
        }
    }
}

/// The row after a delete, without touching the disk. `Done` and `Gone` leave it in the list as
/// Deleted; a file that could not go leaves it as it was.
pub fn after_delete(i: &mut Item, d: &Deleted) {
    match d {
        Deleted::Done => {
            // i18n: event log entry: the finished file was deleted from the disk, at the user's choice, after Microsoft Defender (the antivirus) raised an alert about it
            i.note(crate::i18n::t(
                "Deleted permanently after Microsoft Defender's alert",
            ));
        }
        Deleted::Gone => {
            // i18n: event log entry: the user asked to delete the file Microsoft Defender flagged, but it was no longer in its folder
            i.note(crate::i18n::t(
                "Nothing deleted: the file was no longer in its folder",
            ));
        }
        Deleted::Locked(..) | Deleted::Failed(..) => return,
    }
    i.file_deleted = true;
    i.scan = None;
}

/// Downloaded again, or finished anew: no longer a deleted file.
pub fn forget_deleted(i: &mut Item) {
    i.file_deleted = false;
}

/// Delete the files of download `i` the box was opened for: only if it is still the same alert
/// (`ticket` is its scan's), only its own files, and `release` first lets the torrent session
/// go of them. None when the row no longer applies: nothing was touched.
pub fn delete_item(i: &mut Item, ticket: u64, release: impl FnOnce(&Item)) -> Option<Deleted> {
    if i.scan_ticket != ticket || !matches!(offer(i), Offer::Delete { .. }) {
        return None;
    }
    let files = own_files(i)?;
    if !files.is_empty() {
        release(i);
    }
    let d = delete_files(&files);
    if matches!(d, Deleted::Done) {
        tidy_folders(&i.dest, &files);
    }
    after_delete(i, &d);
    Some(d)
}

// ---- The words ---------------------------------------------------------------------------------

fn way_back_text(back: WayBack, files: usize) -> String {
    let many = files > 1;
    match (back, many) {
        // i18n: the right-click menu's command "Redownload" is named in this sentence; it gives back the file just deleted
        (WayBack::Redownload, false) => {
            crate::i18n::t("Redownload in the right-click menu gets it back.").to_owned()
        }
        // i18n: as the sentence before, for several files; "Redownload" is the menu command's name
        (WayBack::Redownload, true) => {
            crate::i18n::t("Redownload in the right-click menu gets them back.").to_owned()
        }
        // i18n: about a torrent's file just deleted: adding the same torrent again downloads it
        (WayBack::Torrent, false) => {
            crate::i18n::t("Adding the torrent again gets it back.").to_owned()
        }
        // i18n: about a torrent's files just deleted, several
        (WayBack::Torrent, true) => {
            crate::i18n::t("Adding the torrent again gets them back.").to_owned()
        }
        // i18n: about a video downloaded from a page and just deleted: downloading it again from the page
        (WayBack::Video, _) => {
            crate::i18n::t("Downloading the video again gets it back.").to_owned()
        }
    }
}

fn skips_the_bin(files: usize) -> String {
    if files > 1 {
        // i18n: deleted files are not moved to the Recycle Bin, several
        crate::i18n::t("They skip the Recycle Bin.").to_owned()
    } else {
        // i18n: a deleted file is not moved to the Recycle Bin
        crate::i18n::t("It skips the Recycle Bin.").to_owned()
    }
}

fn join(parts: &[String]) -> String {
    parts.join(" ")
}

/// The question the Microsoft Defender box ends with.
pub fn question(files: usize, back: WayBack) -> String {
    let ask = if files > 1 {
        crate::i18n::fmt(
            // i18n: {n} is how many files the download has; never shown for one
            &crate::i18n::tn(
                files as u64,
                "Delete its {n} file permanently?",
                "Delete its {n} files permanently?",
            ),
            &[("n", &crate::i18n::integer(files as u64))],
        )
    } else {
        // i18n: asks whether to delete the finished file Microsoft Defender flagged; "it" is the file
        crate::i18n::t("Delete it permanently?").to_owned()
    };
    join(&[ask, skips_the_bin(files), way_back_text(back, files)])
}

/// The Microsoft Defender box: the alert as the notice said it, then the question.
pub fn defender_text(name: &str, files: usize, back: WayBack) -> String {
    format!(
        "{}: {}\n\n{}",
        crate::i18n::isolate(name),
        Scan::Attention.text(),
        question(files, back)
    )
}

/// The box of the right-click menu entry.
pub fn confirm_text(name: &str, files: usize, back: WayBack) -> String {
    let file = crate::i18n::isolate(name);
    let (ask, threat) = if files > 1 {
        (
            crate::i18n::fmt(
                // i18n: {n} is how many files the download has, {file} the download's name; never shown for one; use your language's quotation marks
                &crate::i18n::tn(
                    files as u64,
                    "Delete the {n} file of “{file}” permanently?",
                    "Delete the {n} files of “{file}” permanently?",
                ),
                &[("n", &crate::i18n::integer(files as u64)), ("file", &file)],
            ),
            // i18n: about several files; the antivirus' answer doesn't say whether it found a threat or just failed to scan
            crate::i18n::t(
                "Microsoft Defender reported a threat in them, or could not finish scanning them.",
            ),
        )
    } else {
        (
            crate::i18n::fmt(
                // i18n: {file} is the file name; use your language's quotation marks
                crate::i18n::t("Delete “{file}” permanently?"),
                &[("file", &file)],
            ),
            // i18n: about one file; the antivirus' answer doesn't say whether it found a threat or just failed to scan
            crate::i18n::t(
                "Microsoft Defender reported a threat in it, or could not finish scanning it.",
            ),
        )
    };
    join(&[
        ask,
        threat.to_owned(),
        skips_the_bin(files),
        way_back_text(back, files),
    ])
}

/// The Delete button's label.
pub fn delete_label(files: usize) -> String {
    if files > 1 {
        crate::i18n::fmt(
            // i18n: button: delete {n} files; never shown for one
            &crate::i18n::tn(files as u64, "Delete {n} file", "Delete {n} files"),
            &[("n", &crate::i18n::integer(files as u64))],
        )
    } else {
        // i18n: button, verb: delete the flagged file
        crate::i18n::t("Delete file").to_owned()
    }
}

/// After a stop on a locked or failed file: how many of the download's other files went already
/// (empty when none did).
fn already_deleted(n: usize) -> String {
    if n == 0 {
        return String::new();
    }
    crate::i18n::fmt(
        // i18n: {n} is how many other files of the download were deleted before one could not be; shown after the sentence about that file
        &crate::i18n::tn(
            n as u64,
            "{n} other file was already deleted.",
            "{n} other files were already deleted.",
        ),
        &[("n", &crate::i18n::integer(n as u64))],
    )
}

fn with_already_deleted(text: String, n: usize) -> String {
    match already_deleted(n) {
        s if s.is_empty() => text,
        s => format!("{text}\n\n{s}"),
    }
}

fn locked_text(file: &str, deleted: usize) -> String {
    with_already_deleted(locked_sentence(file), deleted)
}

fn locked_sentence(file: &str) -> String {
    crate::i18n::fmt(
        // i18n: {file} is the file name; use your language's quotation marks; shown when another program has the file open
        crate::i18n::t(
            "“{file}” was not deleted: another program has it open. Close that program and try again, or delete the file from its folder.",
        ),
        &[("file", &crate::i18n::isolate(file))],
    )
}

fn gone_text(file: &str) -> String {
    crate::i18n::fmt(
        // i18n: {file} is the file name; use your language's quotation marks
        crate::i18n::t("“{file}” is no longer in its folder, so there was nothing to delete."),
        &[("file", &crate::i18n::isolate(file))],
    )
}

fn failed_text(file: &str, error: &str, deleted: usize) -> String {
    with_already_deleted(
        crate::i18n::fmt(
            crate::i18n::t("{file} could not be deleted from the disk: {error}"),
            &[("file", &crate::i18n::isolate(file)), ("error", error)],
        ),
        deleted,
    )
}

// ---- The boxes -----------------------------------------------------------------------------------

enum Kind {
    /// The scan's own notice, ending with the question.
    Defender {
        files: usize,
        back: WayBack,
    },
    /// The right-click menu's confirmation.
    Confirm {
        files: usize,
        back: WayBack,
    },
    /// A folder PlexAI can't tell the download's own files in (a gallery's, #58): where it is,
    /// not a question.
    Folder {
        gallery: bool,
    },
    /// A file stayed; the count: the download's files deleted before it.
    Locked(PathBuf, usize),
    Gone,
    Failed(PathBuf, String, usize),
}

/// A box that is open: for download `id`, whose alert was scan `ticket`'s.
struct Open {
    id: u64,
    ticket: u64,
    name: String,
    folder: PathBuf,
    kind: Kind,
}

/// What a box's answer asks the app to do.
pub enum Answer {
    /// Delete download `id`'s flagged files (if it is still the alert `ticket`).
    Delete {
        id: u64,
        ticket: u64,
    },
    OpenFolder(PathBuf),
    Closed,
}

/// The offer queue and the box on screen (one at a time).
#[derive(Default)]
pub struct Boxes {
    /// Downloads whose scan ended in an alert, in order, one entry each.
    queue: Vec<u64>,
    /// Boxes asked for (the menu's, a result) while another is open: they follow it.
    later: Vec<Open>,
    open: Option<Open>,
}

/// What `Boxes::next` asks the app about a queued download: its name, folder and the alert's
/// ticket, its `offer` now, and whether it is a gallery.
pub struct Found {
    pub name: String,
    pub folder: PathBuf,
    pub ticket: u64,
    pub offer: Offer,
    pub gallery: bool,
}

impl Boxes {
    /// A scan ended in an alert: the offer waits for its turn.
    pub fn queue(&mut self, id: u64) {
        if !self.queue.contains(&id) && self.open.as_ref().is_none_or(|o| o.id != id) {
            self.queue.push(id);
        }
    }

    /// The next queued download's box opens when none is open, if it still applies (removed,
    /// downloaded again or already deleted: skipped without a word).
    pub fn next(&mut self, find: impl Fn(u64) -> Option<Found>) {
        if self.open.is_none() && !self.later.is_empty() {
            self.open = Some(self.later.remove(0));
        }
        while self.open.is_none() && !self.queue.is_empty() {
            let id = self.queue.remove(0);
            let Some(found) = find(id) else {
                continue;
            };
            let kind = match found.offer {
                Offer::Delete { files, back } if files > 0 => Kind::Defender { files, back },
                Offer::FolderOnly => Kind::Folder {
                    gallery: found.gallery,
                },
                _ => continue,
            };
            self.open = Some(Open {
                id,
                ticket: found.ticket,
                name: found.name,
                folder: found.folder,
                kind,
            });
        }
    }

    /// The right-click menu's entry: its confirmation (the files are there: `files` > 0).
    pub fn confirm(&mut self, id: u64, ticket: u64, name: String, files: usize, back: WayBack) {
        self.put(Open {
            id,
            ticket,
            name,
            folder: PathBuf::new(),
            kind: Kind::Confirm { files, back },
        });
    }

    /// A box now, or after the one that is open.
    fn put(&mut self, open: Open) {
        if self.open.is_none() {
            self.open = Some(open);
        } else {
            self.later.push(open);
        }
    }

    /// What a delete came to, said: the files were gone, or a file could not be deleted.
    pub fn result(&mut self, id: u64, name: String, folder: PathBuf, d: &Deleted) {
        let kind = match d {
            Deleted::Done => return,
            Deleted::Gone => Kind::Gone,
            Deleted::Locked(p, n) => Kind::Locked(p.clone(), *n),
            Deleted::Failed(p, e, n) => Kind::Failed(p.clone(), e.clone(), *n),
        };
        self.put(Open {
            id,
            ticket: 0,
            name,
            folder,
            kind,
        });
    }

    /// Draw the open box; what it was answered with, once it is.
    pub fn show(&mut self, ctx: &egui::Context) -> Option<Answer> {
        use crate::dialogs::{Outcome, ask};
        use crate::winui::ButtonKind::{Default, Normal};
        let open = self.open.as_ref()?;
        let file_of = |p: &Path| {
            p.file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
        };
        let folder_and_ok = |id: &str, title: &str, text: &str, path: &Path| match ask(
            ctx,
            id,
            title,
            text,
            &[("Open folder", Normal), ("OK", Default)],
            1,
        ) {
            Outcome::Done(0) => Some(Answer::OpenFolder(path.to_path_buf())),
            Outcome::Done(_) => Some(Answer::Closed),
            _ => None,
        };
        let answer = match &open.kind {
            Kind::Defender { files, back } | Kind::Confirm { files, back } => {
                let (id, title, text) = if matches!(open.kind, Kind::Defender { .. }) {
                    (
                        "flagged-offer",
                        crate::i18n::mark("Microsoft Defender"),
                        defender_text(&open.name, *files, *back),
                    )
                } else {
                    (
                        "flagged-confirm",
                        // i18n: window title: the box that asks to delete the file Microsoft Defender flagged
                        crate::i18n::mark("Delete flagged file"),
                        confirm_text(&open.name, *files, *back),
                    )
                };
                let delete = delete_label(*files);
                // i18n: button: leave the flagged file where it is; the safe answer, Enter and Escape choose it
                let keep = crate::i18n::t("Keep");
                let buttons = [(delete.as_str(), Normal), (keep, Default)];
                match ask(ctx, id, title, &text, &buttons, KEEP) {
                    Outcome::Done(i) => Some(match choice(false, false, false, Some(i)) {
                        Some(Choice::Delete) => Answer::Delete {
                            id: open.id,
                            ticket: open.ticket,
                        },
                        _ => Answer::Closed,
                    }),
                    _ => None,
                }
            }
            Kind::Folder { gallery } => {
                let mut text = format!(
                    "{}: {}",
                    crate::i18n::isolate(&open.name),
                    Scan::Attention.text()
                );
                if *gallery {
                    // i18n: about a downloaded image gallery (gallery-dl) Microsoft Defender flagged: its folder can hold other files, so PlexAI deletes none of them
                    let why = crate::i18n::t(
                        "PlexAI can't tell this gallery's pictures from other files in its folder, so it doesn't delete them. Open the folder to delete them yourself.",
                    );
                    text = format!("{text}\n\n{why}");
                }
                folder_and_ok(
                    "flagged-folder",
                    crate::i18n::mark("Microsoft Defender"),
                    &text,
                    &open.folder,
                )
            }
            Kind::Locked(path, n) => folder_and_ok(
                "flagged-locked",
                crate::i18n::mark("Delete flagged file"),
                &locked_text(&file_of(path), *n),
                path,
            ),
            Kind::Failed(path, error, n) => folder_and_ok(
                "flagged-failed",
                crate::i18n::mark("Delete flagged file"),
                &failed_text(&file_of(path), error, *n),
                path,
            ),
            Kind::Gone => match ask(
                ctx,
                "flagged-gone",
                crate::i18n::mark("Delete flagged file"),
                &gone_text(&open.name),
                &[("OK", Default)],
                0,
            ) {
                Outcome::Done(_) => Some(Answer::Closed),
                _ => None,
            },
        };
        if answer.is_some() {
            self.open = None;
            ctx.request_repaint();
        }
        answer
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Category, Status};
    use crate::scan::Status as Scan;

    fn flagged_item(dir: &std::path::Path, name: &str) -> Item {
        let url = url::Url::parse("https://example.org/a.bin").unwrap();
        let dest = dir.join(name);
        std::fs::write(&dest, b"neutral demo bytes").unwrap();
        let mut it = Item::new(1, url, dest, Category::General);
        it.status = Status::Complete;
        it.scan = Some(Scan::Attention);
        it
    }

    fn torrent_spec(folder: &std::path::Path) -> crate::torrents::TorrentSpec {
        serde_json::from_value(serde_json::json!({
            "hash": "0123456789abcdef0123456789abcdef01234567",
            "files": null,
            "folder": folder,
        }))
        .unwrap()
    }

    /// 1: only a finished download with Microsoft Defender's alert gets the offer.
    #[test]
    fn only_an_alert_on_a_finished_download_gets_the_offer() {
        let dir = tempfile::tempdir().unwrap();
        let mut it = flagged_item(dir.path(), "a.bin");
        assert_eq!(
            offer(&it),
            Offer::Delete {
                files: 1,
                back: WayBack::Redownload
            }
        );
        for scan in [
            Some(Scan::NoThreat),
            Some(Scan::Failed),
            Some(Scan::Scanning),
            Some(Scan::Queued),
            Some(Scan::Asking),
            None,
        ] {
            it.scan = scan;
            assert_eq!(offer(&it), Offer::None, "{scan:?}");
        }
        it.scan = Some(Scan::Attention);
        for status in [
            Status::Queued,
            Status::Downloading,
            Status::Stopped,
            Status::Error,
        ] {
            it.status = status;
            assert_eq!(offer(&it), Offer::None, "{status:?}");
        }
        it.status = Status::Complete;
        it.file_deleted = true;
        assert_eq!(offer(&it), Offer::None, "already deleted");
    }

    #[test]
    fn a_running_download_gets_no_offer() {
        let dir = tempfile::tempdir().unwrap();
        let it = flagged_item(dir.path(), "a.bin");
        assert!(applies(&it, false));
        assert!(!applies(&it, true), "while it runs (a Redownload)");
    }

    /// 1: a gallery's folder may hold other files; a torrent and a video say how to get them back.
    #[test]
    fn the_way_back_depends_on_the_kind_of_download() {
        let dir = tempfile::tempdir().unwrap();
        let mut gallery = flagged_item(dir.path(), "g.bin");
        gallery.gallery = Some(crate::model::GallerySpec::default());
        assert_eq!(offer(&gallery), Offer::FolderOnly);

        let mut video = flagged_item(dir.path(), "v.mp4");
        video.video = Some(crate::model::VideoSpec {
            selector: "18".into(),
            subs: Default::default(),
        });
        assert_eq!(
            offer(&video),
            Offer::Delete {
                files: 1,
                back: WayBack::Video
            }
        );

        let mut one = flagged_item(dir.path(), "t.iso");
        one.torrent = Some(torrent_spec(dir.path()));
        assert_eq!(
            offer(&one),
            Offer::Delete {
                files: 1,
                back: WayBack::Torrent
            }
        );
    }

    /// 2: Enter, Escape and the window's close answer Keep, even when Delete file was the one
    /// clicked in that same pass (Enter on a focused button clicks it); only the Delete button
    /// itself answers Delete.
    #[test]
    fn keep_is_the_default_answer() {
        assert_eq!(choice(true, false, false, None), Some(Choice::Keep));
        assert_eq!(choice(false, true, false, None), Some(Choice::Keep));
        assert_eq!(choice(false, false, true, None), Some(Choice::Keep));
        assert_eq!(choice(true, false, false, Some(0)), Some(Choice::Keep));
        assert_eq!(choice(false, true, false, Some(0)), Some(Choice::Keep));
        assert_eq!(choice(false, false, true, Some(0)), Some(Choice::Keep));
        assert_eq!(choice(false, false, false, Some(1)), Some(Choice::Keep));
        assert_eq!(choice(false, false, false, None), None);
        assert_eq!(choice(false, false, false, Some(0)), Some(Choice::Delete));
    }

    /// 3: the row stays and says Deleted; the offer is gone and the file can't be moved.
    #[test]
    fn a_deleted_file_leaves_its_row_saying_deleted() {
        let dir = tempfile::tempdir().unwrap();
        let mut it = flagged_item(dir.path(), "a.bin");
        let files = own_files(&it).unwrap();
        let d = delete_files(&files);
        assert_eq!(d, Deleted::Done);
        after_delete(&mut it, &d);
        assert!(it.file_deleted);
        assert_eq!(it.scan, None);
        assert_eq!(it.status, Status::Complete);
        assert_eq!(it.status_text(), "Deleted");
        assert_eq!(offer(&it), Offer::None);
        assert!(!it.dest.exists());
        assert!(
            it.log
                .last()
                .is_some_and(|(_, t)| t.contains("Deleted permanently"))
        );
    }

    /// 4: nothing there to delete: said, and the row says Deleted too.
    #[test]
    fn a_file_already_gone_is_gone_not_failed() {
        let dir = tempfile::tempdir().unwrap();
        let mut it = flagged_item(dir.path(), "a.bin");
        std::fs::remove_file(&it.dest).unwrap();
        assert_eq!(
            offer(&it),
            Offer::Delete {
                files: 0,
                back: WayBack::Redownload
            }
        );
        let d = delete_files(&[it.dest.clone()]);
        assert_eq!(d, Deleted::Gone);
        after_delete(&mut it, &d);
        assert!(it.file_deleted);
        assert_eq!(it.status_text(), "Deleted");
        assert!(
            it.log
                .last()
                .is_some_and(|(_, t)| t.contains("no longer in its folder"))
        );
    }

    /// 4: a file another program holds open (no delete sharing) is not deleted, and the row stays
    /// as it was.
    #[cfg(windows)]
    #[test]
    fn a_locked_file_is_said_and_the_row_is_unchanged() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = tempfile::tempdir().unwrap();
        let mut it = flagged_item(dir.path(), "a.bin");
        let _held = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(1) // FILE_SHARE_READ: nobody may delete it meanwhile
            .open(&it.dest)
            .unwrap();
        let d = delete_files(&[it.dest.clone()]);
        assert_eq!(d, Deleted::Locked(it.dest.clone(), 0));
        after_delete(&mut it, &d);
        assert!(it.dest.exists());
        assert!(!it.file_deleted);
        assert_eq!(it.scan, Some(Scan::Attention));
        assert_eq!(it.status_text(), "Defender alert");
        assert!(matches!(offer(&it), Offer::Delete { files: 1, .. }));
    }

    /// 4: several files, one locked: the others go, the locked one stays, the row stays, and the
    /// next count is what is left.
    #[cfg(windows)]
    #[test]
    fn with_one_file_locked_the_others_go() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("pack");
        std::fs::create_dir(&folder).unwrap();
        for n in ["a.bin", "b.bin", "c.bin"] {
            std::fs::write(folder.join(n), b"x").unwrap();
        }
        let _held = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(folder.join("b.bin"))
            .unwrap();
        let paths: Vec<PathBuf> = ["a.bin", "b.bin", "c.bin"]
            .iter()
            .map(|n| folder.join(n))
            .collect();
        let d = delete_files(&paths);
        assert_eq!(d, Deleted::Locked(folder.join("b.bin"), 2));
        assert_eq!(
            locked_text("b.bin", 2),
            format!(
                "{}\n\n2 other files were already deleted.",
                locked_sentence("b.bin")
            )
        );
        assert!(locked_text("b.bin", 1).ends_with("1 other file was already deleted."));
        assert_eq!(locked_text("b.bin", 0), locked_sentence("b.bin"));
        assert!(!failed_text("b.bin", "boom", 0).contains("already deleted"));
        assert!(failed_text("b.bin", "boom", 3).ends_with("3 other files were already deleted."));
        assert!(!folder.join("a.bin").exists());
        assert!(folder.join("b.bin").exists());
        assert!(!folder.join("c.bin").exists());
    }

    /// 5: a folder with the download's file and an unrelated one: only the download's file goes.
    #[test]
    fn only_the_downloads_own_file_is_deleted() {
        let dir = tempfile::tempdir().unwrap();
        let mut it = flagged_item(dir.path(), "flagged.bin");
        let other = dir.path().join("keep-me.txt");
        std::fs::write(&other, b"not part of the download").unwrap();
        let sub = dir.path().join("sub");
        std::fs::create_dir(&sub).unwrap();
        std::fs::write(sub.join("inner.txt"), b"x").unwrap();
        let d = delete_files(&own_files(&it).unwrap());
        after_delete(&mut it, &d);
        assert!(!it.dest.exists());
        assert!(other.exists(), "the unrelated file stays");
        assert!(sub.join("inner.txt").exists(), "so does the sub-folder's");
        assert!(dir.path().exists());
    }

    /// 5: a download whose `dest` is a folder (nothing says which files are its own) is never
    /// emptied.
    #[test]
    fn a_folder_is_never_deleted_whole() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("pack");
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(folder.join("a.bin"), b"x").unwrap();
        let url = url::Url::parse("https://example.org/pack").unwrap();
        let mut it = Item::new(1, url, folder.clone(), Category::General);
        it.status = Status::Complete;
        it.scan = Some(Scan::Attention);
        assert_eq!(own_files(&it), None);
        assert_eq!(offer(&it), Offer::FolderOnly);
        assert!(folder.join("a.bin").exists());
        // Not even asked to: the file API takes files only.
        assert!(matches!(
            delete_files(std::slice::from_ref(&folder)),
            Deleted::Failed(..) | Deleted::Locked(..)
        ));
        assert!(folder.join("a.bin").exists());
    }

    /// A torrent's own files, read from its .torrent, in its own folder: nothing else there goes.
    #[test]
    fn a_torrents_own_files_are_the_ones_its_metadata_lists() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("pack");
        std::fs::create_dir_all(folder.join("sub")).unwrap();
        let outside = dir.path().join("outside.txt");
        std::fs::write(&outside, b"not the torrent's").unwrap();
        for n in ["a.bin", "sub/b.bin", "stray.txt"] {
            std::fs::write(folder.join(n), b"x").unwrap();
        }
        let url = url::Url::parse("magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567")
            .unwrap();
        let mut it = Item::new(1, url, folder.clone(), Category::General);
        it.status = Status::Complete;
        it.scan = Some(Scan::Attention);
        it.torrent = Some(torrent_spec(&folder));
        let listing = vec![
            mdm_torrent::FileEntry {
                path: "a.bin".into(),
                size: 1,
                padding: false,
            },
            mdm_torrent::FileEntry {
                path: "sub/b.bin".into(),
                size: 1,
                padding: false,
            },
            mdm_torrent::FileEntry {
                path: "missing.bin".into(),
                size: 1,
                padding: false,
            },
            mdm_torrent::FileEntry {
                path: "../outside.txt".into(),
                size: 1,
                padding: false,
            },
            mdm_torrent::FileEntry {
                path: ".pad".into(),
                size: 1,
                padding: true,
            },
        ];
        let files = own_files_listed(&it, Some(listing.clone())).unwrap();
        assert_eq!(
            files,
            vec![folder.join("a.bin"), folder.join("sub").join("b.bin")]
        );
        // Without the .torrent nothing says which files are its own.
        assert_eq!(own_files_listed(&it, None), None);
        let d = delete_files(&files);
        assert_eq!(d, Deleted::Done);
        tidy_folders(&it.dest, &files);
        assert!(folder.join("stray.txt").exists());
        assert!(outside.exists(), "a listed ../ path is not followed");
        assert!(
            !folder.join("sub").exists(),
            "its own empty sub-folder goes"
        );
        assert!(folder.exists(), "the folder holding a stray file stays");
    }

    fn listed(path: &str, padding: bool) -> mdm_torrent::FileEntry {
        mdm_torrent::FileEntry {
            path: path.into(),
            size: 1,
            padding,
        }
    }

    fn torrent_item(folder: &std::path::Path) -> Item {
        let url = url::Url::parse("magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567")
            .unwrap();
        let mut it = Item::new(1, url, folder.to_path_buf(), Category::General);
        it.status = Status::Complete;
        it.scan = Some(Scan::Attention);
        it.torrent = Some(torrent_spec(folder));
        it
    }

    /// SF-1: only the files the user chose to download are the download's own (as `dest_for`
    /// counts them: indexes into the whole list, padding included).
    #[test]
    fn a_partial_selection_leaves_the_unselected_files_alone() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("pack");
        std::fs::create_dir(&folder).unwrap();
        for n in ["a.bin", "b.bin", "c.bin"] {
            std::fs::write(folder.join(n), b"x").unwrap();
        }
        let mut it = torrent_item(&folder);
        // Index 1 is padding: "c.bin" is index 3, "b.bin" index 2.
        let listing = vec![
            listed("a.bin", false),
            listed(".pad", true),
            listed("b.bin", false),
            listed("c.bin", false),
        ];
        it.torrent.as_mut().unwrap().files = Some(vec![0, 3]);
        let files = own_files_listed(&it, Some(listing.clone())).unwrap();
        assert_eq!(files, vec![folder.join("a.bin"), folder.join("c.bin")]);
        let d = delete_files(&files);
        assert_eq!(d, Deleted::Done);
        assert!(folder.join("b.bin").exists(), "the unselected file stays");
        // None chosen specially: all of them.
        it.torrent.as_mut().unwrap().files = None;
        let all = own_files_listed(&it, Some(listing)).unwrap();
        assert_eq!(all, vec![folder.join("b.bin")], "only what exists");
    }

    /// Edge: listed files that exist but are all refused (outside the folder) are not "gone":
    /// the row is not Deleted, the folder is only shown.
    #[test]
    fn listed_files_that_are_all_refused_are_not_gone() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("pack");
        std::fs::create_dir(&folder).unwrap();
        let outside = dir.path().join("outside.txt");
        std::fs::write(&outside, b"not the torrent's").unwrap();
        let it = torrent_item(&folder);
        let refused = vec![listed("../outside.txt", false)];
        assert_eq!(own_files_listed(&it, Some(refused)), None);
        // Listed but not there at all: nothing to delete, which is Gone.
        let missing = vec![listed("a.bin", false)];
        assert_eq!(own_files_listed(&it, Some(missing)), Some(Vec::new()));
        assert!(outside.exists());
    }

    /// 3: serde keeps the state; a list saved before it loads as false.
    #[test]
    fn the_deleted_state_is_saved_with_the_row() {
        let dir = tempfile::tempdir().unwrap();
        let mut it = flagged_item(dir.path(), "a.bin");
        let old = serde_json::to_value(&it).unwrap();
        assert!(old.get("file_deleted").is_none(), "false is not written");
        it.file_deleted = true;
        let json = serde_json::to_string(&it).unwrap();
        let back: Item = serde_json::from_str(&json).unwrap();
        assert!(back.file_deleted);
        let back: Item = serde_json::from_value(old).unwrap();
        assert!(!back.file_deleted);
    }

    /// 3: Redownload and a new finish clear it.
    #[test]
    fn fetching_the_download_again_clears_the_deleted_state() {
        let dir = tempfile::tempdir().unwrap();
        let mut it = flagged_item(dir.path(), "a.bin");
        it.file_deleted = true;
        forget_deleted(&mut it);
        assert!(!it.file_deleted);
    }
}
