//! MediaFire (PlexAI). A share link (`www.mediafire.com/file/<key>/<name>/file`) is a web page
//! with a download button, not the file: the file's own address is on that page, in one of
//! three forms (tried in this order, as PlexAI's native resolver did):
//! 1. the button's `data-scrambled-url="<base64>"`, the address in Base64;
//! 2. a plain `https://download<n>.mediafire.com/…` address anywhere on the page;
//! 3. the `href` of the element whose id is `downloadButton`, `download-url` or
//!    `direct-download`.
//!
//! Only an https address on one of MediaFire's own hosts is followed: a page that names any
//! other host is "nothing known", and the download stops with "got a web page" instead of
//! saving MediaFire's page as the file.

use base64::Engine as _;
use url::Url;

use super::PageSays;

/// One of MediaFire's hosts: `mediafire.com` or a name under it (`download1234.mediafire.com`).
/// A suffix match on whole labels only: `notmediafire.com` and `mediafire.com.example` aren't.
pub(crate) fn is_mediafire_host(url: &Url) -> bool {
    let Some(host) = url.host_str() else {
        return false;
    };
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    host == "mediafire.com" || host.ends_with(".mediafire.com")
}

/// A MediaFire page for one file (its share link), whose answer must lead to the file.
pub(crate) fn is_file_page(url: &Url) -> bool {
    if !matches!(url.scheme(), "http" | "https") || !is_mediafire_host(url) {
        return false;
    }
    let host = url.host_str().unwrap_or_default().to_ascii_lowercase();
    if host != "mediafire.com" && host != "www.mediafire.com" {
        return false;
    }
    let mut parts = url.path_segments().into_iter().flatten();
    matches!(
        parts.next(),
        Some("file" | "file_premium" | "download" | "view")
    ) && parts.next().is_some_and(|key| !key.is_empty())
}

/// What MediaFire's file page `page`, answered 200 at `at`, says: the file's address, or nothing.
pub(crate) fn read_page(at: &Url, page: &str) -> PageSays {
    if !is_file_page(at) {
        return PageSays::Nothing;
    }
    scrambled(page)
        .or_else(|| plain_download(page))
        .or_else(|| button_href(page))
        .and_then(|s| Url::parse(&s).ok())
        .filter(|u| u.scheme() == "https" && is_mediafire_host(u))
        .map_or(PageSays::Nothing, PageSays::Next)
}

/// Both are MediaFire's hosts on the same port: the page's cookies go to its file host.
pub(crate) fn same_party(a: &Url, b: &Url) -> bool {
    is_mediafire_host(a)
        && is_mediafire_host(b)
        && a.port_or_known_default() == b.port_or_known_default()
}

/// The value of the first `name="…"` (or `name='…'`) attribute in `page`.
fn attribute<'a>(page: &'a str, name: &str) -> Option<&'a str> {
    let lower = page.to_ascii_lowercase();
    let mut from = 0;
    while let Some(i) = lower[from..].find(name) {
        let at = from + i + name.len();
        let rest = &page[at..];
        let rest = rest.trim_start();
        if let Some(rest) = rest.strip_prefix('=') {
            let rest = rest.trim_start();
            let quote = rest.chars().next()?;
            if quote == '"' || quote == '\'' {
                let body = &rest[1..];
                if let Some(end) = body.find(quote) {
                    return Some(&body[..end]);
                }
            }
        }
        from = at;
    }
    None
}

fn scrambled(page: &str) -> Option<String> {
    let value = attribute(page, "data-scrambled-url")?.trim();
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(value)
        .ok()?;
    let text = String::from_utf8(bytes).ok()?;
    let text = text.trim();
    text.to_ascii_lowercase()
        .starts_with("https://")
        .then(|| text.to_owned())
}

fn plain_download(page: &str) -> Option<String> {
    let lower = page.to_ascii_lowercase();
    let mut from = 0;
    while let Some(i) = lower[from..].find("https://download") {
        let start = from + i;
        let end = page[start..]
            .find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '<' | '>'))
            .map_or(page.len(), |n| start + n);
        let candidate = decode_entities(&page[start..end]);
        if Url::parse(&candidate).is_ok_and(|u| is_mediafire_host(&u)) {
            return Some(candidate);
        }
        from = start + "https://download".len();
    }
    None
}

/// The `href` of the tag whose id is one of MediaFire's download button ids.
fn button_href(page: &str) -> Option<String> {
    let lower = page.to_ascii_lowercase();
    for id in ["downloadbutton", "download-url", "direct-download"] {
        for quote in ['"', '\''] {
            let needle = format!("id={quote}{id}{quote}");
            let Some(at) = lower.find(&needle) else {
                continue;
            };
            let open = lower[..at].rfind('<')?;
            let close = lower[at..].find('>').map_or(page.len(), |n| at + n);
            if let Some(href) = attribute(&page[open..close], "href") {
                return Some(decode_entities(href));
            }
        }
    }
    None
}

fn decode_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&#38;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(s: &str) -> Url {
        Url::parse(s).unwrap()
    }

    const PAGE: &str = "https://www.mediafire.com/file/abc123xyz/setup.zip/file";

    #[test]
    fn share_links_are_file_pages_and_others_are_not() {
        for link in [
            PAGE,
            "https://mediafire.com/file/abc123xyz",
            "http://www.mediafire.com/file_premium/abc123xyz/a.rar/file",
            "https://www.mediafire.com/download/abc123xyz",
        ] {
            assert!(is_file_page(&url(link)), "{link}");
        }
        for link in [
            "https://www.mediafire.com/",
            "https://www.mediafire.com/file/",
            "https://www.mediafire.com/folder/abc123xyz",
            "https://download1234.mediafire.com/x/abc/setup.zip",
            "https://mediafire.com.example/file/abc123xyz",
            "https://notmediafire.com/file/abc123xyz",
        ] {
            assert!(!is_file_page(&url(link)), "{link}");
        }
    }

    #[test]
    fn the_scrambled_address_is_read_first() {
        let direct = "https://download2381.mediafire.com/k3y/abc123xyz/setup.zip";
        let b64 = base64::engine::general_purpose::STANDARD.encode(direct);
        let page = format!(
            r#"<a class="input popsok" aria-label="Download file" href="https://www.mediafire.com/other" id="downloadButton" data-scrambled-url="{b64}">Download</a>"#
        );
        assert_eq!(read_page(&url(PAGE), &page), PageSays::Next(url(direct)));
    }

    #[test]
    fn a_plain_download_address_is_found_and_unescaped() {
        let page = r#"<script>var x = "https://download99.mediafire.com/a/b/c.zip?x=1&amp;y=2";</script>"#;
        assert_eq!(
            read_page(&url(PAGE), page),
            PageSays::Next(url("https://download99.mediafire.com/a/b/c.zip?x=1&y=2"))
        );
    }

    #[test]
    fn the_button_href_is_the_last_resort() {
        let page = r#"<a href='https://download7.mediafire.com/q/r/s.7z' class=x id='downloadButton'>"#;
        assert_eq!(
            read_page(&url(PAGE), page),
            PageSays::Next(url("https://download7.mediafire.com/q/r/s.7z"))
        );
    }

    /// A page that points anywhere but MediaFire, or over plain http, is not followed.
    #[test]
    fn other_hosts_and_plain_http_are_not_followed() {
        let evil = base64::engine::general_purpose::STANDARD.encode("https://evil.example/x.exe");
        let page = format!(r#"<a id="downloadButton" data-scrambled-url="{evil}" href="http://download1.mediafire.com/a">"#);
        assert_eq!(read_page(&url(PAGE), &page), PageSays::Nothing);
        let page = r#"<a id="downloadButton" href="https://download1.mediafire.com.evil.example/a">"#;
        assert_eq!(read_page(&url(PAGE), page), PageSays::Nothing);
    }

    #[test]
    fn pages_off_mediafire_are_left_alone() {
        let page = r#"https://download1.mediafire.com/a/b/c.zip"#;
        assert_eq!(
            read_page(&url("https://example.com/file/abc"), page),
            PageSays::Nothing
        );
    }

    #[test]
    fn its_hosts_are_one_party() {
        assert!(same_party(&url(PAGE), &url("https://download1.mediafire.com/a")));
        assert!(!same_party(&url(PAGE), &url("https://example.com/a")));
    }
}
