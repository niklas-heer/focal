//! The menu bar. Items dispatch the same actions as the keyboard shortcuts,
//! which macOS shows beside them.

use gpui_kit::{App, Menu, MenuItem, OsAction, actions};

#[cfg(target_os = "macos")]
use crate::cli_install::{InstallCommand, UninstallCommand};
use crate::editor::{
    Bold, CloseWindow, Copy, CopyHtml, Cut, ExportHtml, ExportPdf, Highlight, InlineCode,
    InsertCodeBlock, InsertLink, InsertMath, InsertTable, Italic, OpenLink, Paste,
    PasteAsPlainText, Print, Quit, Redo, Save, SelectAll, SetHeading, ShowInFinder, Strikethrough,
    ToggleBullets, ToggleFocusMode, ToggleNumbers, ToggleQuote, ToggleTask, Undo,
};
use crate::find_bar::{Find, FindAndReplace, FindNext, FindPrevious};
use crate::settings::{
    BiggerText, DefaultTextSize, Keyboard, OpenSettings, SetKeyboard, Settings, SmallerText,
};
use crate::switcher::{GoToHeading, QuickOpen};
use crate::updates::{CheckForUpdates, OpenReleases};
use crate::windows::{NewWindow, OpenFiles};
use crate::workspace::{
    GoBack, Minimize, ToggleDarkMode, ToggleInfo, ToggleOutline, ToggleSidebar, Zoom,
};

actions!(focal, [AboutFocal, OpenHelp, OpenShortcuts, ReportIssue]);

const REPOSITORY: &str = "https://github.com/niklas-heer/focal";

/// "Check for Updates…" when this Focal can update itself, otherwise a link
/// to the releases.
pub fn update_item(cx: &App) -> (&'static str, MenuItem) {
    if crate::updates::available(cx) {
        let label = "Check for Updates…";
        (label, MenuItem::action(label, CheckForUpdates))
    } else {
        let label = "Focal Releases…";
        (label, MenuItem::action(label, OpenReleases))
    }
}

pub fn init(cx: &mut App) {
    cx.on_action(|_: &AboutFocal, cx| crate::about::open_window(cx));
    cx.on_action(|_: &OpenHelp, cx| crate::welcome::open(cx));
    cx.on_action(|_: &OpenShortcuts, cx| {
        cx.open_url(&format!("{REPOSITORY}#keyboard-shortcuts"));
    });
    cx.on_action(|_: &ReportIssue, cx| cx.open_url(&format!("{REPOSITORY}/issues/new")));
    set_menus(cx);
    // The checkmarks of the editing keys and the style tools follow the
    // settings.
    let checked = |settings: &Settings| {
        (
            settings.keyboard,
            settings.syntax_highlight.clone(),
            settings.style_check,
        )
    };
    let mut shown = checked(cx.global::<Settings>());
    cx.observe_global::<Settings>(move |cx| {
        let now = checked(cx.global::<Settings>());
        if now != shown {
            shown = now;
            set_menus(cx);
        }
    })
    .detach();
}

/// Builds the menu bar, again whenever Open Recent changes.
#[allow(clippy::too_many_lines)]
pub fn set_menus(cx: &mut App) {
    let mut focal_items = vec![
        MenuItem::action("About Focal", AboutFocal),
        update_item(cx).1,
        MenuItem::separator(),
        MenuItem::action("Settings…", OpenSettings),
    ];
    #[cfg(target_os = "macos")]
    {
        focal_items.push(MenuItem::separator());
        focal_items.push(MenuItem::action(
            "Install Command Line Tool…",
            InstallCommand,
        ));
        focal_items.push(MenuItem::action(
            "Uninstall Command Line Tool…",
            UninstallCommand,
        ));
    }
    focal_items.push(MenuItem::separator());
    focal_items.push(MenuItem::action("Quit Focal", Quit));
    cx.set_menus(vec![
        Menu::new("Focal").items(focal_items),
        Menu::new("File").items([
            MenuItem::action("New", NewWindow),
            MenuItem::action("Open…", OpenFiles),
            MenuItem::submenu(crate::recent::menu(cx)),
            MenuItem::separator(),
            MenuItem::action("Save", Save),
            MenuItem::action(crate::platform::REVEAL_LABEL, ShowInFinder),
            MenuItem::action("Export as HTML…", ExportHtml),
            MenuItem::action("Export as PDF…", ExportPdf),
            MenuItem::separator(),
            MenuItem::action("Print…", Print),
            MenuItem::separator(),
            MenuItem::action("Close Window", CloseWindow),
        ]),
        Menu::new("Edit").items([
            MenuItem::os_action("Undo", Undo, OsAction::Undo),
            MenuItem::os_action("Redo", Redo, OsAction::Redo),
            MenuItem::separator(),
            MenuItem::os_action("Cut", Cut, OsAction::Cut),
            MenuItem::os_action("Copy", Copy, OsAction::Copy),
            MenuItem::action("Copy as HTML", CopyHtml),
            MenuItem::os_action("Paste", Paste, OsAction::Paste),
            MenuItem::action("Paste as Plain Text", PasteAsPlainText),
            MenuItem::os_action("Select All", SelectAll, OsAction::SelectAll),
            MenuItem::separator(),
            MenuItem::action("Add Note…", crate::editor::AddNote),
            MenuItem::action("Copy Notes for Agent", crate::editor::CopyNotesForAgent),
            MenuItem::separator(),
            MenuItem::submenu(Menu::new("Find").items([
                MenuItem::action("Find…", Find),
                MenuItem::action("Find and Replace…", FindAndReplace),
                MenuItem::action("Find Next", FindNext),
                MenuItem::action("Find Previous", FindPrevious),
            ])),
            MenuItem::separator(),
            MenuItem::submenu(
                Menu::new("Editing Keys").items(Keyboard::ALL.map(|keyboard| {
                    MenuItem::action(keyboard.name(), SetKeyboard(keyboard))
                        .checked(cx.global::<Settings>().keyboard == keyboard)
                })),
            ),
        ]),
        Menu::new("Format").items([
            MenuItem::action("Bold", Bold),
            MenuItem::action("Italic", Italic),
            MenuItem::action("Strikethrough", Strikethrough),
            MenuItem::action("Highlight", Highlight),
            MenuItem::action("Inline Code", InlineCode),
            MenuItem::action("Link", InsertLink),
            MenuItem::separator(),
            MenuItem::action("Paragraph", SetHeading(0)),
            MenuItem::action("Heading 1", SetHeading(1)),
            MenuItem::action("Heading 2", SetHeading(2)),
            MenuItem::action("Heading 3", SetHeading(3)),
            MenuItem::action("Heading 4", SetHeading(4)),
            MenuItem::action("Heading 5", SetHeading(5)),
            MenuItem::action("Heading 6", SetHeading(6)),
            MenuItem::separator(),
            MenuItem::action("Bulleted List", ToggleBullets),
            MenuItem::action("Numbered List", ToggleNumbers),
            MenuItem::action("Task", ToggleTask),
            MenuItem::action("Quote", ToggleQuote),
            MenuItem::separator(),
            MenuItem::action("Table", InsertTable),
            MenuItem::action("Code Block", InsertCodeBlock),
            MenuItem::action("Math Block", InsertMath),
        ]),
        Menu::new("View").items([
            MenuItem::action("Toggle Sidebar", ToggleSidebar),
            MenuItem::action("Info Panel", ToggleInfo),
            MenuItem::action("Outline", ToggleOutline),
            MenuItem::action("Linked From…", crate::workspace::ShowLinkedFrom),
            MenuItem::action("Notes", crate::workspace::ShowNotes),
            MenuItem::action("Open Notes File", crate::workspace::OpenNotesFile),
            MenuItem::submenu(Menu::new("Changes").items([
                MenuItem::action("Next Change", crate::editor::NextChange),
                MenuItem::action("Previous Change", crate::editor::PreviousChange),
                MenuItem::action("Dismiss Changes", crate::editor::DismissChanges),
                MenuItem::separator(),
                MenuItem::action(
                    "Compare with Last Commit",
                    crate::editor::CompareWithLastCommit,
                ),
            ])),
            MenuItem::action("Recent Files", crate::workspace::ToggleRecent),
            MenuItem::action("Quick Open…", QuickOpen),
            MenuItem::action("Go to Heading…", GoToHeading),
            MenuItem::action("Focus Mode", ToggleFocusMode),
            MenuItem::submenu(
                Menu::new("Syntax Highlight").items(
                    std::iter::once(
                        MenuItem::action("None", crate::settings::ClearSyntaxHighlight)
                            .checked(cx.global::<Settings>().syntax_highlight.is_empty()),
                    )
                    .chain(std::iter::once(MenuItem::separator()))
                    .chain(crate::style::Part::ALL.map(|part| {
                        MenuItem::action(part.name(), crate::settings::ToggleSyntaxPart(part))
                            .checked(cx.global::<Settings>().syntax_highlight.contains(&part))
                    })),
                ),
            ),
            MenuItem::action("Style Check", crate::settings::ToggleStyleCheck)
                .checked(cx.global::<Settings>().style_check),
            MenuItem::separator(),
            MenuItem::action("Toggle Dark Mode", ToggleDarkMode),
            MenuItem::separator(),
            MenuItem::action("Bigger Text", BiggerText),
            MenuItem::action("Smaller Text", SmallerText),
            MenuItem::action("Default Text Size", DefaultTextSize),
            MenuItem::separator(),
            MenuItem::action("Open Link", OpenLink),
            MenuItem::action("View Image", crate::editor::ViewImage),
            MenuItem::action("Back", GoBack),
        ]),
        window_menu(),
        help_menu(),
    ]);
}

fn window_menu() -> Menu {
    Menu::new("Window").items([
        MenuItem::action("Minimize", Minimize),
        MenuItem::action("Zoom", Zoom),
    ])
}

fn help_menu() -> Menu {
    Menu::new("Help").items([
        MenuItem::action("Focal Help", OpenHelp),
        MenuItem::action("Editing Keys", crate::workspace::ShowEditingKeys),
        MenuItem::action("Keyboard Shortcuts Online", OpenShortcuts),
        MenuItem::separator(),
        MenuItem::action("Report an Issue…", ReportIssue),
    ])
}
