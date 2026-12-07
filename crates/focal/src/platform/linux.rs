//! Linux and Wayland/X11 desktop integration: XDG directories, dialogs,
//! HTML clipboard, atomic file replacement, and file manager / image opening.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::{CloseQuestion, SaveAnswer, close_question_copy, discard_copy};
use crate::settings::Appearance;

pub const SETTINGS_DISPLAY_DIR: &str = "~/.config/focal";

fn xdg_dir(env_key: &str, fallback_suffix: &str) -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os(env_key)
        && !dir.is_empty()
    {
        return Some(PathBuf::from(dir).join("focal"));
    }
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join(fallback_suffix).join("focal"))
}

pub fn config_dir() -> Option<PathBuf> {
    xdg_dir("XDG_CONFIG_HOME", ".config")
}

pub fn data_dir() -> Option<PathBuf> {
    xdg_dir("XDG_DATA_HOME", ".local/share")
}

pub fn cache_dir() -> Option<PathBuf> {
    xdg_dir("XDG_CACHE_HOME", ".cache")
}

pub fn socket_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR")
        && !dir.is_empty()
    {
        let path = PathBuf::from(dir);
        if path.is_dir() {
            return path;
        }
    }
    std::env::temp_dir()
}

pub const fn set_appearance(_choice: Appearance) {
    // On Linux, `settings::effective_appearance` applies the user's choice and
    // `FOCAL_APPEARANCE` on top of the desktop portal's `window.appearance()`.
}

pub const fn key_window_display() -> Option<u64> {
    None
}

pub const fn pointer_display() -> Option<u64> {
    None
}

pub fn alert(message: &str, detail: &str, warning: bool) {
    if cfg!(test) {
        return;
    }
    let body = format!("{message}\n\n{detail}");
    let flag = if warning { "--warning" } else { "--info" };
    if Command::new("zenity")
        .args([flag, "--no-markup", "--title=Focal", "--text", &body])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok()
    {
        return;
    }
    let kd_flag = if warning { "--sorry" } else { "--msgbox" };
    if Command::new("kdialog")
        .args([kd_flag, &body, "--title", "Focal"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok()
    {
        return;
    }
    eprintln!("focal: {message}: {detail}");
}

pub fn ask_on_close(question: CloseQuestion, name: &str) -> SaveAnswer {
    if cfg!(test) {
        return SaveAnswer::Cancel;
    }
    let (message, detail, save, discard) = close_question_copy(question, name);
    let body = format!("{message}\n\n{detail}");
    if let Ok(output) = Command::new("zenity")
        .args([
            "--question",
            "--no-markup",
            "--title=Focal",
            "--text",
            &body,
            "--ok-label",
            save,
            "--cancel-label",
            "Cancel",
            "--extra-button",
            discard,
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
    {
        if output.status.success() {
            return SaveAnswer::Save;
        }
        let chosen = String::from_utf8_lossy(&output.stdout);
        if chosen.trim() == discard {
            return SaveAnswer::DontSave;
        }
        return SaveAnswer::Cancel;
    }
    if let Ok(status) = Command::new("kdialog")
        .args([
            "--warningyesnocancel",
            &body,
            "--title",
            "Focal",
            "--yes-label",
            save,
            "--no-label",
            discard,
            "--cancel-label",
            "Cancel",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
    {
        return match status.code() {
            Some(0) => SaveAnswer::Save,
            Some(1) => SaveAnswer::DontSave,
            _ => SaveAnswer::Cancel,
        };
    }
    SaveAnswer::Cancel
}

pub fn confirm_discard(count: usize) -> bool {
    let (message, detail) = discard_copy(count);
    confirm(&message, detail, "Discard and Quit")
}

pub fn confirm(message: &str, detail: &str, action: &str) -> bool {
    if cfg!(test) {
        return false;
    }
    let body = format!("{message}\n\n{detail}");
    if let Ok(status) = Command::new("zenity")
        .args([
            "--question",
            "--no-markup",
            "--title=Focal",
            "--text",
            &body,
            "--ok-label",
            action,
            "--cancel-label",
            "Cancel",
            "--default-cancel",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
    {
        return status.success();
    }
    if let Ok(status) = Command::new("kdialog")
        .args([
            "--warningyesno",
            &body,
            "--title",
            "Focal",
            "--yes-label",
            action,
            "--no-label",
            "Cancel",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
    {
        return status.success();
    }
    false
}

pub fn copy_html(html: &str, _plain: &str) {
    if is_wayland() && pipe_to_command("wl-copy", &["--type", "text/html"], html) {
        return;
    }
    let _ = pipe_to_command(
        "xclip",
        &["-selection", "clipboard", "-t", "text/html", "-i"],
        html,
    );
}

#[cfg(not(test))]
pub fn pasteboard_html() -> Option<String> {
    if is_wayland() {
        let types = command_stdout("wl-paste", &["--list-types"])?;
        if has_markdown_mime(&types) || !has_html_mime(&types) {
            return None;
        }
        return command_stdout("wl-paste", &["--no-newline", "--type", "text/html"])
            .filter(|html| !html.is_empty());
    }
    let types = command_stdout("xclip", &["-selection", "clipboard", "-o", "-t", "TARGETS"])?;
    if has_markdown_mime(&types) || !has_html_mime(&types) {
        return None;
    }
    command_stdout(
        "xclip",
        &["-selection", "clipboard", "-o", "-t", "text/html"],
    )
    .filter(|html| !html.is_empty())
}

fn is_wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty())
}

fn pipe_to_command(program: &str, args: &[&str], input: &str) -> bool {
    let Ok(mut child) = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(input.as_bytes());
    }
    child.wait().is_ok_and(|status| status.success())
}

#[cfg(not(test))]
fn command_stdout(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(not(test))]
fn has_markdown_mime(types: &str) -> bool {
    types.lines().any(|line| {
        let mime = line.trim();
        mime == "text/markdown" || mime == "net.daringfireball.markdown"
    })
}

#[cfg(not(test))]
fn has_html_mime(types: &str) -> bool {
    types.lines().any(|line| line.trim() == "text/html")
}

pub const fn bundle_build() -> Option<String> {
    None
}

pub fn replace_file(original: &Path, replacement: &Path) -> Result<(), String> {
    if let Ok(metadata) = std::fs::metadata(original) {
        let _ = std::fs::set_permissions(replacement, metadata.permissions());
    }
    std::fs::rename(replacement, original).map_err(|error| error.to_string())
}

pub fn reveal_file(path: &Path, cx: &mut gpui_kit::App) {
    cx.reveal_path(path);
}

pub fn open_image_externally(path: PathBuf) {
    std::thread::spawn(move || {
        let _ = Command::new("xdg-open")
            .arg(&path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    });
}
