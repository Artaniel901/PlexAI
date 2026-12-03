// PlexAI's download button over videos (a content script, in every page and
// frame). Our own design: a small pill at the video's edge that appears while the pointer is
// over the video (or it has the keyboard's focus) and fades when the pointer rests or leaves.
// Clicking it opens the app's Download video window for this page (an embedded player's own
// address, which yt-dlp understands), with the video's own address when it has a plain one. It can be dragged along the video's edge, and stays where
// it was put on that site. Its menu hides it on this video, keeps it off the site (the app's
// Options → General → Download panels lists those sites), or opens those settings. The app
// decides where it may show at all (the native host: integration on, this browser captured,
// the button on, the site not excluded).
(() => {
  // One button per page: a copy cut off from the extension (after an update) gives way to the
  // new one.
  const prev = globalThis.__mdmVideoButton;
  if (prev && typeof prev === "object" && prev.alive()) return;
  if (prev && typeof prev.teardown === "function") prev.teardown();
  const ext = globalThis.browser ?? globalThis.chrome;

  // A video worth a button: big enough to be content, not a short muted looping clip (an
  // animated picture or a background). A sound player (<audio> with controls) gets one too.
  const MIN_W = 200;
  const MIN_H = 112;
  const MIN_AUDIO_H = 24;
  const CLIP_S = 15;
  // Shown this long after the pointer last moved over the video, kept while it is on the button.
  const IDLE_MS = 2600;
  const INSET = 10;
  const DRAG_PX = 4;
  // Our app icon (extension/icons/icon-48.png, as data: no extension file is exposed to pages).
  const LOGO = "data:image/png;base64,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";

  const t = (key, ...subs) => ext.i18n.getMessage(key, subs) || FALLBACK[key] || key;
  const FALLBACK = {
    video_download: "Download video",
    video_more: "More options",
    video_hide_here: "Hide on this video",
    video_settings: "Button settings...",
    video_sent: "Sent to PlexAI",
    video_failed: "PlexAI isn't installed or didn't start",
    video_off: "The download button is off on this site",
    video_drm: "Protected video: it can't be saved",
    video_unnamed: "Can't tell which video this is: open its own page and try there",
    video_drag: "Drag to move it along the video's edge",
  };
  // To the background. After the extension was updated or removed, this page's copy of the script
  // is cut off from it (calls throw at once): then it takes itself away.
  const send = (m) => {
    try {
      if (!ext.runtime?.id) throw new Error("gone");
      return ext.runtime.sendMessage(m).catch(() => ({ ok: false }));
    } catch {
      teardown();
      return Promise.resolve({ ok: false, gone: true });
    }
  };
  const host = location.hostname;
  // The address the app looks the video up by — the video's, not the page's. Most pages that play
  // a video are not the video's page: YouTube's home, a search, a channel or a playlist carries a
  // list in its address ("recommended", the results, the channel's videos), and yt-dlp reads such
  // an address as the list, so the app offered the whole feed instead of the video the button was
  // on. A watch page opened from a mix or a playlist has the same problem one level down
  // (…&list=…&index=…): its own page is watch?v=<id>, and nothing else.
  //
  // Null when the page plays a video but its DOM doesn't name it: YouTube's channel masthead player
  // has no video-id attribute, no link to the video inside the player and a blob: source. The page
  // itself never goes to the app then (a channel is a whole list to yt-dlp): the background asks
  // the player what it plays, in the page's own world (background.js playingVideo), and this
  // answer is only what it falls back on.
  function videoPage(v) {
    const watch = (id) =>
      /^[\w-]+$/.test(id || "") ? `https://www.youtube.com/watch?v=${id}` : null;
    try {
      const url = new URL(location.href);
      const name = url.hostname.replace(/^(www|m|music)\./, "");
      if (name === "youtu.be") {
        const id = url.pathname.split("/")[1];
        if (watch(id)) return `https://youtu.be/${id}`;
      }
      if (name === "youtube.com" || name === "youtube-nocookie.com") {
        // An embed's own page is the video's (…/embed/<id>).
        if (url.pathname.startsWith("/embed/")) {
          const id = watch(url.pathname.split("/")[2]);
          if (id) return id;
        }
        // A Short's or a live stream's own page (/shorts/<id>, /live/<id>). yt-dlp reads these as
        // the same one video as watch?v=<id>.
        const [, kind, pathId] = url.pathname.split("/");
        if (kind === "shorts" || kind === "live") {
          const id = watch(pathId);
          if (id) return id;
        }
        // The page is this video's own: a watch page, with or without a list on it.
        const own = watch(url.searchParams.get("v"));
        if (own && url.pathname.startsWith("/watch")) return own;
        const shown = watch(document.querySelector("ytd-watch-flexy")?.getAttribute("video-id"));
        if (shown && url.pathname.startsWith("/watch")) return shown;
        const player = watch(document.querySelector("#movie_player")?.getAttribute("video-id"));
        if (player) return player;
        // A player inside the card it belongs to (a feed, a search, a playlist): the card links to
        // the video. Only a container that names exactly one video counts — walking on into the
        // page's column would find some other card's link and send the wrong video, which is worse
        // than sending none.
        for (let node = v, i = 0; node && i < 12; i += 1, node = node.parentElement) {
          const ids = new Set();
          for (const a of node.querySelectorAll?.('a[href*="/watch?"], a[href*="youtu.be/"]') || []) {
            const link = new URL(a.href, location.href);
            const id = link.hostname.endsWith("youtu.be")
              ? link.pathname.split("/")[1]
              : link.searchParams.get("v");
            if (watch(id)) ids.add(id);
          }
          if (ids.size === 1) return watch([...ids][0]);
          if (ids.size > 1) break;
        }
        // A page that plays a video and names none: not the video's page, so not the app's.
        return null;
      }
    } catch {
      // Not an address this page can reason about: its own follows.
    }
    return location.href;
  }

  // The address this page first loaded at (`download`: a page that moves in place keeps its first
  // page's og:title).
  const landedAt = location.href;
  const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;

  // "Hide on this video": the video's address (players reuse one element for the next video),
  // else the element.
  const dismissed = new WeakSet();
  const dismissedSrc = new Set();
  const isDismissed = (v) => dismissed.has(v) || (v.currentSrc && dismissedSrc.has(v.currentSrc));
  // May it show here? The app's answer (Options: the button on, the site not listed), asked
  // again when older than ASK_MS, so a change in Options reaches a page already open (#532: one
  // that never reloads, as YouTube's, kept the button for good). `never`: this page's own
  // "Never on this site".
  let allowed = null;
  let askedAt = 0;
  let asking = null;
  let never = false;
  let placed = false;
  const ASK_MS = 5000;
  const answered = () => allowed !== null && Date.now() - askedAt < ASK_MS;
  let place = { x: 1, y: 0 }; // where on the edge: fractions of the room, top right by default
  let chosen = false; // the user put it where it is (dragged it, on this site): theirs, never moved for a page's control
  let auto = { v: null, at: null, t: 0 }; // the spot found for this video, kept for a moment
  const AUTO_MS = 400;
  let video = null; // the video it is over
  // A video gone from under its button (#503): a hover-to-play preview (YouTube's thumbnails)
  // stops as soon as the pointer leaves it for the button, since the page sees the pointer go.
  // The button stays where it was, for that video, while the pointer is on it (or its menu is
  // open), or for HOLD_MS while the pointer is still over where the video was, on its way to it;
  // a click downloads what the video was playing.
  let held = null; // { r: the video's last rectangle, at: the button's spot, d: what download sends, since }
  const HOLD_MS = 1500;
  let lastRect = null; // the video's rectangle when the button was last placed over it
  let entered = null; // what download would send, taken as the pointer reached the button: { v, d, t }
  let lastMove = 0;
  let pointer = { x: -1, y: -1 };
  let menuOpen = false;
  let dragging = null;
  let busy = false;
  let flashing = false;
  let raf = 0;
  let scan = 0;
  // Kept on screen while the keyboard is on it (not after a mouse click: that leaves focus too),
  // or on the video's player (its own controls).
  const keyboardOn = () =>
    Boolean(shadow.activeElement && shadow.activeElement.matches(":focus-visible")) || playerFocused();
  let focusedPlayer = null;
  const playerFocused = () =>
    Boolean(video && focusedPlayer && document.activeElement === focusedPlayer &&
      focusedPlayer.contains(video) && focusedPlayer.matches(":focus-visible"));

  // ---- the button: a closed shadow tree the page's styles and scripts can't reach ----------
  const root = document.createElement("mdm-video-button");
  // Each with !important: a page's own rules can't hide or move it.
  for (const [k, v] of Object.entries({
    all: "initial", position: "fixed", "z-index": "2147483647", left: "0", top: "0", display: "none",
    contain: "layout style", opacity: "1", visibility: "visible", "pointer-events": "auto",
  })) root.style.setProperty(k, v, "important");
  const shadow = root.attachShadow({ mode: "closed" });
  const CSS = `
:host { all: initial; }
* { box-sizing: border-box; }
/* A light, glossy panel that stands out over a dark video, with our icon: the classic download
   button's feel, made modern (rounded, crisp type, soft shadow and motion). */
.pill {
  display: flex; align-items: stretch; height: 34px; border-radius: 9px;
  background: linear-gradient(#ffffff, #f1f4f8 48%, #e3e8ef 52%, #eef2f6);
  color: #17324d; border: 1px solid rgba(23, 50, 77, .28);
  box-shadow: 0 4px 14px rgba(0, 0, 0, .32), 0 1px 0 rgba(255, 255, 255, .9) inset;
  font: 600 13px/1 "Segoe UI", system-ui, -apple-system, Roboto, sans-serif;
  opacity: 0; transform: translateY(-3px) scale(.98);
  transition: opacity .16s ease-out, transform .16s ease-out, filter .12s;
  user-select: none; -webkit-user-select: none; touch-action: none; white-space: nowrap;
}
.pill.shown { opacity: 1; transform: none; }
.pill.dragging { cursor: grabbing; box-shadow: 0 10px 28px rgba(0, 0, 0, .45); transition: none; }
.pill.dragging .go { cursor: grabbing; }
.pill.ok { background: linear-gradient(#f2fff6, #d4f3df); border-color: #2f9a5b; color: #135c33; }
.pill.err { background: linear-gradient(#fff4f4, #f6d6d6); border-color: #c24848; color: #7d1f1f; }
button {
  /* all: unset resets box-sizing too, past the rule above: without it a menu item's 100 % width
     plus its padding ran past the menu's edge (#81). */
  all: unset; box-sizing: border-box; display: flex; align-items: center; gap: 8px;
  color: inherit; cursor: pointer; font: inherit;
}
.go { padding: 0 12px 0 8px; border-radius: 8px 0 0 8px; cursor: grab; }
.more { padding: 0 9px; border-left: 1px solid rgba(23, 50, 77, .18); border-radius: 0 8px 8px 0; }
.go:hover, .more:hover { background: linear-gradient(rgba(214, 232, 255, .9), rgba(182, 212, 250, .9)); }
.go:active, .more:active { background: rgba(160, 196, 242, .9); }
button:focus-visible { outline: 2px solid #2a78d6; outline-offset: -2px; }
.go img { width: 22px; height: 22px; flex: none; filter: drop-shadow(0 1px 1px rgba(0, 0, 0, .25)); }
.more svg { width: 12px; height: 12px; color: #3b5876; }
.compact .label { display: none; }
.compact .go { padding: 0 6px; border-radius: 8px 0 0 8px; }
.menu {
  position: absolute; min-width: 210px; padding: 4px; border-radius: 9px;
  background: #fbfcfe; color: #17324d; border: 1px solid rgba(23, 50, 77, .22);
  box-shadow: 0 12px 32px rgba(0, 0, 0, .35);
  font: 400 13px/1.2 "Segoe UI", system-ui, -apple-system, Roboto, sans-serif;
  display: none;
}
.menu.open { display: block; }
.menu button { display: block; width: 100%; padding: 8px 12px; border-radius: 6px; cursor: default; }
.menu button:hover, .menu button:focus-visible { background: #dceafb; outline: none; }
.menu hr { border: 0; border-top: 1px solid rgba(23, 50, 77, .12); margin: 4px 2px; }
@media (prefers-reduced-motion: reduce) { .pill { transition: none; transform: none; } }
`;
  // A constructed sheet: a page whose Content-Security-Policy refuses inline styles can't strip
  // it (Firefox applies the page's policy to what a content script adds).
  try {
    const sheet = new CSSStyleSheet();
    sheet.replaceSync(CSS);
    shadow.adoptedStyleSheets = [sheet];
  } catch {
    const style = document.createElement("style");
    style.textContent = CSS;
    shadow.appendChild(style);
  }
  shadow.innerHTML += `
<div class="pill" part="pill">
  <button class="go" type="button">
    <img alt="" draggable="false">
    <span class="label"></span>
  </button>
  <button class="more" type="button" aria-haspopup="menu" aria-expanded="false">
    <svg viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.6"
      stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 4.5 6 7.5l3-3"/></svg>
  </button>
</div>
<div class="menu" role="menu">
  <button role="menuitem" data-act="download"></button>
  <hr>
  <button role="menuitem" data-act="hide"></button>
  <button role="menuitem" data-act="never"></button>
  <hr>
  <button role="menuitem" data-act="settings"></button>
</div>`;
  shadow.querySelector(".go img").src = LOGO;
  const pill = shadow.querySelector(".pill");
  const go = shadow.querySelector(".go");
  const label = shadow.querySelector(".label");
  const more = shadow.querySelector(".more");
  const menu = shadow.querySelector(".menu");
  const item = (act) => menu.querySelector(`[data-act="${act}"]`);
  pill.dir = ext.i18n.getMessage("@@bidi_dir") || "ltr";
  menu.dir = pill.dir;
  const idleLabel = t("video_download");
  label.textContent = idleLabel;
  go.title = `${idleLabel} — ${t("video_drag")}`;
  go.setAttribute("aria-label", idleLabel);
  more.title = t("video_more");
  more.setAttribute("aria-label", t("video_more"));
  item("download").textContent = idleLabel;
  item("hide").textContent = t("video_hide_here");
  item("never").textContent = ext.i18n.getMessage("video_never_site", [host]) || `Never on ${host}`;
  item("settings").textContent = t("video_settings");

  // ---- which video ----------------------------------------------------------------------------
  const videos = document.getElementsByTagName("video");
  const audios = document.getElementsByTagName("audio");

  // Videos inside open shadow roots (players built as web components), looked for again every
  // few seconds at most.
  let shadowed = [];
  let shadowedAt = 0;
  function shadowVideos() {
    if (Date.now() - shadowedAt < 3000) return shadowed;
    shadowedAt = Date.now();
    const found = [];
    const walk = (root, depth) => {
      if (depth > 4) return;
      const w = document.createTreeWalker(root, NodeFilter.SHOW_ELEMENT);
      for (let n = w.nextNode(), seen = 0; n && seen < 20000; n = w.nextNode(), seen++) {
        if (n.shadowRoot) {
          found.push(...n.shadowRoot.querySelectorAll("video"));
          walk(n.shadowRoot, depth + 1);
        }
      }
    };
    walk(document.documentElement, 0);
    shadowed = found;
    return found;
  }

  function eligible(v) {
    if (!v.isConnected || isDismissed(v)) return false;
    const r = v.getBoundingClientRect();
    const audio = v instanceof HTMLAudioElement;
    if (audio ? !v.controls || r.width < MIN_W || r.height < MIN_AUDIO_H : r.width < MIN_W || r.height < MIN_H) {
      return false;
    }
    // A short muted loop without controls: a moving picture, not something to save.
    if (v.muted && v.loop && !v.controls && !(v.duration > CLIP_S)) return false;
    const s = getComputedStyle(v);
    return s.visibility !== "hidden" && s.display !== "none" && Number(s.opacity) > 0.05;
  }

  // The topmost eligible video under (x, y): players lay their controls over the video, so the
  // video itself rarely gets the pointer's events.
  function videoAt(x, y) {
    let best = null;
    for (const v of [...videos, ...audios, ...shadowVideos()]) {
      const r = v.getBoundingClientRect();
      if (x < r.left || x > r.right || y < r.top || y > r.bottom || !eligible(v)) continue;
      if (!best || r.width * r.height < best.r.width * best.r.height) best = { v, r };
    }
    return best && best.v;
  }

  // ---- placing it -------------------------------------------------------------------------
  // `place` is where it sits in the room the video leaves around it: x and y from 0 to 1, one of
  // them 0 or 1 (on an edge).
  function rects() {
    const r = held ? held.r : (lastRect = video.getBoundingClientRect());
    const w = pill.offsetWidth || 150;
    const h = pill.offsetHeight || 32;
    return { r, w, h, roomX: Math.max(0, r.width - w - 2 * INSET), roomY: Math.max(0, r.height - h - 2 * INSET) };
  }

  // Is a control of the page under this spot (a viewport rectangle)? What counts is something
  // on top of the video that the user clicks and that is much smaller than the video: a button,
  // a small link, a watch-later or menu button on a preview (#421); a link or layer over the
  // whole video isn't one. On the video itself, and below it, is nothing to cover.
  function onControl(b, video, videoRect) {
    const area = (x) => Math.max(0, x.width) * Math.max(0, x.height);
    const small = (el) => area(el.getBoundingClientRect()) < area(videoRect) / 5;
    const points = [
      [(b.left + b.right) / 2, (b.top + b.bottom) / 2],
      [b.left + 4, b.top + 4],
      [b.right - 4, b.top + 4],
      [b.left + 4, b.bottom - 4],
      [b.right - 4, b.bottom - 4],
    ];
    for (const [x, y] of points) {
      for (const el of document.elementsFromPoint(x, y)) {
        if (el === root) continue;
        if (el === video || el.contains(video)) break;
        const control = el.closest("button, [role=button], a[href], input, select, [onclick]");
        if (control && !control.contains(video) && small(control)) return true;
        if (small(el) && getComputedStyle(el).cursor === "pointer") return true;
      }
    }
    return false;
  }

  // Where it goes now: the place the user gave it, else the default corner, or the next corner
  // free of the page's own controls (a thumbnail's watch-later button at the top right, #421).
  function spot(r, w, h, roomX, roomY) {
    if (chosen) return place;
    const now = Date.now();
    if (auto.v === video && now - auto.t < AUTO_MS) return auto.at;
    let at = place;
    for (const c of [place, { x: 0, y: 0 }, { x: 0, y: 1 }, { x: 1, y: 1 }]) {
      const left = r.left + INSET + c.x * roomX;
      const top = r.top + INSET + c.y * roomY;
      if (!onControl({ left, top, right: left + w, bottom: top + h }, video, r)) {
        at = c;
        break;
      }
    }
    auto = { v: video, at, t: now };
    return at;
  }

  function position() {
    if (!video) return;
    const { r, w, roomX, roomY } = rects();
    // A narrow video gets the icon only.
    pill.classList.toggle("compact", r.width < 360);
    // Held for a video gone (#503): where it was, not a corner found anew over what the page
    // shows there now.
    const at = dragging ? dragging.at : held && !chosen ? held.at : spot(r, w, pill.offsetHeight || 32, roomX, roomY);
    const left = r.left + INSET + at.x * roomX;
    // In the part of the video on screen: one scrolled half out keeps its button in view.
    const h = pill.offsetHeight || 32;
    const visTop = Math.max(r.top, 0) + INSET;
    const visBottom = Math.min(r.bottom, innerHeight) - INSET - h;
    const top = Math.min(Math.max(r.top + INSET + at.y * roomY, visTop), Math.max(visTop, visBottom));
    root.style.setProperty("transform", `translate(${Math.round(left)}px, ${Math.round(top)}px)`, "important");
    if (menuOpen) placeMenu(top, left, w);
  }

  // The menu opens below the button, or above it near the bottom of the window; aligned with
  // whichever of its sides is nearer the video's middle.
  function placeMenu(top, left, w) {
    const h = menu.offsetHeight;
    const below = top + 36 + h < innerHeight;
    menu.style.top = below ? "36px" : `${-h - 4}px`;
    const { r } = rects();
    const rightHalf = left + w / 2 > r.left + r.width / 2;
    menu.style.left = rightHalf ? "" : "0";
    menu.style.right = rightHalf ? "0" : "";
  }

  // Snap a free spot (fractions, after a drag) to the nearest edge.
  function snap(at) {
    const d = { left: at.x, right: 1 - at.x, top: at.y, bottom: 1 - at.y };
    const edge = Object.keys(d).reduce((a, b) => (d[a] <= d[b] ? a : b));
    // Along the edge it stays where it was dropped, but close to a corner it goes into it.
    const c = (n) => (n < 0.08 ? 0 : n > 0.92 ? 1 : n);
    if (edge === "left") return { x: 0, y: c(at.y) };
    if (edge === "right") return { x: 1, y: c(at.y) };
    if (edge === "top") return { x: c(at.x), y: 0 };
    return { x: c(at.x), y: 1 };
  }

  // ---- showing and hiding ---------------------------------------------------------------------
  function attach() {
    // Over the video in fullscreen: inside the fullscreen element (a fullscreen <video> itself
    // can't hold it: then it hides).
    const fs = document.fullscreenElement;
    const parent = fs && fs !== video && fs.contains(video) ? fs : document.documentElement;
    if (root.parentNode !== parent) parent.appendChild(root);
    return !(fs && (fs === video || !fs.contains(video)));
  }

  function show(v) {
    if (video !== v) {
      video = v;
      held = null;
      closeMenu();
    }
    if (!attach()) return hide(true);
    root.style.setProperty("display", "block", "important");
    position();
    if (!pill.classList.contains("shown")) requestAnimationFrame(() => pill.classList.add("shown"));
    if (!raf) raf = requestAnimationFrame(tick);
  }

  // `now`: at once and whatever has the focus (dismissed, the video gone).
  function hide(now) {
    if (!now && (menuOpen || dragging || keyboardOn())) return;
    if (now) {
      held = null;
      closeMenu();
      shadow.activeElement?.blur();
    }
    pill.classList.remove("shown");
    cancelAnimationFrame(raf);
    raf = 0;
    const was = video;
    setTimeout(() => {
      if (!pill.classList.contains("shown") && video === was) root.style.setProperty("display", "none", "important");
    }, now || reduced ? 0 : 180);
  }

  // What the button sends for `v` (its rectangle `r`): see `download`.
  function describe(v, r) {
    return {
      drm: Boolean(v.mediaKeys),
      src: /^https?:/i.test(v.currentSrc || "") ? v.currentSrc : "",
      url: videoPage(v),
      // The middle of the video: where the background asks the page's own player what it plays.
      at: { x: r.left + r.width / 2, y: r.top + r.height / 2 },
    };
  }

  // The video just went from under the button (#503): what it was, kept. What was taken as the
  // pointer reached the button, when that was a moment ago; else the video as it is now.
  function hold() {
    const now = Date.now();
    const d = entered && entered.v === video && now - entered.t < 1000 ? entered.d : describe(video, lastRect);
    return { r: lastRect, at: chosen ? place : (auto.v === video && auto.at) || place, d, since: now };
  }

  // While shown: follow the video (scrolling, layout) and fade when the pointer rests.
  function tick() {
    raf = 0;
    if (!video) return hide(true);
    const onButton = root.matches(":hover");
    if (!video.isConnected || !eligible(video)) {
      if (!held && lastRect && !isDismissed(video)) held = hold();
      const r = held && held.r;
      const over =
        r && pointer.x >= r.left && pointer.x <= r.right && pointer.y >= r.top && pointer.y <= r.bottom;
      if (!held || !(onButton || menuOpen || dragging || keyboardOn() || (over && Date.now() - held.since < HOLD_MS))) {
        const was = held;
        held = null;
        video = null;
        // Left after it was held: it fades, as when the pointer leaves a video.
        return was ? hide() : hide(true);
      }
      position();
      raf = requestAnimationFrame(tick);
      return;
    }
    held = null;
    const r = video.getBoundingClientRect();
    const over =
      pointer.x >= r.left && pointer.x <= r.right && pointer.y >= r.top && pointer.y <= r.bottom;
    if (!onButton && !menuOpen && !dragging && !keyboardOn() && (!over || Date.now() - lastMove > IDLE_MS)) {
      return hide();
    }
    position();
    raf = requestAnimationFrame(tick);
  }

  // At most one look per frame, however fast the pointer moves.
  function onMove(e) {
    pointer = { x: e.clientX, y: e.clientY };
    lastMove = Date.now();
    if (!scan) scan = requestAnimationFrame(look);
  }

  function look() {
    scan = 0;
    if (dragging || never || (allowed === false && answered())) return;
    const v = videoAt(pointer.x, pointer.y);
    if (!v) return;
    if (!answered()) return void ask().then(() => allowed && look());
    show(v);
  }

  // One question at a time; while it is out, the button waits for its answer.
  function ask() {
    if (never) {
      allowed = false;
      return Promise.resolve();
    }
    if (answered()) return Promise.resolve();
    asking = asking || send({ type: "panel" }).then(async (r) => {
      allowed = !never && Boolean(r && r.on);
      askedAt = Date.now();
      // Switched off meanwhile: gone now, unless the menu or a drag has it in hand.
      if (!allowed && video && !menuOpen && !dragging) {
        video = null;
        hide(true);
      }
      if (allowed && !placed) {
        placed = true;
        try {
          const { positions } = await ext.storage.local.get({ positions: {} });
          if (positions[host]) {
            place = snap(positions[host]);
            chosen = true;
          }
        } catch {
          // Default spot.
        }
      }
    }).finally(() => (asking = null));
    return asking;
  }

  // ---- acting ---------------------------------------------------------------------------------
  async function download() {
    if (busy || !video) return;
    busy = true;
    try {
      closeMenu();
      // Asked now, not kept: one <video> plays many videos at the same address (a feed's
      // previews). A video gone from under the button: what it played then (#503).
      const { drm, src, url, at } = held ? held.d : describe(video, video.getBoundingClientRect());
      // Encrypted (DRM): no tool can save it; say so rather than send it.
      if (drm) return flash("err", t("video_drm"));
      // A page that moved in place keeps its first page's og:title; its document title follows.
      const og = location.href === landedAt ? document.querySelector('meta[property="og:title"]')?.content : "";
      const title = (og || document.title || "").trim();
      const r = await send({ type: "video", src, title, url, at });
      if (r.gone) return;
      flash(r.ok ? "ok" : "err", t(r.ok ? "video_sent" : r.why === "options" ? "video_off" : r.why === "unnamed" ? "video_unnamed" : "video_failed"));
    } finally {
      busy = false;
    }
  }

  // A short confirmation on the button itself, then back to normal.
  function flash(kind, text) {
    flashing = true;
    pill.classList.remove("ok", "err");
    pill.classList.add(kind);
    label.textContent = text;
    lastMove = Date.now();
    position();
    setTimeout(() => {
      flashing = false;
      pill.classList.remove(kind);
      label.textContent = idleLabel;
      if (video) position();
    }, 2200);
  }

  function openMenu() {
    menuOpen = true;
    menu.classList.add("open");
    more.setAttribute("aria-expanded", "true");
    position();
    menu.querySelector("button").focus();
  }

  function closeMenu() {
    if (!menuOpen) return;
    menuOpen = false;
    menu.classList.remove("open");
    more.setAttribute("aria-expanded", "false");
  }

  menu.addEventListener("click", (e) => {
    if (!e.isTrusted) return;
    const act = e.target.closest("[data-act]")?.dataset.act;
    if (act) run(act);
  });

  async function run(act) {
    if (act === "download") return download();
    closeMenu();
    if (act === "hide") {
      held = null;
      dismissed.add(video);
      if (video.currentSrc) dismissedSrc.add(video.currentSrc);
      video = null;
      return hide(true);
    }
    if (act === "never") {
      never = true;
      allowed = false;
      video = null;
      hide(true);
      return send({ type: "hide-site" });
    }
    if (act === "settings") send({ type: "options" });
  }

  more.addEventListener("click", () => (menuOpen ? closeMenu() : openMenu()));

  // The pointer reached the button: what the video plays now, kept in case the page stops it for
  // that (a hover-to-play preview, #503).
  root.addEventListener("pointerenter", () => {
    if (video && !held && video.isConnected && eligible(video)) {
      entered = { v: video, d: describe(video, video.getBoundingClientRect()), t: Date.now() };
    }
  });

  // Keys: Escape closes the menu, arrows move through it.
  shadow.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && menuOpen) {
      closeMenu();
      more.focus();
      e.stopPropagation();
    } else if (menuOpen && (e.key === "Enter" || e.key === " ") && menu.contains(shadow.activeElement)) {
      // The focused command, whatever the browser does with a key on a button.
      run(shadow.activeElement.dataset.act);
      e.preventDefault();
    } else if (menuOpen && (e.key === "ArrowDown" || e.key === "ArrowUp")) {
      const items = [...menu.querySelectorAll("button")];
      const i = items.indexOf(shadow.activeElement);
      items[(i + (e.key === "ArrowDown" ? 1 : items.length - 1)) % items.length].focus();
      e.preventDefault();
    }
  });

  // The main part: a click downloads, a drag moves it (and is not a click).
  // Only the user's own clicks and keys (never events a page script makes up).
  go.addEventListener("pointerdown", (e) => {
    if (e.button !== 0 || !video || !e.isTrusted) return;
    const { r, roomX, roomY } = rects();
    dragging = {
      id: e.pointerId,
      startX: e.clientX,
      startY: e.clientY,
      // Where in the button it was taken.
      dx: e.clientX - (r.left + INSET + (chosen ? place : auto.at || place).x * roomX),
      dy: e.clientY - (r.top + INSET + (chosen ? place : auto.at || place).y * roomY),
      at: chosen ? place : auto.at || place,
      moved: false,
    };
    go.setPointerCapture(e.pointerId);
    e.preventDefault();
  });
  go.addEventListener("pointermove", (e) => {
    if (!dragging || e.pointerId !== dragging.id) return;
    if (!dragging.moved && Math.hypot(e.clientX - dragging.startX, e.clientY - dragging.startY) < DRAG_PX) return;
    if (!dragging.moved) {
      dragging.moved = true;
      closeMenu();
      pill.classList.add("dragging");
    }
    const { r, roomX, roomY } = rects();
    const c = (n) => Math.min(1, Math.max(0, n));
    dragging.at = {
      x: roomX ? c((e.clientX - dragging.dx - r.left - INSET) / roomX) : 0,
      y: roomY ? c((e.clientY - dragging.dy - r.top - INSET) / roomY) : 0,
    };
    position();
  });
  const endDrag = (e) => {
    if (!dragging || e.pointerId !== dragging.id) return;
    const d = dragging;
    dragging = null;
    pill.classList.remove("dragging");
    if (!d.moved) {
      if (e.type === "pointerup") download();
      return;
    }
    place = snap(d.at);
    chosen = true;
    position();
    lastMove = Date.now();
    // Remembered per site, not in a private window (it would keep the site's name), and the
    // 200 sites used last only.
    if (ext.extension?.inIncognitoContext) return;
    try {
      ext.storage.local
        .get({ positions: {} })
        .then(({ positions }) => {
          delete positions[host];
          positions[host] = place;
          const sites = Object.keys(positions);
          for (const s of sites.slice(0, Math.max(0, sites.length - 200))) delete positions[s];
          return ext.storage.local.set({ positions });
        })
        .catch(() => {});
    } catch {
      teardown();
    }
  };
  go.addEventListener("pointerup", endDrag);
  go.addEventListener("pointercancel", endDrag);
  // Keyboard: Enter / Space (a real button's click without a pointer).
  go.addEventListener("click", (e) => {
    if (e.detail === 0 && e.isTrusted) download();
  });

  // ---- wiring -----------------------------------------------------------------------------------
  // The extension updated or removed under this page: the button and its listeners go (a fresh
  // copy of this script comes with the new extension).
  function teardown() {
    cancelAnimationFrame(raf);
    cancelAnimationFrame(scan);
    removeEventListener("pointermove", onMove, true);
    removeEventListener("keydown", onTab, true);
    root.remove();
    never = true;
    allowed = false;
    video = null;
  }
  globalThis.__mdmVideoButton = { alive: () => Boolean(ext.runtime?.id), teardown };
  addEventListener("pointermove", onMove, { capture: true, passive: true });
  addEventListener("pointerdown", (e) => {
    if (menuOpen && !e.composedPath().includes(root)) closeMenu();
  }, { capture: true, passive: true });
  // A video with the keyboard's focus, or a player around one (its controls), gets the button
  // too, kept while the focus stays there; Tab goes from there to the button.
  addEventListener("focusin", (e) => {
    if (!(e.target instanceof Element) || e.composedPath().includes(root)) return;
    const t = e.target;
    const v =
      t instanceof HTMLMediaElement ? t : [...t.querySelectorAll("video, audio")].find(eligible) || null;
    if (!v || !eligible(v)) return;
    focusedPlayer = t;
    ask().then(() => {
      if (!allowed) return;
      lastMove = Date.now();
      show(v);
    });
  }, true);
  // Tab on the focused player moves into the button first; Tab from the button goes back to
  // the player and on from there (its own controls next), as if the button sat at its start.
  let tabOn = 0;
  function onTab(e) {
    if (e.key !== "Tab" || e.shiftKey) return;
    // The Tab that just left the button: on from the player, as the browser goes.
    if (Date.now() - tabOn < 100) {
      tabOn = 0;
      return;
    }
    if (video && playerFocused() && root.style.getPropertyValue("display") === "block") {
      go.focus();
      e.preventDefault();
    }
  }
  addEventListener("keydown", onTab, true);
  go.addEventListener("keydown", (e) => {
    if (e.key === "Tab" && !e.shiftKey && focusedPlayer && focusedPlayer.isConnected) {
      tabOn = Date.now();
      focusedPlayer.focus();
    }
  });
  document.addEventListener("fullscreenchange", () => video && show(video));
  addEventListener("blur", () => hide());
})();
