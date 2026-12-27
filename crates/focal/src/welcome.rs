//! The Welcome document: what the first launch shows, and what Help ▸ Focal
//! Help opens. It is `examples/welcome.md`, compiled into the app, so it
//! works offline and needs no file beside the app.

use gpui_kit::App;

use crate::instance::Request;
use crate::windows;

const TEXT: &str = include_str!("../../../examples/welcome.md");

/// The Welcome text with this system's shortcuts.
pub fn text() -> String {
    if cfg!(target_os = "macos") {
        TEXT.to_owned()
    } else {
        for_linux(TEXT)
    }
}

/// The text is written for the Mac: Linux uses Ctrl for ⌘, and its installer
/// has already put the `focal` command in place.
fn for_linux(text: &str) -> String {
    text.replace("⇧⌘", "Ctrl+Shift+")
        .replace('⌘', "Ctrl+")
        .replace("In Terminal, ", "In a terminal, ")
        .replace(" Settings can install the `focal` command.", "")
}

/// A request for a new untitled document holding the Welcome text.
pub fn request() -> Request {
    Request {
        welcome: true,
        ..Request::default()
    }
}

/// Opens the Welcome document in a new window.
pub fn open(cx: &mut App) {
    windows::open(request(), None, cx);
}

#[cfg(test)]
mod tests {
    use focal_core::analysis::{LineKind, analyze};
    use focal_core::blocks::{DiagramLanguage, diagram_blocks, math_blocks};

    use super::{TEXT, for_linux};

    #[test]
    fn linux_gets_its_own_shortcuts() {
        let text = for_linux(TEXT);
        for mac in ["⌘", "⇧", "⌥", "⌃", "Settings can install"] {
            assert!(!text.contains(mac), "{mac}");
        }
        for linux in [
            "| Bold | Ctrl+B |",
            "Ctrl+1 to Ctrl+6",
            "- Ctrl+Shift+O goes",
            "- Ctrl+, opens",
        ] {
            assert!(text.contains(linux), "{linux}");
        }
    }

    #[test]
    fn the_welcome_document_parses_into_its_blocks() {
        let analysis = analyze(TEXT);
        let headings: Vec<&str> = (0..analysis.line_count())
            .filter(|&line| matches!(analysis.info(line).kind, LineKind::Heading(_)))
            .map(|line| &TEXT[analysis.lines.range(line)])
            .collect();
        assert_eq!(
            headings,
            [
                "# Welcome to Focal",
                "## Try it",
                "## Shortcuts for the basics",
                "## A formula",
                "## A diagram",
                "## Getting around",
            ]
        );
        assert_eq!(analysis.tables.len(), 1, "one small table");
        assert_eq!(math_blocks(&analysis, TEXT).len(), 1, "one formula");
        let diagrams = diagram_blocks(&analysis, TEXT);
        assert_eq!(diagrams.len(), 1, "one diagram");
        assert_eq!(diagrams[0].language, DiagramLanguage::Mermaid);
        assert_eq!(TEXT.matches("- [ ]").count(), 3, "three boxes to tick");
    }
}
