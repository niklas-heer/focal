//! Small OS calls GPUI has no API for, split by platform.

use std::path::{Path, PathBuf};

use crate::settings::Appearance;

#[cfg(not(target_os = "macos"))]
mod linux;
#[cfg(target_os = "macos")]
mod macos;

#[cfg(not(target_os = "macos"))]
use linux as imp;
#[cfg(target_os = "macos")]
use macos as imp;

/// Wayland `app_id` and desktop entry stem (`focal.desktop`).
pub const APP_ID: &str = "focal";

/// A shortcut as this system writes it, for texts that name one.
pub const fn shortcut(mac: &'static str, linux: &'static str) -> &'static str {
    if cfg!(target_os = "macos") {
        mac
    } else {
        linux
    }
}

/// Menu label for revealing the open file in the OS file manager.
#[cfg(target_os = "macos")]
pub const REVEAL_LABEL: &str = "Show in Finder";
/// Menu label for revealing the open file in the OS file manager.
#[cfg(not(target_os = "macos"))]
pub const REVEAL_LABEL: &str = "Show in File Manager";

/// Menu label for opening an image in the system viewer.
#[cfg(target_os = "macos")]
pub const OPEN_IMAGE_LABEL: &str = "Open in Preview";
/// Menu label for opening an image in the system viewer.
#[cfg(not(target_os = "macos"))]
pub const OPEN_IMAGE_LABEL: &str = "Open in Image Viewer";

/// What to do with an untitled document's text when its window closes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveAnswer {
    Save,
    DontSave,
    Cancel,
}

/// Why closing a document would lose text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseQuestion {
    /// An untitled document with unsaved text.
    Untitled,
    /// The file changed on disk while it had unsaved edits.
    Conflict,
    /// The file could not be written.
    SaveFailed,
}

pub(crate) fn close_question_copy(
    question: CloseQuestion,
    name: &str,
) -> (String, &'static str, &'static str, &'static str) {
    match question {
        CloseQuestion::Untitled => (
            format!("Do you want to save “{name}”?"),
            "Its text will be lost if you don’t save it.",
            "Save…",
            "Don’t Save",
        ),
        CloseQuestion::Conflict => (
            format!("“{name}” changed on disk while you had unsaved edits."),
            "Keep your version to replace the file, or discard your edits and leave the file as it is.",
            "Keep Mine",
            "Discard Mine",
        ),
        CloseQuestion::SaveFailed => (
            format!("Focal could not save “{name}”."),
            "Save it somewhere else to keep your edits, or discard them.",
            "Save As…",
            "Don’t Save",
        ),
    }
}

pub(crate) fn discard_copy(count: usize) -> (String, &'static str) {
    if count == 1 {
        (
            "Quit and discard unsaved changes in 1 document?".to_owned(),
            "It is untitled, changed on disk meanwhile, or could not be saved. Cancel to save it first.",
        )
    } else {
        (
            format!("Quit and discard unsaved changes in {count} documents?"),
            "They are untitled, changed on disk meanwhile, or could not be saved. Cancel to save them first.",
        )
    }
}

/// Where Focal keeps `settings.json`.
pub fn config_dir() -> Option<PathBuf> {
    imp::config_dir()
}

/// Where Focal keeps state (`recent.json`, `folds.json`, `goals.json`,
/// `window.json`, `Drafts`).
pub fn data_dir() -> Option<PathBuf> {
    imp::data_dir()
}

/// Where Focal keeps cached files (such as downloaded remote images).
pub fn cache_dir() -> Option<PathBuf> {
    imp::cache_dir()
}

/// Where Focal creates its single-instance Unix socket.
pub fn socket_dir() -> PathBuf {
    imp::socket_dir()
}

/// Human-readable location of `settings.json`, shown in the Settings footer.
pub const fn settings_display_dir() -> &'static str {
    imp::SETTINGS_DISPLAY_DIR
}

/// Sets Focal's appearance at the OS level where supported (macOS).
pub fn set_appearance(choice: Appearance) {
    imp::set_appearance(choice);
}

/// The display showing Focal's key window, when the OS exposes it.
pub fn key_window_display() -> Option<u64> {
    imp::key_window_display()
}

/// The display under the mouse pointer, when the OS exposes it.
pub fn pointer_display() -> Option<u64> {
    imp::pointer_display()
}

/// Shows a modal alert with one OK button and waits for it.
pub fn alert(message: &str, detail: &str, warning: bool) {
    imp::alert(message, detail, warning);
}

/// Asks what to do with the document `name`'s unsaved text before closing it.
pub fn ask_on_close(question: CloseQuestion, name: &str) -> SaveAnswer {
    imp::ask_on_close(question, name)
}

/// Asks whether to quit although `count` documents have unsaved text.
pub fn confirm_discard(count: usize) -> bool {
    imp::confirm_discard(count)
}

/// Asks before something that cannot be undone; `true` to go ahead.
pub fn confirm(message: &str, detail: &str, action: &str) -> bool {
    imp::confirm(message, detail, action)
}

/// Puts `html` and its `plain` text on the clipboard. Test builds record the
/// copy instead (see [`copied_html`]) and leave the system clipboard alone.
pub fn copy_html(html: &str, plain: &str) {
    #[cfg(test)]
    {
        COPIED.with(|copied| *copied.borrow_mut() = Some((html.to_owned(), plain.to_owned())));
    }
    if cfg!(test) {
        return;
    }
    imp::copy_html(html, plain);
}

/// The clipboard's HTML (from browsers, Docs, Mail), unless it carries
/// Markdown too, as Focal's own Copy as HTML does.
pub fn pasteboard_html() -> Option<String> {
    #[cfg(test)]
    {
        PASTE_HTML.with(|html| html.borrow().clone())
    }
    #[cfg(not(test))]
    {
        imp::pasteboard_html()
    }
}

/// The bundle's build number (`CFBundleVersion`), when Focal runs from
/// `Focal.app` on macOS.
pub fn bundle_build() -> Option<String> {
    imp::bundle_build()
}

/// Atomically replaces `original` with `replacement`, keeping `original`'s
/// permissions (and metadata on macOS).
pub fn replace_file(original: &Path, replacement: &Path) -> Result<(), String> {
    imp::replace_file(original, replacement)
}

/// Shows `path` in Finder (macOS) or the system file manager (Linux).
pub fn reveal_file(path: &Path, cx: &mut gpui_kit::App) {
    imp::reveal_file(path, cx);
}

/// Opens `path` in Preview (macOS) or the default image viewer (Linux).
pub fn open_image_externally(path: PathBuf) {
    imp::open_image_externally(path);
}

#[cfg(test)]
thread_local! {
    static PASTE_HTML: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
    static COPIED: std::cell::RefCell<Option<(String, String)>> = const { std::cell::RefCell::new(None) };
}

/// The HTML [`pasteboard_html`] gives in tests.
#[cfg(test)]
pub fn set_test_pasteboard_html(html: Option<&str>) {
    PASTE_HTML.with(|pasted| *pasted.borrow_mut() = html.map(str::to_owned));
}

/// What [`copy_html`] last copied on this thread, as HTML and as text.
#[cfg(test)]
pub fn copied_html() -> Option<(String, String)> {
    COPIED.with(|copied| copied.borrow().clone())
}
