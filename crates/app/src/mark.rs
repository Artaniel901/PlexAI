//! The "downloaded from the internet" mark browsers put on their downloads: Windows'
//! Mark-of-the-Web (`win32`), macOS' quarantine and Linux's origin attribute (`unix`). SmartScreen
//! and Office's Protected View check a file by this mark, so a file without one opens as if it
//! were made on this computer.

use std::path::Path;

use url::Url;

/// What the mark names as the file's origin, or None when the file didn't come from the network (a
/// magnet link, a local path): the address itself for the web, and the host alone for FTP, whose
/// address may carry a login that must never reach the file.
pub(crate) fn origin(url: &Url) -> Option<String> {
    match url.scheme() {
        // As it was asked, but for any login in it: a site's `https://alice:hunter2@host/…` is
        // no more part of the mark than an FTP address's.
        "http" | "https" => {
            let mut clean = url.clone();
            let _ = clean.set_username("");
            let _ = clean.set_password(None);
            Some(clean.to_string())
        }
        // `ftp://user:password@host/...` and its secure forms (engine's `ftp.rs`): host alone.
        "ftp" | "ftps" | "ftpes" => url.host_str().map(str::to_owned),
        _ => None,
    }
}

/// The page the file came from, for the mark: a web address without any login in it, as
/// `origin` has it (a referer `https://alice:hunter2@host/…` is no more part of the mark than the
/// file's own address). None for what isn't a web address.
fn referrer_of(referrer: &str) -> Option<String> {
    let mut page = Url::parse(referrer).ok()?;
    if !matches!(page.scheme(), "http" | "https") {
        return None;
    }
    let _ = page.set_username("");
    let _ = page.set_password(None);
    Some(page.to_string())
}

/// Marks that could not be written, by the file's final path: the reason, until the download
/// that owns the file takes it (`take_failure`) to tell the user. A few at most.
static UNMARKED: std::sync::Mutex<Vec<(String, String)>> = std::sync::Mutex::new(Vec::new());

/// The path a part file (`<file>.mdm.part`, which is what the engine marks) ends up as.
fn final_key(path: &Path) -> String {
    let path = path.to_string_lossy();
    path.strip_suffix(".mdm.part").unwrap_or(&path).to_owned()
}

/// Marks `path` as downloaded from the internet. A FAT drive has no alternate data streams, a
/// network share may refuse them, and a file left without a mark opens without the system's
/// warning: the failure is returned, logged, and kept for `take_failure` so the download's own
/// log and window say so.
pub(crate) fn path(path: &Path, origin: &str, referrer: Option<&str>) -> std::io::Result<()> {
    let key = final_key(path);
    let mut failures = UNMARKED.lock().unwrap_or_else(|e| e.into_inner());
    failures.retain(|(k, _)| *k != key);
    let marked = write(path, origin, referrer);
    if let Err(e) = &marked {
        tracing::warn!(
            "{}: not marked as downloaded from the internet: {e}",
            path.display()
        );
        if failures.len() >= 64 {
            failures.remove(0);
        }
        failures.push((key, e.to_string()));
    }
    marked
}

/// Why the file that is, or was a part file of, `file` could not be marked, once: for the
/// download that finished into `file` to tell the user.
pub(crate) fn take_failure(file: &Path) -> Option<String> {
    let key = final_key(file);
    let mut failures = UNMARKED.lock().unwrap_or_else(|e| e.into_inner());
    let at = failures.iter().position(|(k, _)| *k == key)?;
    Some(failures.remove(at).1)
}

/// The mark itself: `Err` when the file system wouldn't take it, so the caller can log it instead
/// of leaving the file looking home-made.
fn write(path: &Path, origin: &str, referrer: Option<&str>) -> std::io::Result<()> {
    // The one place both systems' marks are made from: no login goes to either (win32's
    // ReferrerUrl, unix's user.xdg.referrer.url).
    let referrer = referrer.and_then(referrer_of);
    let referrer = referrer.as_deref();
    #[cfg(windows)]
    {
        crate::win32::mark_downloaded(path, origin, referrer)
    }
    #[cfg(unix)]
    {
        crate::unix::mark_downloaded(path, origin, referrer)
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = (path, origin, referrer);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{origin, path, referrer_of, take_failure, write};

    fn url(s: &str) -> url::Url {
        url::Url::parse(s).unwrap()
    }

    /// F-04: an FTP file is marked by its host alone, never by an address that carries its login.
    #[test]
    fn an_ftp_file_is_marked_by_its_host_alone() {
        for scheme in ["ftp", "ftps", "ftpes"] {
            let at = url(&format!("{scheme}://alice:hunter2@files.example.com:2121/pub/a.exe"));
            assert_eq!(origin(&at).as_deref(), Some("files.example.com"), "{scheme}");
        }
    }

    #[test]
    fn a_web_address_is_marked_as_it_was() {
        let at = url("https://example.com/pub/a.iso?token=1");
        assert_eq!(
            origin(&at).as_deref(),
            Some("https://example.com/pub/a.iso?token=1")
        );
    }

    /// The web's login is no more part of the mark than FTP's: a site that needs one is asked
    /// with it in the address.
    #[test]
    fn a_web_address_is_marked_without_its_login() {
        for scheme in ["http", "https"] {
            let at = url(&format!("{scheme}://alice:hunter2@example.com/pub/a.iso?token=1"));
            let marked = origin(&at).expect("a web address is marked");
            assert_eq!(marked, format!("{scheme}://example.com/pub/a.iso?token=1"));
            assert!(!marked.contains("alice") && !marked.contains("hunter2"), "{marked}");
        }
    }

    #[test]
    fn a_file_not_from_the_network_has_no_origin() {
        assert_eq!(origin(&url("magnet:?xt=urn:btih:0123456789abcdef")), None);
        assert_eq!(origin(&url("file:///C:/a.exe")), None);
        assert_eq!(origin(&url("about:internet")), None);
    }

    /// F-05: a mark the file system won't take is an error the caller can log, not a silent skip.
    #[test]
    fn a_mark_that_cannot_be_written_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("no-such-folder").join("gone.bin");
        let err = write(&missing, "files.example.com", None).expect_err("no folder to write in");
        // The system's own reason (a path that isn't there), not one of ours.
        assert_eq!(err.kind(), std::io::ErrorKind::NotFound, "{err}");
    }

    /// F-04 at the seam the engine uses: the download hook marks an FTP file it starts writing.
    #[cfg(windows)]
    #[test]
    fn the_download_hook_marks_an_ftp_file() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.exe.part");
        std::fs::write(&file, b"MZ").unwrap();
        let at = url("ftps://alice:hunter2@files.example.com/a.exe");
        (crate::app::mark_hook(&at, None).0)(&file);

        let mut ads = file.as_os_str().to_owned();
        ads.push(":Zone.Identifier");
        let text = std::fs::read_to_string(ads).expect("the hook marks it as it is created");
        assert_eq!(text, "[ZoneTransfer]\r\nZoneId=3\r\nHostUrl=files.example.com\r\n");
    }

    /// F-04 and F-05 together: the mark reaches the file and carries the host, not the password.
    #[cfg(windows)]
    #[test]
    fn the_mark_carries_the_host_and_no_password() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.exe");
        std::fs::write(&file, b"MZ").unwrap();
        let at = url("ftp://alice:hunter2@files.example.com/a.exe");
        path(&file, &origin(&at).unwrap(), None).unwrap();

        let mut ads = file.as_os_str().to_owned();
        ads.push(":Zone.Identifier");
        let text = std::fs::read_to_string(ads).expect("the mark is on the file");
        assert_eq!(
            text,
            "[ZoneTransfer]\r\nZoneId=3\r\nHostUrl=files.example.com\r\n"
        );
        assert!(!text.contains("hunter2"), "no password in the mark");
    }

    /// MARK-02: the page the file came from is marked without its login too, as its address is.
    #[cfg(windows)]
    #[test]
    fn the_mark_carries_the_referrer_without_its_login() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.exe");
        std::fs::write(&file, b"MZ").unwrap();
        path(
            &file,
            "https://files.example.com/a.exe",
            Some("https://alice:hunter2@pages.example.com/get?id=1"),
        )
        .unwrap();

        let mut ads = file.as_os_str().to_owned();
        ads.push(":Zone.Identifier");
        let text = std::fs::read_to_string(ads).expect("the mark is on the file");
        assert!(
            text.contains("ReferrerUrl=https://pages.example.com/get?id=1\r\n"),
            "{text}"
        );
        assert!(!text.contains("alice") && !text.contains("hunter2"), "{text}");
    }

    /// MARK-02 at the seam both systems' marks come from (win32's ReferrerUrl, unix's
    /// user.xdg.referrer.url): no login, and nothing but a web page.
    #[test]
    fn a_referrer_loses_its_login_and_only_a_web_page_is_one() {
        for scheme in ["http", "https"] {
            let kept = referrer_of(&format!("{scheme}://alice:hunter2@pages.example.com/get?id=1#top"));
            assert_eq!(
                kept.as_deref(),
                Some(format!("{scheme}://pages.example.com/get?id=1#top").as_str())
            );
        }
        assert_eq!(
            referrer_of("https://alice@pages.example.com/").as_deref(),
            Some("https://pages.example.com/")
        );
        assert_eq!(referrer_of("ftp://alice:hunter2@host/").as_deref(), None);
        assert_eq!(referrer_of("not an address"), None);
    }

    /// MOTW-01: a mark the file system won't take is told to the download, not swallowed: the
    /// part file's failure is found by the finished file's name, once.
    #[test]
    fn a_mark_that_could_not_be_written_is_kept_for_its_download() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("no-such-folder").join("a.zip");
        let part = dir.path().join("no-such-folder").join("a.zip.mdm.part");
        assert!(path(&part, "https://files.example.com/a.zip", None).is_err());
        let why = take_failure(&file).expect("the failed mark is kept for its download");
        assert!(!why.is_empty());
        assert_eq!(take_failure(&file), None, "told once");
    }
}
