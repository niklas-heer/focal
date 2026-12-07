//! macOS AppKit and Foundation calls GPUI has no API for.

use std::path::{Path, PathBuf};

use objc2::MainThreadMarker;
use objc2_app_kit::{
    NSAlert, NSAlertFirstButtonReturn, NSAlertSecondButtonReturn, NSAlertStyle, NSAppearance,
    NSApplication, NSEvent, NSPasteboard, NSScreen,
};
use objc2_foundation::{
    NSBundle, NSFileManager, NSFileManagerItemReplacementOptions, NSNumber, NSString, NSURL,
};

use super::{CloseQuestion, SaveAnswer, close_question_copy, discard_copy};
use crate::settings::Appearance;

pub const SETTINGS_DISPLAY_DIR: &str = "~/Library/Application Support/Focal";

pub fn config_dir() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join("Library/Application Support/Focal"))
}

pub fn data_dir() -> Option<PathBuf> {
    config_dir()
}

pub fn cache_dir() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join("Library/Caches/Focal"))
}

pub fn socket_dir() -> PathBuf {
    std::env::temp_dir()
}

pub fn set_appearance(choice: Appearance) {
    let name = match std::env::var("FOCAL_APPEARANCE").as_deref() {
        Ok("light") => Some("NSAppearanceNameAqua"),
        Ok("dark") => Some("NSAppearanceNameDarkAqua"),
        _ => match choice {
            Appearance::System => None,
            Appearance::Light => Some("NSAppearanceNameAqua"),
            Appearance::Dark => Some("NSAppearanceNameDarkAqua"),
        },
    };
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let appearance = name.and_then(|name| NSAppearance::appearanceNamed(&NSString::from_str(name)));
    NSApplication::sharedApplication(mtm).setAppearance(appearance.as_deref());
}

pub fn key_window_display() -> Option<u64> {
    let mtm = MainThreadMarker::new()?;
    let screen = NSApplication::sharedApplication(mtm)
        .keyWindow()?
        .screen()?;
    display_id(&screen)
}

pub fn pointer_display() -> Option<u64> {
    let mtm = MainThreadMarker::new()?;
    let pointer = NSEvent::mouseLocation();
    NSScreen::screens(mtm)
        .iter()
        .find(|screen| {
            // AppKit's coordinates grow upwards: a screen's top edge belongs
            // to it, its bottom edge to the screen below (as `NSMouseInRect`).
            let frame = screen.frame();
            pointer.x >= frame.origin.x
                && pointer.x < frame.origin.x + frame.size.width
                && pointer.y > frame.origin.y
                && pointer.y <= frame.origin.y + frame.size.height
        })
        .and_then(|screen| display_id(&screen))
}

fn display_id(screen: &NSScreen) -> Option<u64> {
    let number = screen
        .deviceDescription()
        .objectForKey(&NSString::from_str("NSScreenNumber"))?
        .downcast::<NSNumber>()
        .ok()?;
    Some(u64::from(number.unsignedIntValue()))
}

pub fn alert(message: &str, detail: &str, warning: bool) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let alert = NSAlert::new(mtm);
    alert.setMessageText(&NSString::from_str(message));
    alert.setInformativeText(&NSString::from_str(detail));
    alert.setAlertStyle(if warning {
        NSAlertStyle::Warning
    } else {
        NSAlertStyle::Informational
    });
    alert.addButtonWithTitle(&NSString::from_str("OK"));
    alert.runModal();
}

pub fn ask_on_close(question: CloseQuestion, name: &str) -> SaveAnswer {
    let Some(mtm) = MainThreadMarker::new() else {
        return SaveAnswer::Cancel;
    };
    let (message, detail, save, discard) = close_question_copy(question, name);
    let alert = NSAlert::new(mtm);
    alert.setMessageText(&NSString::from_str(&message));
    alert.setInformativeText(&NSString::from_str(detail));
    alert.addButtonWithTitle(&NSString::from_str(save));
    alert.addButtonWithTitle(&NSString::from_str("Cancel"));
    alert.addButtonWithTitle(&NSString::from_str(discard));
    match alert.runModal() {
        response if response == NSAlertFirstButtonReturn => SaveAnswer::Save,
        response if response == NSAlertSecondButtonReturn => SaveAnswer::Cancel,
        _ => SaveAnswer::DontSave,
    }
}

pub fn confirm_discard(count: usize) -> bool {
    let Some(mtm) = MainThreadMarker::new() else {
        return false;
    };
    let (message, detail) = discard_copy(count);
    let alert = NSAlert::new(mtm);
    alert.setMessageText(&NSString::from_str(&message));
    alert.setInformativeText(&NSString::from_str(detail));
    alert.setAlertStyle(NSAlertStyle::Warning);
    alert.addButtonWithTitle(&NSString::from_str("Cancel"));
    alert.addButtonWithTitle(&NSString::from_str("Discard and Quit"));
    alert.runModal() == NSAlertSecondButtonReturn
}

pub fn confirm(message: &str, detail: &str, action: &str) -> bool {
    let Some(mtm) = MainThreadMarker::new() else {
        return false;
    };
    let alert = NSAlert::new(mtm);
    alert.setMessageText(&NSString::from_str(message));
    alert.setInformativeText(&NSString::from_str(detail));
    alert.setAlertStyle(NSAlertStyle::Warning);
    alert.addButtonWithTitle(&NSString::from_str("Cancel"));
    alert.addButtonWithTitle(&NSString::from_str(action));
    alert.runModal() == NSAlertSecondButtonReturn
}

/// Markdown's pasteboard type, set by Markdown-aware apps beside the HTML.
const MARKDOWN_TYPE: &str = "net.daringfireball.markdown";

pub fn copy_html(html: &str, plain: &str) {
    if MainThreadMarker::new().is_none() {
        return;
    }
    let pasteboard = NSPasteboard::generalPasteboard();
    pasteboard.clearContents();
    pasteboard.setString_forType(
        &NSString::from_str(html),
        &NSString::from_str("public.html"),
    );
    pasteboard.setString_forType(
        &NSString::from_str(plain),
        &NSString::from_str("public.utf8-plain-text"),
    );
    // The text is Markdown already: pasting it back into Focal keeps it.
    pasteboard.setString_forType(
        &NSString::from_str(plain),
        &NSString::from_str(MARKDOWN_TYPE),
    );
}

#[cfg(not(test))]
pub fn pasteboard_html() -> Option<String> {
    MainThreadMarker::new()?;
    let pasteboard = NSPasteboard::generalPasteboard();
    if pasteboard
        .stringForType(&NSString::from_str(MARKDOWN_TYPE))
        .is_some()
    {
        return None;
    }
    let html = pasteboard.stringForType(&NSString::from_str("public.html"))?;
    Some(html.to_string())
}

pub fn bundle_build() -> Option<String> {
    let value = NSBundle::mainBundle()
        .objectForInfoDictionaryKey(&NSString::from_str("CFBundleVersion"))?;
    let build = value.downcast::<NSString>().ok()?.to_string();
    // A development binary has no bundle of its own.
    (!build.is_empty() && crate::cli_install::bundled_binary().is_some()).then_some(build)
}

pub fn replace_file(original: &Path, replacement: &Path) -> Result<(), String> {
    let url = |path: &Path| NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
    NSFileManager::defaultManager()
        .replaceItemAtURL_withItemAtURL_backupItemName_options_resultingItemURL_error(
            &url(original),
            &url(replacement),
            None,
            NSFileManagerItemReplacementOptions::empty(),
            None,
        )
        .map_err(|error| error.localizedDescription().to_string())
}

pub fn reveal_file(path: &Path, _: &mut gpui_kit::App) {
    if let Err(error) = std::process::Command::new("open")
        .arg("-R")
        .arg(path)
        .spawn()
    {
        eprintln!(
            "focal: could not show {} in Finder: {error}",
            path.display()
        );
    }
}

pub fn open_image_externally(path: PathBuf) {
    std::thread::spawn(move || {
        let opened = |args: &[&std::ffi::OsStr]| {
            std::process::Command::new("open")
                .args(args)
                .status()
                .is_ok_and(|status| status.success())
        };
        let file = path.as_os_str();
        if !opened(&["-a".as_ref(), "Preview".as_ref(), file]) {
            opened(&[file]);
        }
    });
}
