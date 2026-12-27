//! Headless UI tests: the real editor in a test window, driven by key presses,
//! text input and clicks through GPUI Kit's test harness.

use gpui_kit::BorrowAppContext as _;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Bounds, Entity, TestAppContext, Window, WindowBounds,
    WindowOptions, point, px, size,
};

use crate::document::Document;
use crate::editor::{self, Editor};
use crate::settings::Settings;
use crate::workspace::Workspace;

#[cfg(target_os = "macos")]
const DOC_START: &str = "cmd-up";
#[cfg(not(target_os = "macos"))]
const DOC_START: &str = "ctrl-home";

#[cfg(target_os = "macos")]
const DOC_END: &str = "cmd-down";
#[cfg(not(target_os = "macos"))]
const DOC_END: &str = "ctrl-end";

#[cfg(target_os = "macos")]
const LINE_START: &str = "cmd-left";
#[cfg(not(target_os = "macos"))]
const LINE_START: &str = "home";

#[cfg(target_os = "macos")]
const LINE_END: &str = "cmd-right";
#[cfg(not(target_os = "macos"))]
const LINE_END: &str = "end";

#[cfg(target_os = "macos")]
const SELECT_LINE_START: &str = "cmd-shift-left";
#[cfg(not(target_os = "macos"))]
const SELECT_LINE_START: &str = "shift-home";

#[cfg(target_os = "macos")]
const SELECT_LINE_END: &str = "cmd-shift-right";
#[cfg(not(target_os = "macos"))]
const SELECT_LINE_END: &str = "shift-end";

#[cfg(target_os = "macos")]
const DELETE_TO_LINE_START: &str = "cmd-backspace";
#[cfg(not(target_os = "macos"))]
const DELETE_TO_LINE_START: &str = "ctrl-shift-backspace";

#[cfg(target_os = "macos")]
const TOGGLE_SIDEBAR: &str = "ctrl-cmd-s";
#[cfg(not(target_os = "macos"))]
const TOGGLE_SIDEBAR: &str = "ctrl-alt-s";

pub fn open_workspace(cx: &mut TestAppContext, text: &str) -> (AnyWindowHandle, Entity<Workspace>) {
    open_document(cx, Document::untitled(), text)
}

/// A window showing `document`, whose text is `text`.
pub fn open_document(
    cx: &mut TestAppContext,
    document: Document,
    text: &str,
) -> (AnyWindowHandle, Entity<Workspace>) {
    let text = text.to_owned();
    cx.update(|cx| {
        gpui_kit::init(cx);
        editor::bind_keys(cx);
        crate::workspace::bind_keys(cx);
        crate::find_bar::bind_keys(cx);
        crate::viewer::bind_keys(cx);
        // Tests never read or write the user's settings file.
        cx.set_global(Settings::default());
        let bounds = Bounds {
            origin: point(px(0.), px(0.)),
            size: size(px(900.), px(700.)),
        };
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..WindowOptions::default()
        };
        gpui_kit::open_window(options, cx, |window, cx| {
            let workspace = cx.new(|cx| Workspace::new(document, text, window, cx));
            Workspace::focus_editor(&workspace, window, cx);
            workspace
        })
        .expect("open test window")
    })
}

pub fn open_editor(cx: &mut TestAppContext, text: &str) -> (AnyWindowHandle, Entity<Editor>) {
    let (window, workspace) = open_workspace(cx, text);
    let editor = workspace.read_with(cx, |workspace, _| workspace.editor().clone());
    (window, editor)
}

/// Renders a frame, then runs `f` with the window.
pub fn act(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    f: impl FnOnce(&mut Window, &mut App),
) {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        f(window, cx);
    })
    .expect("window is open");
}

#[gpui_kit::test]
fn typing_inserts_at_the_caret(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "Hello");
    act(cx, window, |window, cx| {
        window.press(DOC_END, cx);
        window.input(" world", cx);
    });
    editor.read_with(cx, |editor, _| {
        assert_eq!(editor.text(), "Hello world");
        assert_eq!(
            editor.selection(),
            11..11,
            "the caret follows the typed text"
        );
    });
}

#[gpui_kit::test]
fn return_continues_a_list(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "- one");
    act(cx, window, |window, cx| {
        window.press(DOC_END, cx);
        window.press("enter", cx);
        window.input("two", cx);
    });
    editor.read_with(cx, |editor, _| assert_eq!(editor.text(), "- one\n- two"));
}

#[gpui_kit::test]
fn clicking_a_checkbox_toggles_the_task(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "- [ ] buy milk\n- [x] done");
    act(cx, window, |window, cx| window.click(("task", 0usize), cx));
    editor.read_with(cx, |editor, _| {
        assert_eq!(editor.text(), "- [x] buy milk\n- [x] done");
    });
    act(cx, window, |window, cx| window.click(("task", 1usize), cx));
    editor.read_with(cx, |editor, _| {
        assert_eq!(editor.text(), "- [x] buy milk\n- [ ] done");
    });
}

#[gpui_kit::test]
fn arrow_left_from_an_item_skips_its_marker(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "intro\n- item");
    act(cx, window, |window, cx| {
        window.press(DOC_END, cx);
        window.press(LINE_START, cx);
    });
    editor.read_with(cx, |editor, _| assert_eq!(editor.selection(), 8..8));
    act(cx, window, |window, cx| window.press("left", cx));
    editor.read_with(cx, |editor, _| assert_eq!(editor.selection(), 5..5));
}

#[gpui_kit::test]
fn backspace_at_an_item_start_removes_the_bullet(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "- item");
    act(cx, window, |window, cx| {
        window.press(DOC_END, cx);
        window.press(LINE_START, cx);
        window.press("backspace", cx);
    });
    editor.read_with(cx, |editor, _| assert_eq!(editor.text(), "item"));
}

/// One source line that soft-wraps onto several visual lines in the test window.
fn long_paragraph() -> String {
    "The quick brown fox jumps over the lazy dog while the editor wraps this sentence onto a line of its own. "
        .repeat(6)
        .trim_end()
        .to_owned()
}

/// Opens the long paragraph with the caret six letters into its third visual line.
fn caret_in_third_visual_line(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<Editor>) {
    let (window, editor) = open_editor(cx, &long_paragraph());
    act(cx, window, |window, cx| {
        window.press(DOC_START, cx);
        window.press("down", cx);
        window.press("down", cx);
        for _ in 0..6 {
            window.press("right", cx);
        }
    });
    (window, editor)
}

#[gpui_kit::test]
fn cmd_arrows_act_on_the_visual_line(cx: &mut TestAppContext) {
    let (window, editor) = caret_in_third_visual_line(cx);
    let text = long_paragraph();
    let caret = editor.read_with(cx, |editor, _| editor.selection());
    let at = caret.start;
    assert!(caret.is_empty() && at > 0 && at < text.len(), "{caret:?}");

    act(cx, window, |window, cx| window.press(LINE_START, cx));
    let line_start = editor.read_with(cx, |editor, _| editor.selection().start);
    assert!(
        0 < line_start && line_start < at && text[..line_start].ends_with(' '),
        "⌘← goes to the wrap before the caret's visual line, not the paragraph start: {line_start}"
    );

    // From that start, ⌘→ reaches the end of the same visual line, which lies
    // past the caret and before the next wrap.
    act(cx, window, |window, cx| window.press(LINE_END, cx));
    let line_end = editor.read_with(cx, |editor, _| editor.selection());
    assert!(
        line_end.is_empty()
            && at < line_end.start
            && line_end.start < text.len()
            && text[line_end.start..].starts_with(' '),
        "⌘→ stops before the soft wrap of the caret's visual line: {line_end:?}"
    );

    // And ⌘← from the end comes back to the same start.
    act(cx, window, |window, cx| window.press(LINE_START, cx));
    editor.read_with(cx, |editor, _| {
        assert_eq!(editor.selection(), line_start..line_start);
    });
}

#[gpui_kit::test]
fn shift_cmd_arrows_select_the_visual_line(cx: &mut TestAppContext) {
    let (window, editor) = caret_in_third_visual_line(cx);
    let text = long_paragraph();
    let at = editor.read_with(cx, |editor, _| editor.selection().start);

    act(cx, window, |window, cx| window.press(SELECT_LINE_START, cx));
    let selected = editor.read_with(cx, |editor, _| editor.selection());
    assert!(
        selected.start < at && selected.end == at && text[..selected.start].ends_with(' '),
        "⇧⌘← selects back to the visual line's start: {selected:?}"
    );

    // The anchor stays put, so ⇧⌘→ extends the same selection to the line's end.
    act(cx, window, |window, cx| window.press(SELECT_LINE_END, cx));
    let extended = editor.read_with(cx, |editor, _| editor.selection());
    assert!(
        extended.start == at && at < extended.end && text[extended.end..].starts_with(' '),
        "⇧⌘→ extends from the anchor to the line's end: {extended:?}"
    );
}

#[gpui_kit::test]
fn cmd_backspace_deletes_back_to_the_visual_line_start(cx: &mut TestAppContext) {
    let (window, editor) = caret_in_third_visual_line(cx);
    let text = long_paragraph();
    let at = editor.read_with(cx, |editor, _| editor.selection().start);

    act(cx, window, |window, cx| {
        window.press(DELETE_TO_LINE_START, cx);
    });
    let (after, caret) = editor.read_with(cx, |editor, _| {
        (editor.text().to_owned(), editor.selection())
    });
    let removed = text.len() - after.len();
    let line_start = at - removed;
    assert!(
        0 < line_start && text[..line_start].ends_with(' '),
        "⌘⌫ removes only back to the wrap: {removed} bytes"
    );
    assert_eq!(after, format!("{}{}", &text[..line_start], &text[at..]));
    assert_eq!(caret, line_start..line_start);
}

#[gpui_kit::test]
fn cmd_backspace_at_a_visual_line_start_is_a_backspace(cx: &mut TestAppContext) {
    let (window, editor) = caret_in_third_visual_line(cx);
    let text = long_paragraph();
    act(cx, window, |window, cx| window.press(LINE_START, cx));
    let line_start = editor.read_with(cx, |editor, _| editor.selection().start);

    act(cx, window, |window, cx| {
        window.press(DELETE_TO_LINE_START, cx);
    });
    editor.read_with(cx, |editor, _| {
        // The space that wrapped the line above goes; nothing else does.
        assert_eq!(
            editor.text(),
            format!("{}{}", &text[..line_start - 1], &text[line_start..])
        );
        assert_eq!(editor.selection(), line_start - 1..line_start - 1);
    });
}

#[gpui_kit::test]
fn cmd_left_on_a_list_items_first_line_stops_after_the_marker(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, &format!("- {}", long_paragraph()));
    act(cx, window, |window, cx| {
        window.press(DOC_START, cx);
        window.press(LINE_END, cx);
    });
    let end = editor.read_with(cx, |editor, _| editor.selection().start);
    assert!(end > 2, "⌘→ leaves the marker behind: {end}");

    act(cx, window, |window, cx| window.press(LINE_START, cx));
    editor.read_with(cx, |editor, _| assert_eq!(editor.selection(), 2..2));
}

#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn home_still_goes_to_the_source_line_start(cx: &mut TestAppContext) {
    let (window, editor) = caret_in_third_visual_line(cx);
    act(cx, window, |window, cx| window.press("home", cx));
    editor.read_with(cx, |editor, _| assert_eq!(editor.selection(), 0..0));
}

#[gpui_kit::test]
fn tab_and_shift_tab_change_the_list_level(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "- a\n- b");
    act(cx, window, |window, cx| {
        window.press(DOC_END, cx);
        window.press("tab", cx);
    });
    editor.read_with(cx, |editor, _| assert_eq!(editor.text(), "- a\n  - b"));
    act(cx, window, |window, cx| window.press("shift-tab", cx));
    editor.read_with(cx, |editor, _| assert_eq!(editor.text(), "- a\n- b"));
}

#[gpui_kit::test]
fn down_into_a_table_edits_its_first_cell(cx: &mut TestAppContext) {
    let text = "before\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\nafter";
    let (window, editor) = open_editor(cx, text);
    act(cx, window, |window, cx| {
        window.press("down", cx);
        window.press("down", cx);
    });
    act(cx, window, |window, cx| window.input("x", cx));
    editor.read_with(cx, |editor, _| {
        assert!(editor.text().contains("| ax  | b   |"), "{}", editor.text());
    });
}

#[gpui_kit::test]
fn undo_restores_text_after_list_editing(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "- a");
    act(cx, window, |window, cx| {
        window.press(DOC_END, cx);
        window.press("enter", cx);
        window.input("b", cx);
        window.press("secondary-z", cx);
        window.press("secondary-z", cx);
    });
    editor.read_with(cx, |editor, _| assert_eq!(editor.text(), "- a"));
}

fn click_cell(window: &mut Window, cx: &mut App, table: usize, row: usize, column: usize) {
    window
        .within(("table", table))
        .within(("row", row))
        .click(("cell", column), cx);
}

#[gpui_kit::test]
fn typing_in_a_cell_rewrites_the_table_aligned(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "| a | b |\n|---|---|\n| 1 | 2 |\n");
    act(cx, window, |window, cx| {
        click_cell(window, cx, 0, 1, 1);
        window.press("secondary-a", cx);
        window.input("wide value", cx);
    });
    editor.read_with(cx, |editor, _| {
        assert_eq!(
            editor.text(),
            "| a   | b          |\n| --- | ---------- |\n| 1   | wide value |\n"
        );
    });
}

#[gpui_kit::test]
fn one_undo_restores_the_table_after_a_cell_edit(cx: &mut TestAppContext) {
    let text = "| a | b |\n|---|---|\n| 1 | 2 |\n";
    let (window, editor) = open_editor(cx, text);
    act(cx, window, |window, cx| {
        click_cell(window, cx, 0, 1, 0);
        window.input("0", cx);
        window.press("escape", cx);
        window.press("secondary-z", cx);
    });
    editor.read_with(cx, |editor, _| assert_eq!(editor.text(), text));
}

#[gpui_kit::test]
fn tables_never_show_their_source(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "above\n\n| a |\n|---|\n| 1 |\n");
    act(cx, window, |window, cx| {
        window.press("down", cx);
        window.press("down", cx);
        assert!(
            window.try_find(("table", 0usize)).is_some(),
            "the grid is still drawn"
        );
    });
    let _ = editor;
}

#[gpui_kit::test]
fn tab_and_return_move_through_cells_and_add_rows(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "| a | b |\n|---|---|\n| 1 | 2 |\n");
    // Each step gets its own frame: a newly focused cell's input receives
    // text only once it has been drawn, as it always is between key presses.
    act(cx, window, |window, cx| {
        click_cell(window, cx, 0, 1, 0);
        window.press("tab", cx);
    });
    act(cx, window, |window, cx| window.press("secondary-a", cx));
    act(cx, window, |window, cx| {
        window.input("B", cx);
        window.press("enter", cx);
    });
    act(cx, window, |window, cx| window.input("new", cx));
    editor.read_with(cx, |editor, _| {
        assert_eq!(
            editor.text(),
            "| a   | b   |\n| --- | --- |\n| 1   | B   |\n|     | new |\n"
        );
    });
}

#[gpui_kit::test]
fn arrows_enter_and_leave_the_grid(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "above\n\n| a |\n|---|\n| 1 |\n\nbelow");
    act(cx, window, |window, cx| {
        window.press("down", cx);
        window.press("down", cx);
    });
    act(cx, window, |window, cx| window.input("h", cx));
    editor.read_with(cx, |editor, _| {
        assert!(editor.text().contains("| ah  |"), "{}", editor.text());
    });
    act(cx, window, |window, cx| window.press("down", cx));
    act(cx, window, |window, cx| window.press("down", cx));
    act(cx, window, |window, cx| window.input("!", cx));
    // ↓ from the last row leaves to the start of the line after the table.
    editor.read_with(cx, |editor, _| {
        assert_eq!(
            editor.text(),
            "above\n\n| ah  |\n| --- |\n| 1   |\n!\nbelow"
        );
    });
}

fn table_op(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    row: usize,
    column: usize,
    op: crate::grid::TableOpKind,
) {
    act(cx, window, |window, cx| {
        window.dispatch_action(
            Box::new(crate::grid::TableOp {
                table: 0,
                row,
                column,
                op,
            }),
            cx,
        );
    });
}

#[gpui_kit::test]
fn row_and_column_operations_rewrite_the_table(cx: &mut TestAppContext) {
    use crate::grid::TableOpKind::*;
    let (window, editor) = open_editor(cx, "| a | b |\n|---|---|\n| 1 | 2 |\n");
    act(cx, window, |window, cx| click_cell(window, cx, 0, 1, 0));
    table_op(cx, window, 1, 0, InsertRowBelow);
    table_op(cx, window, 1, 1, InsertColumnRight);
    table_op(cx, window, 1, 0, AlignRight);
    editor.read_with(cx, |editor, _| {
        assert_eq!(
            editor.text(),
            "|   a | b   |     |\n| --: | --- | --- |\n|   1 | 2   |     |\n|     |     |     |\n"
        );
    });
    table_op(cx, window, 2, 2, DeleteColumn);
    table_op(cx, window, 2, 0, DeleteRow);
    editor.read_with(cx, |editor, _| {
        assert_eq!(
            editor.text(),
            "|   a | b   |\n| --: | --- |\n|   1 | 2   |\n"
        );
    });
}

#[gpui_kit::test]
fn edit_as_markdown_shows_the_source_until_the_caret_leaves(cx: &mut TestAppContext) {
    use crate::grid::TableOpKind::*;
    let (window, editor) = open_editor(cx, "| a |\n|---|\n| 1 |\n\nafter");
    table_op(cx, window, 0, 0, EditAsMarkdown);
    act(cx, window, |window, cx| {
        assert!(
            window.try_find(("table", 0usize)).is_none(),
            "shown as source"
        );
        window.input("x", cx);
    });
    editor.read_with(cx, |editor, _| assert!(editor.text().starts_with("x| a |")));
}

#[gpui_kit::test]
fn dragging_a_row_handle_moves_the_row(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "| h |\n|---|\n| 1 |\n| 2 |\n| 3 |\n");
    // The handles show while the pointer is over the table.
    act(cx, window, |window, cx| window.hover(("table", 0usize), cx));
    act(cx, window, |window, cx| {
        window.within(("table", 0usize)).drag_to(
            ("row-handle", 3usize),
            ("row-handle", 1usize),
            cx,
        );
    });
    editor.read_with(cx, |editor, _| {
        assert_eq!(
            editor.text(),
            "| h   |\n| --- |\n| 3   |\n| 1   |\n| 2   |\n"
        );
    });
}

#[gpui_kit::test]
fn jumping_to_the_end_of_a_long_document_shows_the_caret(cx: &mut TestAppContext) {
    let text = "Line\n\n".repeat(400);
    let (window, editor) = open_editor(cx, &text);
    act(cx, window, |window, cx| window.press(DOC_END, cx));
    // Rows below the viewport are measured only as they are laid out.
    for _ in 0..3 {
        act(cx, window, |_, _| {});
    }
    editor.read_with(cx, |editor, _| {
        let bounds = editor
            .head_row_bounds()
            .expect("the caret's row is laid out");
        assert!(
            bounds.bottom() <= px(700.),
            "the caret's row ends at {:?}, below the window",
            bounds.bottom()
        );
    });
}

#[gpui_kit::test]
fn dragging_a_column_handle_moves_the_column(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "> | Key | Action |\n> |:--|:--|\n> | z | undo |\n");
    act(cx, window, |window, cx| window.hover(("table", 0usize), cx));
    act(cx, window, |window, cx| {
        window
            .within(("table", 0usize))
            .within(("row", 0usize))
            .drag_to(("column-handle", 1usize), ("cell", 0usize), cx);
    });
    act(cx, window, |_, _| {});
    editor.read_with(cx, |editor, _| {
        assert_eq!(
            editor.text(),
            "> | Action | Key |\n> | :----- | :-- |\n> | undo   | z   |\n"
        );
    });
}

#[gpui_kit::test]
fn pressing_a_drag_handle_does_not_edit_a_cell(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "| a | b |\n|---|---|\n| 1 | 2 |\n");
    act(cx, window, |window, cx| window.hover(("table", 0usize), cx));
    act(cx, window, |window, cx| {
        window
            .within(("table", 0usize))
            .click(("column-handle", 1usize), cx);
    });
    act(cx, window, |window, cx| {
        window
            .within(("table", 0usize))
            .click(("row-handle", 1usize), cx);
    });
    editor.read_with(cx, |editor, _| assert_eq!(editor.editing_cell(), None));
}

#[gpui_kit::test]
fn undo_in_a_focused_cell_restores_the_table(cx: &mut TestAppContext) {
    let text = "| a | b |\n|---|---|\n| 1 | 2 |\n";
    let (window, editor) = open_editor(cx, text);
    act(cx, window, |window, cx| click_cell(window, cx, 0, 1, 0));
    act(cx, window, |window, cx| window.input("0", cx));
    act(cx, window, |_, _| {});
    editor.read_with(cx, |editor, _| {
        assert_eq!(
            editor.text(),
            "| a   | b   |\n| --- | --- |\n| 10  | 2   |\n"
        );
    });
    act(cx, window, |window, cx| window.press("secondary-z", cx));
    act(cx, window, |_, _| {});
    editor.read_with(cx, |editor, _| assert_eq!(editor.text(), text));
}

fn cell_bounds(
    window: &mut Window,
    table: usize,
    row: usize,
    column: usize,
) -> Bounds<gpui_kit::Pixels> {
    window
        .within(("table", table))
        .within(("row", row))
        .find(("cell", column))
        .bounds()
}

#[gpui_kit::test]
fn tab_into_a_hidden_cell_scrolls_it_into_view(cx: &mut TestAppContext) {
    let cell = "a long cell that takes up space";
    let row = |text: &str| format!("|{}\n", format!(" {text} |").repeat(8));
    let wide = format!("{}{}{}", row("h"), "|---".repeat(8) + "|\n", row(cell));
    // A table drawn before the edited one must not take its reveal.
    let text = format!("| a |\n|---|\n| 1 |\n\n{wide}");
    let (window, _) = open_editor(cx, &text);
    act(cx, window, |window, cx| click_cell(window, cx, 1, 1, 0));
    for _ in 0..7 {
        act(cx, window, |window, cx| window.press("tab", cx));
    }
    act(cx, window, |_, _| {});
    act(cx, window, |window, _| {
        let frame = window.find(("table-scroll", 1usize)).bounds();
        let cell = cell_bounds(window, 1, 1, 7);
        assert!(
            cell.left() >= frame.left() && cell.right() <= frame.right(),
            "the edited cell {cell:?} is inside the table's frame {frame:?}"
        );
    });
}

#[gpui_kit::test]
fn the_workspace_focuses_its_editor(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace(cx, "text");
    act(cx, window, |window, cx| {
        let editor = workspace.read(cx).editor().clone();
        assert!(editor.read(cx).focus_handle.is_focused(window));
    });
}

fn bar_shown(window: &mut Window) -> bool {
    window
        .try_find("bottom-bar")
        .is_some_and(|bar| bar.visible())
}

#[gpui_kit::test]
fn the_bar_shows_near_the_bottom_and_hides_while_typing(cx: &mut TestAppContext) {
    let (window, _) = open_workspace(cx, "text");
    act(cx, window, |window, _| {
        assert!(!bar_shown(window), "hidden at first");
    });
    act(cx, window, |window, cx| window.hover("bar-zone", cx));
    act(cx, window, |window, _| {
        assert!(bar_shown(window), "the pointer is near the bottom");
    });
    act(cx, window, |window, cx| window.input("x", cx));
    act(cx, window, |window, _| {
        assert!(!bar_shown(window), "typing hides it");
    });
}

#[gpui_kit::test]
fn bar_buttons_format_the_selection(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace(cx, "word");
    act(cx, window, |window, cx| window.press("secondary-a", cx));
    act(cx, window, |window, cx| window.hover("bar-zone", cx));
    act(cx, window, |window, cx| window.click("bar-bold", cx));
    act(cx, window, |window, cx| window.click("bar-quote", cx));
    let editor = workspace.read_with(cx, |w, _| w.editor().clone());
    editor.read_with(cx, |editor, _| assert_eq!(editor.text(), "> **word**"));
}

#[gpui_kit::test]
fn heading_keys_and_the_word_count(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "two words");
    act(cx, window, |window, cx| window.press("secondary-2", cx));
    editor.read_with(cx, |editor, _| {
        assert_eq!(editor.text(), "## two words");
        let state = editor.bar_state();
        assert_eq!((state.heading, state.words, state.minutes), (2, 2, 1));
    });
    act(cx, window, |window, cx| window.press("secondary-0", cx));
    editor.read_with(cx, |editor, _| assert_eq!(editor.text(), "two words"));
}

fn set_settings(cx: &mut TestAppContext, change: impl FnOnce(&mut Settings)) {
    cx.update(|cx| {
        cx.update_global::<Settings, _>(|settings, _| change(settings));
    });
}

#[gpui_kit::test]
fn focus_mode_keeps_the_caret_sentence_or_paragraph(cx: &mut TestAppContext) {
    let text = "One. Two. Three.\n\nNext paragraph.";
    let (window, editor) = open_editor(cx, text);
    set_settings(cx, |s| s.focus_unit = crate::settings::FocusUnit::Sentence);
    editor.update(cx, |editor, cx| editor.move_to(6, cx));
    act(cx, window, |window, cx| window.press("secondary-d", cx));
    editor.read_with(cx, |editor, _| assert_eq!(editor.focus_range(), Some(5..9)));
    set_settings(cx, |s| s.focus_unit = crate::settings::FocusUnit::Paragraph);
    act(cx, window, |_, _| {});
    editor.read_with(cx, |editor, _| {
        assert_eq!(editor.focus_range(), Some(0..16));
    });
}

#[gpui_kit::test]
fn focus_mode_shows_the_bar_only_when_the_pointer_asks(cx: &mut TestAppContext) {
    let (window, _) = open_workspace(cx, "text");
    act(cx, window, |window, cx| window.hover("bar-zone", cx));
    act(cx, window, |window, _| assert!(bar_shown(window)));
    act(cx, window, |window, cx| window.press("secondary-d", cx));
    act(cx, window, |window, _| {
        assert!(!bar_shown(window), "entering focus mode hides it");
    });
    act(cx, window, |window, cx| window.hover("bar-zone", cx));
    act(cx, window, |window, _| {
        assert!(
            bar_shown(window),
            "the pointer at the bottom brings it back"
        );
    });
}

#[gpui_kit::test]
fn typewriter_scrolling_centers_the_caret_line(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, &"Line\n".repeat(80));
    act(cx, window, |window, cx| window.press("secondary-d", cx));
    act(cx, window, |window, cx| {
        for _ in 0..30 {
            window.press("down", cx);
        }
    });
    for _ in 0..4 {
        act(cx, window, |_, _| {});
    }
    editor.read_with(cx, |editor, _| {
        let row = editor
            .head_row_bounds()
            .expect("the caret's row is laid out");
        let viewport = editor.viewport();
        let offset = (row.center().y - viewport.center().y).abs();
        assert!(
            offset <= px(2.),
            "the caret line is {offset:?} from the center"
        );
    });
}

#[gpui_kit::test]
fn a_cell_edit_in_focus_mode_does_not_scroll(cx: &mut TestAppContext) {
    let text = format!("intro\n\n| a |\n|---|\n| 1 |\n{}", "x\n".repeat(60));
    let (window, editor) = open_editor(cx, &text);
    act(cx, window, |window, cx| window.press("secondary-d", cx));
    for _ in 0..3 {
        act(cx, window, |_, _| {});
    }
    act(cx, window, |window, cx| click_cell(window, cx, 0, 1, 0));
    act(cx, window, |_, _| {});
    let before = editor.read_with(cx, |editor, _| editor.scroll_top());
    act(cx, window, |window, cx| window.input("2", cx));
    for _ in 0..3 {
        act(cx, window, |_, _| {});
    }
    editor.read_with(cx, |editor, _| {
        assert!(editor.text().contains("| 12  |"), "the cell was edited");
        assert_eq!(editor.scroll_top(), before);
    });
}

#[gpui_kit::test]
fn sentence_focus_stops_at_a_list_item(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "- one two\n- three four");
    set_settings(cx, |s| s.focus_unit = crate::settings::FocusUnit::Sentence);
    editor.update(cx, |editor, cx| editor.move_to(15, cx));
    act(cx, window, |window, cx| window.press("secondary-d", cx));
    editor.read_with(cx, |editor, _| {
        assert_eq!(editor.focus_range(), Some(12..22));
    });
}

fn open_folder(
    cx: &mut TestAppContext,
    root: &std::path::Path,
) -> (AnyWindowHandle, Entity<Workspace>) {
    let root = root.to_path_buf();
    cx.update(|cx| {
        gpui_kit::init(cx);
        editor::bind_keys(cx);
        crate::workspace::bind_keys(cx);
        crate::switcher::bind_keys(cx);
        crate::viewer::bind_keys(cx);
        cx.set_global(Settings::default());
        let bounds = Bounds {
            origin: point(px(0.), px(0.)),
            size: size(px(900.), px(700.)),
        };
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..WindowOptions::default()
        };
        gpui_kit::open_window(options, cx, |window, cx| {
            let workspace = cx.new(|cx| Workspace::new_folder(root, window, cx));
            Workspace::focus_editor(&workspace, window, cx);
            workspace
        })
        .expect("open test window")
    })
}

/// A folder with `old.md` and a newer `new.md`.
fn notes_folder(name: &str, new: &str) -> std::path::PathBuf {
    let root = crate::folder::tests::temp_folder(name);
    std::fs::write(root.join("old.md"), "old text").unwrap();
    std::fs::write(root.join("new.md"), new).unwrap();
    let past = std::time::SystemTime::now() - std::time::Duration::from_hours(1);
    std::fs::File::options()
        .write(true)
        .open(root.join("old.md"))
        .unwrap()
        .set_modified(past)
        .unwrap();
    root
}

fn current_title(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> String {
    workspace.read_with(cx, |w, cx| w.editor().read(cx).title())
}

#[gpui_kit::test]
fn a_folder_opens_its_newest_file(cx: &mut TestAppContext) {
    let root = notes_folder("newest", "new text");
    let (_, workspace) = open_folder(cx, &root);
    assert_eq!(current_title(cx, &workspace), "new.md");
}

#[gpui_kit::test]
fn an_empty_folder_opens_untitled(cx: &mut TestAppContext) {
    let root = crate::folder::tests::temp_folder("empty");
    let (_, workspace) = open_folder(cx, &root);
    assert_eq!(current_title(cx, &workspace), "Untitled.md");
}

#[gpui_kit::test]
fn the_sidebar_opens_files_and_saves_the_current_one(cx: &mut TestAppContext) {
    let root = notes_folder("sidebar", "new text");
    let (window, workspace) = open_folder(cx, &root);
    act(cx, window, |window, _| {
        assert!(window.try_find("sidebar").is_none(), "collapsed");
    });
    act(cx, window, |window, cx| {
        window.press(DOC_END, cx);
        window.input("!", cx);
        window.press(TOGGLE_SIDEBAR, cx);
    });
    act(cx, window, |window, cx| window.click(("file", 1usize), cx));
    assert_eq!(current_title(cx, &workspace), "old.md");
    assert_eq!(
        std::fs::read_to_string(root.join("new.md")).unwrap(),
        "new text!"
    );
}

#[gpui_kit::test]
fn a_single_file_lists_the_markdown_files_beside_it(cx: &mut TestAppContext) {
    let root = notes_folder("beside", "new text");
    std::fs::create_dir_all(root.join("sub")).unwrap();
    std::fs::write(root.join("sub/deep.md"), "deep").unwrap();
    let (document, text) = Document::open(root.join("new.md")).unwrap();
    let (window, workspace) = open_document(cx, document, &text);
    act(cx, window, |window, cx| window.press(TOGGLE_SIDEBAR, cx));
    act(cx, window, |window, _| {
        assert!(window.try_find("sidebar").is_some(), "the sidebar opens");
        assert!(window.try_find(("file", 1usize)).is_some());
        assert!(
            window.try_find(("file", 2usize)).is_none(),
            "subfolders are left out"
        );
    });
    act(cx, window, |window, cx| window.click(("file", 1usize), cx));
    assert_eq!(current_title(cx, &workspace), "old.md");
    workspace.read_with(cx, |workspace, cx| {
        assert!(
            !workspace.shows(&root, cx),
            "the window does not stand for the folder"
        );
    });
}

#[gpui_kit::test]
fn an_untitled_document_has_no_sidebar(cx: &mut TestAppContext) {
    let (window, _) = open_workspace(cx, "text");
    act(cx, window, |window, cx| window.press(TOGGLE_SIDEBAR, cx));
    act(cx, window, |window, _| {
        assert!(window.try_find("sidebar").is_none());
    });
}

#[gpui_kit::test]
fn switching_files_writes_an_open_cell_into_its_own_file(cx: &mut TestAppContext) {
    let root = notes_folder("cell", "| a |\n|---|\n| 1 |\n");
    let (window, workspace) = open_folder(cx, &root);
    act(cx, window, |window, cx| click_cell(window, cx, 0, 1, 0));
    act(cx, window, |window, cx| window.input("Z", cx));
    act(cx, window, |window, cx| {
        window.dispatch_action(Box::new(crate::workspace::ToggleSidebar), cx);
    });
    act(cx, window, |window, cx| window.click(("file", 1usize), cx));
    assert_eq!(current_title(cx, &workspace), "old.md");
    assert!(
        std::fs::read_to_string(root.join("new.md"))
            .unwrap()
            .contains("1Z")
    );
    assert_eq!(
        std::fs::read_to_string(root.join("old.md")).unwrap(),
        "old text"
    );
}

#[gpui_kit::test]
fn focus_mode_hides_the_sidebar(cx: &mut TestAppContext) {
    let root = notes_folder("focus-sidebar", "text");
    let (window, _) = open_folder(cx, &root);
    act(cx, window, |window, cx| window.press(TOGGLE_SIDEBAR, cx));
    act(cx, window, |window, _| {
        assert!(window.try_find("sidebar").is_some());
    });
    act(cx, window, |window, cx| window.press("secondary-d", cx));
    act(cx, window, |window, _| {
        assert!(window.try_find("sidebar").is_none());
    });
}

fn switcher_open(window: &mut Window) -> bool {
    window.try_find("switcher").is_some()
}

#[gpui_kit::test]
fn the_quick_switcher_finds_and_opens_a_file(cx: &mut TestAppContext) {
    let root = notes_folder("switcher", "new text");
    std::fs::write(root.join("design.md"), "design text").unwrap();
    let (window, workspace) = open_folder(cx, &root);
    act(cx, window, |window, cx| window.press("secondary-p", cx));
    act(cx, window, |window, _| assert!(switcher_open(window)));
    act(cx, window, |window, cx| window.input("dsg", cx));
    act(cx, window, |_, _| {});
    act(cx, window, |window, _| {
        let first = window.find(("switch-result", 0usize));
        assert_eq!(first.label(), Some("design.md"));
    });
    act(cx, window, |window, cx| window.press("enter", cx));
    act(cx, window, |window, _| assert!(!switcher_open(window)));
    assert_eq!(current_title(cx, &workspace), "design.md");
}

#[gpui_kit::test]
fn arrows_choose_and_escape_closes_the_switcher(cx: &mut TestAppContext) {
    let root = notes_folder("switcher-keys", "new text");
    let (window, workspace) = open_folder(cx, &root);
    act(cx, window, |window, cx| window.press("secondary-p", cx));
    act(cx, window, |window, cx| window.press("down", cx));
    act(cx, window, |window, cx| window.press("enter", cx));
    // With no query the newest file comes first, so down picks the older one.
    assert_eq!(current_title(cx, &workspace), "old.md");
    act(cx, window, |window, cx| window.press("secondary-p", cx));
    act(cx, window, |window, cx| window.press("escape", cx));
    act(cx, window, |window, cx| {
        assert!(!switcher_open(window));
        let editor = workspace.read(cx).editor().clone();
        assert!(
            editor.read(cx).focus_handle.is_focused(window),
            "the editor has focus again"
        );
    });
}

#[gpui_kit::test]
fn focus_mode_dims_tables_outside_the_caret_paragraph(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "text\n\n| a |\n|---|\n| 1 |\n");
    editor.read_with(cx, |editor, _| assert!(!editor.table_dimmed(0)));
    act(cx, window, |window, cx| window.press("secondary-d", cx));
    editor.read_with(cx, |editor, _| assert!(editor.table_dimmed(0)));
}

#[gpui_kit::test]
fn focus_mode_dims_diagrams_outside_the_caret_paragraph(cx: &mut TestAppContext) {
    let text = "# Plan\n\nWe ship.\n\n- [ ] Freeze\n\n```mermaid\nflowchart LR\n  Freeze --> Staging --> Release\n```\n";
    let (window, editor) = open_editor(cx, text);
    let diagram = 6..10;
    editor.update(cx, |e, cx| e.move_to(text.find("ship").unwrap(), cx));
    act(cx, window, |window, _| {
        assert!(window.try_find(("diagram-island", 6usize)).is_some());
    });
    editor.read_with(cx, |e, _| {
        assert!(!e.block_dimmed(&diagram), "not in focus mode");
    });
    act(cx, window, |window, cx| window.press("secondary-d", cx));
    editor.read_with(cx, |e, _| {
        assert!(e.block_dimmed(&diagram), "faded with the text");
    });
    editor.update(cx, |e, cx| e.move_to(text.find("Staging").unwrap(), cx));
    act(cx, window, |window, _| {
        assert!(window.try_find(("diagram-preview", 6usize)).is_some());
    });
    editor.read_with(cx, |e, _| {
        assert!(!e.block_dimmed(&diagram), "being written");
    });
}

#[gpui_kit::test]
fn a_larger_text_size_makes_lines_taller(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "text");
    act(cx, window, |_, _| {});
    let medium = editor.read_with(cx, |e, _| e.head_row_bounds().unwrap().size.height);
    set_settings(cx, |s| s.text_size = crate::settings::TextSize::Huge);
    act(cx, window, |_, _| {});
    act(cx, window, |_, _| {});
    let huge = editor.read_with(cx, |e, _| e.head_row_bounds().unwrap().size.height);
    assert!(huge > medium + px(4.), "{medium:?} grew to {huge:?}");
}

#[gpui_kit::test]
fn a_folder_whose_newest_file_is_latin1_opens_it(cx: &mut TestAppContext) {
    let root = crate::folder::tests::temp_folder("latin1");
    std::fs::write(root.join("latin1.md"), b"caf\xe9").unwrap();
    let (_, workspace) = open_folder(cx, &root);
    assert_eq!(current_title(cx, &workspace), "latin1.md");
    workspace.read_with(cx, |w, cx| {
        let editor = w.editor().read(cx);
        assert_eq!(editor.text(), "café");
        assert!(
            editor
                .bar_state()
                .storage
                .is_some_and(|storage| storage.contains("Windows-1252"))
        );
    });
}

#[gpui_kit::test]
fn a_folder_whose_newest_file_cannot_be_read_opens_a_savable_untitled(cx: &mut TestAppContext) {
    use std::os::unix::fs::PermissionsExt as _;
    let root = crate::folder::tests::temp_folder("unreadable");
    let file = root.join("locked.md");
    std::fs::write(&file, "secret").unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o000)).unwrap();
    let (window, workspace) = open_folder(cx, &root);
    assert_eq!(current_title(cx, &workspace), "Untitled.md");
    act(cx, window, |window, _| {
        let banner = window.find("error-banner");
        let label = banner.label().unwrap_or_default();
        assert!(
            label.starts_with("Could not open") && label.contains("locked.md"),
            "{label}"
        );
    });
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
}

#[gpui_kit::test]
fn requests_open_a_window_per_file_and_reuse_open_ones(cx: &mut TestAppContext) {
    use crate::instance::Request;
    let root = notes_folder("windows", "new text");
    cx.update(|cx| {
        gpui_kit::init(cx);
        editor::bind_keys(cx);
        cx.set_global(Settings::default());
        crate::windows::init(cx);
    });
    let open = |cx: &mut TestAppContext, path: std::path::PathBuf| {
        cx.update(|cx| {
            let request = Request {
                path: Some(path),
                ..Request::default()
            };
            crate::windows::open(request, None, cx);
        });
    };
    open(cx, root.join("new.md"));
    open(cx, root.join("old.md"));
    open(cx, root.join("new.md"));
    assert_eq!(
        cx.update(|cx| cx.windows().len()),
        2,
        "an open file is not opened twice"
    );
    open(cx, root.clone());
    assert_eq!(
        cx.update(|cx| cx.windows().len()),
        3,
        "a folder opens its own window"
    );
}

#[gpui_kit::test]
fn without_a_bundle_there_is_no_updater(cx: &mut TestAppContext) {
    cx.update(|cx| {
        cx.set_global(Settings::default());
        crate::updates::init(cx);
        assert!(!crate::updates::available(cx));
        assert_eq!(crate::menus::update_item(cx).0, "Focal Releases…");
    });
}

/// A folder whose newest file, `notes.md`, holds `text`, next to `other.md`.
fn linked_folder(name: &str, text: &str) -> std::path::PathBuf {
    let root = crate::folder::tests::temp_folder(name);
    std::fs::write(root.join("other.md"), "other text").unwrap();
    let past = std::time::SystemTime::now() - std::time::Duration::from_hours(1);
    std::fs::File::options()
        .write(true)
        .open(root.join("other.md"))
        .unwrap()
        .set_modified(past)
        .unwrap();
    std::fs::write(root.join("notes.md"), text).unwrap();
    root
}

fn editor_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Entity<Editor> {
    workspace.read_with(cx, |w, _| w.editor().clone())
}

#[gpui_kit::test]
fn a_wiki_link_opens_its_file_and_back_returns(cx: &mut TestAppContext) {
    let root = linked_folder("wiki", "See [[Other]] now.");
    let (window, workspace) = open_folder(cx, &root);
    let editor = editor_of(cx, &workspace);
    editor.update(cx, |e, cx| e.move_to(7, cx));
    act(cx, window, |window, cx| window.press("secondary-enter", cx));
    assert_eq!(current_title(cx, &workspace), "other.md");
    act(cx, window, |window, cx| window.press("secondary-[", cx));
    assert_eq!(current_title(cx, &workspace), "notes.md");
    let editor = editor_of(cx, &workspace);
    editor.read_with(cx, |e, _| {
        assert_eq!(e.selection(), 7..7, "the caret is back");
    });
    act(cx, window, |window, cx| window.press("secondary-[", cx));
    assert_eq!(
        current_title(cx, &workspace),
        "notes.md",
        "nothing more to go back to"
    );
}

#[gpui_kit::test]
fn an_unresolved_wiki_link_opens_a_new_file(cx: &mut TestAppContext) {
    let root = linked_folder("wiki-new", "Plan [[Next Steps|later]].");
    let (window, workspace) = open_folder(cx, &root);
    editor_of(cx, &workspace).update(cx, |e, cx| e.move_to(8, cx));
    act(cx, window, |window, cx| window.press("secondary-enter", cx));
    assert_eq!(current_title(cx, &workspace), "Next Steps.md");
    let editor = editor_of(cx, &workspace);
    editor.read_with(cx, |e, _| {
        assert_eq!(e.path(), Some(root.join("Next Steps.md").as_path()));
    });
}

#[gpui_kit::test]
fn an_anchor_link_moves_to_its_heading(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "[go](#next-steps)\n\n## Next Steps\n");
    editor.update(cx, |e, cx| e.move_to(2, cx));
    act(cx, window, |window, cx| window.press("secondary-enter", cx));
    editor.read_with(cx, |e, _| assert_eq!(e.selection(), 22..22));
}

/// A folder whose `docs/Design.md` has the headings `Goals` and `Next Steps`,
/// and whose newest file, `notes.md`, holds `links`.
fn folder_with_design(name: &str, links: &str) -> std::path::PathBuf {
    let root = linked_folder(name, links);
    std::fs::create_dir(root.join("docs")).unwrap();
    let design = root.join("docs/Design.md");
    std::fs::write(&design, "# Design\n\n## Goals\n\n## Next Steps\n\nText.\n").unwrap();
    // The newest file opens first; the note with the links must.
    let past = std::time::SystemTime::now() - std::time::Duration::from_hours(2);
    std::fs::File::options()
        .write(true)
        .open(&design)
        .unwrap()
        .set_modified(past)
        .unwrap();
    root
}

#[gpui_kit::test]
fn a_link_to_a_heading_in_another_note_puts_the_caret_on_it(cx: &mut TestAppContext) {
    let links = "See [[Design#Next Steps]] and [goals](docs/Design.md#goals).";
    let root = folder_with_design("heading-links", links);
    let design = "# Design\n\n## Goals\n\n## Next Steps\n\nText.\n";
    let (window, workspace) = open_folder(cx, &root);
    editor_of(cx, &workspace).update(cx, |e, cx| e.move_to(6, cx));
    act(cx, window, |window, cx| window.press("secondary-enter", cx));
    assert_eq!(current_title(cx, &workspace), "Design.md");
    let next_steps = design.find("Next Steps").unwrap();
    editor_of(cx, &workspace).read_with(cx, |e, _| {
        assert_eq!(e.selection(), next_steps..next_steps, "the wiki heading");
    });
    act(cx, window, |window, cx| window.press("secondary-[", cx));
    assert_eq!(current_title(cx, &workspace), "notes.md");
    editor_of(cx, &workspace).read_with(cx, |e, _| {
        assert_eq!(e.selection(), 6..6, "back returns to the link's source");
    });
    let goals_link = links.find("[goals]").unwrap() + 1;
    editor_of(cx, &workspace).update(cx, |e, cx| e.move_to(goals_link, cx));
    act(cx, window, |window, cx| window.press("secondary-enter", cx));
    let goals = design.find("Goals").unwrap();
    editor_of(cx, &workspace).read_with(cx, |e, _| {
        assert_eq!(e.selection(), goals..goals, "the Markdown anchor");
    });
}

#[gpui_kit::test]
fn a_link_to_a_missing_heading_opens_the_note_at_its_start(cx: &mut TestAppContext) {
    let root = folder_with_design("heading-missing", "See [[Design#Nowhere]].");
    let (window, workspace) = open_folder(cx, &root);
    editor_of(cx, &workspace).update(cx, |e, cx| e.move_to(6, cx));
    act(cx, window, |window, cx| window.press("secondary-enter", cx));
    assert_eq!(current_title(cx, &workspace), "Design.md");
    editor_of(cx, &workspace).read_with(cx, |e, _| assert_eq!(e.selection(), 0..0));
}

#[gpui_kit::test]
fn a_wiki_link_to_a_heading_in_this_note_jumps_there_and_back(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "See [[#goals]].\n\n## Goals\n");
    editor.update(cx, |e, cx| e.move_to(6, cx));
    act(cx, window, |window, cx| window.press("secondary-enter", cx));
    editor.read_with(cx, |e, _| assert_eq!(e.selection(), 20..20));
    act(cx, window, |window, cx| window.press("secondary-[", cx));
    editor.read_with(cx, |e, _| assert_eq!(e.selection(), 6..6));
}

#[gpui_kit::test]
fn a_request_with_a_fragment_opens_its_note_at_the_heading(cx: &mut TestAppContext) {
    use crate::instance::Request;
    use focal_core::links::Fragment;
    let root = folder_with_design("heading-request", "notes");
    cx.update(|cx| {
        gpui_kit::init(cx);
        editor::bind_keys(cx);
        cx.set_global(Settings::default());
        crate::windows::init(cx);
        let request = Request {
            path: Some(root.join("docs/Design.md")),
            fragment: Some(Fragment::Slug("next-steps".into())),
            ..Request::default()
        };
        crate::windows::open(request, None, cx);
    });
    let design = "# Design\n\n## Goals\n\n## Next Steps\n\nText.\n";
    let workspace = cx.update(|cx| {
        crate::windows::workspaces(cx)
            .into_iter()
            .find(|w| {
                w.read(cx).editor().read(cx).path() == Some(root.join("docs/Design.md").as_path())
            })
            .expect("a window shows the note")
    });
    editor_of(cx, &workspace).read_with(cx, |e, _| {
        assert_eq!(
            e.selection(),
            design.find("Next Steps").unwrap()..design.find("Next Steps").unwrap()
        );
    });
}

const NOTES: &str = "One[^a] and two[^b].\n\n[^a]: The *first* note.\n";

#[gpui_kit::test]
fn a_footnote_reference_jumps_to_its_note_and_back(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, NOTES);
    editor.update(cx, |e, cx| e.move_to(4, cx));
    act(cx, window, |window, cx| window.press("secondary-enter", cx));
    editor.read_with(cx, |e, _| {
        assert_eq!(e.selection(), 28..28, "at the note's text");
    });
    act(cx, window, |window, cx| window.press("secondary-enter", cx));
    editor.read_with(cx, |e, _| {
        assert_eq!(e.selection(), 28..28, "inside the note, not on its label");
    });
    editor.update(cx, |e, cx| e.move_to(23, cx));
    act(cx, window, |window, cx| window.press("secondary-enter", cx));
    editor.read_with(cx, |e, _| {
        assert_eq!(e.selection(), 3..3, "the label leads to the reference");
    });
    act(cx, window, |window, cx| window.press("secondary-[", cx));
    act(cx, window, |window, cx| window.press("secondary-[", cx));
    editor.read_with(cx, |e, _| assert_eq!(e.selection(), 4..4, "back twice"));
}

#[gpui_kit::test]
fn hovering_a_footnote_previews_it(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, NOTES);
    editor.update(cx, |e, cx| e.preview_footnote_at(Some(4), cx));
    act(cx, window, |window, _| {
        let preview = window.find("footnote-preview");
        assert_eq!(preview.label(), Some("The first note."));
    });
    editor.update(cx, |e, cx| e.preview_footnote_at(Some(16), cx));
    act(cx, window, |window, _| {
        assert!(
            window.try_find("footnote-preview").is_none(),
            "b has no note"
        );
    });
    editor.update(cx, |e, cx| e.move_to(16, cx));
    act(cx, window, |window, cx| window.press("secondary-enter", cx));
    editor.read_with(cx, |e, _| {
        assert_eq!(e.selection(), 16..16, "no jump without a note");
    });
}

const MATTER: &str = "---\ntitle: x\n---\n\nBody\n";

#[gpui_kit::test]
fn front_matter_is_collapsed_with_the_caret_in_the_body(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, MATTER);
    editor.read_with(cx, |e, _| assert_eq!(e.selection(), 18..18, "at the body"));
    act(cx, window, |window, _| {
        assert!(window.try_find("front-matter").is_some());
    });
    act(cx, window, |window, cx| {
        window.press("up", cx);
        window.press("up", cx);
    });
    editor.read_with(cx, |e, _| {
        assert_eq!(e.selection(), 13..13, "on its last line");
    });
    act(cx, window, |window, _| {
        assert!(
            window.try_find("front-matter").is_none(),
            "the source shows"
        );
    });
}

#[gpui_kit::test]
fn clicking_front_matter_shows_its_source(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, MATTER);
    act(cx, window, |window, cx| window.click("front-matter", cx));
    editor.read_with(cx, |e, _| {
        assert_eq!(e.selection(), 4..4, "at the first field");
    });
    act(cx, window, |window, _| {
        assert!(window.try_find("front-matter").is_none());
    });
}

/// A 1×1 transparent PNG.
const PIXEL: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00,
    0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE,
    0x42, 0x60, 0x82,
];

fn image_folder(name: &str, text: &str) -> std::path::PathBuf {
    let root = crate::folder::tests::temp_folder(name);
    std::fs::write(root.join("pixel.png"), PIXEL).unwrap();
    std::fs::write(root.join("notes.md"), text).unwrap();
    root
}

#[gpui_kit::test]
fn an_image_line_shows_the_image(cx: &mut TestAppContext) {
    let root = image_folder("image", "Above\n\n![A pixel](pixel.png)\n");
    let (window, workspace) = open_folder(cx, &root);
    act(cx, window, |window, _| {
        assert!(
            window.try_find(("image-island", 2usize)).is_some(),
            "drawn in place of the line"
        );
    });
    editor_of(cx, &workspace).update(cx, |e, cx| e.move_to(9, cx));
    act(cx, window, |window, _| {
        assert!(
            window.try_find(("image-island", 2usize)).is_none(),
            "the source shows"
        );
        assert!(
            window.try_find(("image-preview", 2usize)).is_some(),
            "with the image below"
        );
    });
}

#[gpui_kit::test]
fn a_missing_image_says_so(cx: &mut TestAppContext) {
    let root = image_folder("image-missing", "![Gone](nowhere.png)\n");
    let (window, _) = open_folder(cx, &root);
    act(cx, window, |window, _| {
        let note = window.find(("image-missing", 0usize));
        assert_eq!(note.label(), Some("Image not found: nowhere.png"));
    });
}

#[gpui_kit::test]
fn display_math_is_an_island_with_a_preview_while_editing(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "Before\n\n$$\nE = mc^2\n$$\n");
    act(cx, window, |window, _| {
        assert!(window.try_find(("math-island", 2usize)).is_some());
    });
    editor.update(cx, |e, cx| e.move_to(12, cx));
    act(cx, window, |window, _| {
        assert!(
            window.try_find(("math-island", 2usize)).is_none(),
            "the source shows"
        );
        assert!(
            window.try_find(("math-preview", 2usize)).is_some(),
            "with a preview"
        );
    });
}

#[gpui_kit::test]
fn a_mermaid_block_is_a_diagram_with_a_preview_while_editing(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "Intro\n\n```mermaid\nflowchart TD\n  A --> B\n```\n");
    act(cx, window, |window, _| {
        assert!(window.try_find(("diagram-island", 2usize)).is_some());
    });
    editor.update(cx, |e, cx| e.move_to(20, cx));
    act(cx, window, |window, _| {
        assert!(
            window.try_find(("diagram-island", 2usize)).is_none(),
            "the source shows"
        );
        assert!(
            window.try_find(("diagram-preview", 2usize)).is_some(),
            "with a preview"
        );
    });
}

// ---- Find and replace ----------------------------------------------------------

fn find(cx: &mut TestAppContext, editor: &Entity<Editor>, query: &str) {
    let query = Some(query.to_owned());
    editor.update(cx, |e, cx| e.set_query(query, cx));
}

#[gpui_kit::test]
fn searching_selects_the_first_match_after_the_caret(cx: &mut TestAppContext) {
    let (_, editor) = open_editor(cx, "cat one\nCat two\ncat three");
    editor.update(cx, |e, cx| e.move_to(3, cx));
    find(cx, &editor, "cat");
    editor.read_with(cx, |e, _| {
        assert_eq!(e.selection(), 8..11);
        assert_eq!(e.find_status(), Some((Some(1), 3)));
    });
}

#[gpui_kit::test]
fn next_and_previous_wrap_around(cx: &mut TestAppContext) {
    let (_, editor) = open_editor(cx, "cat one\ncat two");
    find(cx, &editor, "cat");
    editor.update(cx, |e, cx| e.find_step(true, cx));
    editor.read_with(cx, |e, _| assert_eq!(e.selection(), 8..11));
    editor.update(cx, |e, cx| e.find_step(true, cx));
    editor.read_with(cx, |e, _| {
        assert_eq!(e.selection(), 0..3, "wraps to the first");
    });
    editor.update(cx, |e, cx| e.find_step(false, cx));
    editor.read_with(cx, |e, _| {
        assert_eq!(e.selection(), 8..11, "wraps to the last");
    });
}

#[gpui_kit::test]
fn matches_follow_edits(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "cat one");
    find(cx, &editor, "cat");
    act(cx, window, |window, cx| {
        window.press(DOC_END, cx);
        window.input(" cat", cx);
    });
    editor.read_with(cx, |e, _| assert_eq!(e.find_status(), Some((None, 2))));
}

#[gpui_kit::test]
fn replace_with_the_caret_elsewhere_only_moves_to_a_match(cx: &mut TestAppContext) {
    let (_, editor) = open_editor(cx, "a cat and a cat");
    find(cx, &editor, "cat");
    editor.update(cx, |e, cx| e.move_to(5, cx));
    editor.update(cx, |e, cx| e.replace_current("dog", cx));
    editor.read_with(cx, |e, _| {
        assert_eq!(e.text(), "a cat and a cat", "nothing replaced");
        assert_eq!(e.selection(), 12..15);
    });
    editor.update(cx, |e, cx| e.replace_current("dog", cx));
    editor.read_with(cx, |e, _| {
        assert_eq!(e.text(), "a cat and a dog");
        assert_eq!(e.selection(), 2..5, "the next match is selected");
    });
}

#[gpui_kit::test]
fn replace_all_is_one_undo_step(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "cat, Cat, cat");
    find(cx, &editor, "cat");
    editor.update(cx, |e, cx| e.replace_all("dog", cx));
    editor.read_with(cx, |e, _| {
        assert_eq!(e.text(), "dog, dog, dog");
        assert_eq!(e.find_status(), Some((None, 0)));
    });
    act(cx, window, |window, cx| window.press("secondary-z", cx));
    editor.read_with(cx, |e, _| assert_eq!(e.text(), "cat, Cat, cat"));
}

#[gpui_kit::test]
fn the_find_bar_searches_as_you_type_and_return_finds_the_next(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "cat one\ncat two\ncat three");
    act(cx, window, |window, cx| window.press("secondary-f", cx));
    act(cx, window, |window, _| {
        assert!(window.try_find("find-bar").is_some());
    });
    act(cx, window, |window, cx| window.input("cat", cx));
    act(cx, window, |_, _| {});
    editor.read_with(cx, |e, _| assert_eq!(e.selection(), 0..3));
    act(cx, window, |window, cx| window.press("enter", cx));
    editor.read_with(cx, |e, _| assert_eq!(e.selection(), 8..11));
    act(cx, window, |window, cx| window.press("shift-enter", cx));
    editor.read_with(cx, |e, _| assert_eq!(e.selection(), 0..3));
}

#[gpui_kit::test]
fn escape_closes_the_find_bar_and_find_next_still_works(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "one two one two");
    act(cx, window, |window, cx| window.press("secondary-f", cx));
    act(cx, window, |window, cx| window.input("two", cx));
    act(cx, window, |_, _| {});
    act(cx, window, |window, cx| window.press("escape", cx));
    act(cx, window, |window, cx| {
        assert!(window.try_find("find-bar").is_none());
        assert!(
            editor.read(cx).focus_handle.is_focused(window),
            "the editor has focus"
        );
    });
    editor.read_with(cx, |e, _| {
        assert_eq!(e.selection(), 4..7, "the match stays selected");
        assert_eq!(e.find_status(), None, "matches are no longer highlighted");
    });
    act(cx, window, |window, cx| window.press("secondary-g", cx));
    editor.read_with(cx, |e, _| assert_eq!(e.selection(), 12..15));
}

#[gpui_kit::test]
fn the_find_bar_starts_with_the_selected_text(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "one two one two");
    editor.update(cx, |e, cx| e.select(4..7, cx));
    act(cx, window, |window, cx| window.press("secondary-f", cx));
    act(cx, window, |window, cx| window.press("enter", cx));
    editor.read_with(cx, |e, _| assert_eq!(e.selection(), 12..15));
}

#[gpui_kit::test]
fn replace_all_through_the_find_bar(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "cat, Cat, cat");
    act(cx, window, |window, cx| window.press("secondary-alt-f", cx));
    act(cx, window, |window, cx| window.input("cat", cx));
    act(cx, window, |window, cx| window.click("replace-field", cx));
    act(cx, window, |window, cx| window.input("dog", cx));
    act(cx, window, |window, cx| window.click("replace-all", cx));
    editor.read_with(cx, |e, _| assert_eq!(e.text(), "dog, dog, dog"));
}

// ---- New, Open and closing untitled text ---------------------------------------

#[gpui_kit::test]
fn new_opens_an_untitled_window(cx: &mut TestAppContext) {
    let (window, _) = open_workspace(cx, "text");
    cx.update(|cx| {
        crate::windows::init(cx);
        crate::windows::bind_keys(cx);
    });
    act(cx, window, |window, cx| window.press("secondary-n", cx));
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| cx.windows().len()), 2);
}

#[gpui_kit::test]
fn edited_untitled_text_is_not_closed_without_asking(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "");
    editor.read_with(cx, |e, _| assert!(!e.asks_before_closing()));
    act(cx, window, |window, cx| window.input("draft", cx));
    editor.read_with(cx, |e, _| assert!(e.asks_before_closing()));
    act(cx, window, |window, cx| window.press("secondary-w", cx));
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| cx.windows().len()),
        1,
        "the window stays until the question is answered"
    );
}

#[gpui_kit::test]
fn emptied_untitled_text_closes_without_asking(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "");
    act(cx, window, |window, cx| {
        window.input("x", cx);
        window.press("backspace", cx);
    });
    editor.read_with(cx, |e, _| assert!(!e.asks_before_closing()));
}

#[gpui_kit::test]
fn edits_that_conflict_with_the_disk_are_not_closed_without_asking(cx: &mut TestAppContext) {
    let dir = std::env::temp_dir().join(format!("focal-conflict-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("note.md");
    std::fs::write(&path, "mine").unwrap();
    let (document, text) = Document::open(path.clone()).unwrap();
    let (window, workspace) = open_document(cx, document, &text);
    let editor = workspace.read_with(cx, |w, _| w.editor().clone());
    act(cx, window, |window, cx| {
        window.press(DOC_END, cx);
        window.input(" and more", cx);
    });
    // Another program writes the file before Focal saved the edit.
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(&path, "theirs").unwrap();
    editor.update(cx, |e, cx| e.check_disk(cx));
    editor.read_with(cx, |e, _| assert!(e.asks_before_closing()));
    act(cx, window, |window, cx| window.press("secondary-w", cx));
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| cx.windows().len()), 1, "the window stays");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "theirs");
}

// ---- Go to Heading -------------------------------------------------------------

#[gpui_kit::test]
fn go_to_heading_moves_to_the_chosen_heading_and_back_returns(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "# Intro\n\ntext\n\n## Details\n\nmore\n\n## Summary\n");
    cx.update(crate::switcher::bind_keys);
    act(cx, window, |window, cx| {
        window.press("secondary-shift-o", cx);
    });
    act(cx, window, |window, _| assert!(switcher_open(window)));
    act(cx, window, |window, cx| window.input("summ", cx));
    act(cx, window, |_, _| {});
    act(cx, window, |window, cx| window.press("enter", cx));
    act(cx, window, |window, _| assert!(!switcher_open(window)));
    editor.read_with(cx, |e, _| assert_eq!(e.selection(), 36..36, "at the title"));
    act(cx, window, |window, cx| window.press("secondary-[", cx));
    editor.read_with(cx, |e, _| {
        assert_eq!(e.selection(), 0..0, "back where it was");
    });
}

#[gpui_kit::test]
fn go_to_heading_without_headings_does_nothing(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "no headings here");
    cx.update(crate::switcher::bind_keys);
    act(cx, window, |window, cx| {
        window.press("secondary-shift-o", cx);
    });
    act(cx, window, |window, _| assert!(switcher_open(window)));
    act(cx, window, |window, cx| window.press("enter", cx));
    editor.read_with(cx, |e, _| assert_eq!(e.selection(), 0..0));
}

#[gpui_kit::test]
fn matches_in_table_cells_are_highlighted(cx: &mut TestAppContext) {
    let (_, editor) = open_editor(
        cx,
        "Intro\n\n| Pet | Sound |\n|---|---|\n| cat | meow |\n| dog | woof cat |\n",
    );
    find(cx, &editor, "cat");
    editor.read_with(cx, |e, _| {
        let table = &e.snapshot.analysis.tables[0];
        let cell = table.rows[1][0].clone();
        let line = e.snapshot.analysis.lines.line_of(cell.start);
        let view = focal_core::range_view(&e.snapshot.analysis, e.text(), line, cell.clone(), None);
        assert_eq!(
            e.cell_highlights(&cell, &view),
            [(0..3, true)],
            "the current match"
        );
        let other = table.rows[2][1].clone();
        let line = e.snapshot.analysis.lines.line_of(other.start);
        let view =
            focal_core::range_view(&e.snapshot.analysis, e.text(), line, other.clone(), None);
        assert_eq!(e.cell_highlights(&other, &view), [(5..8, false)]);
    });
    editor.update(cx, |e, cx| e.find_step(true, cx));
    editor.read_with(cx, |e, _| {
        let cell = e.snapshot.analysis.tables[0].rows[2][1].clone();
        let line = e.snapshot.analysis.lines.line_of(cell.start);
        let view = focal_core::range_view(&e.snapshot.analysis, e.text(), line, cell.clone(), None);
        assert_eq!(
            e.cell_highlights(&cell, &view),
            [(5..8, true)],
            "the next match"
        );
    });
}

// ---- Export and copy as HTML ---------------------------------------------------

#[gpui_kit::test]
fn export_as_html_writes_a_page_where_chosen(cx: &mut TestAppContext) {
    let dir = std::env::temp_dir().join(format!("focal-export-ui-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let page = dir.join("out.html");
    let _ = std::fs::remove_file(&page);
    let (window, _) = open_editor(cx, "# Hello\n\nSome *text* and $x^2$.\n");
    act(cx, window, |window, cx| {
        window.press("secondary-shift-e", cx);
    });
    cx.simulate_new_path_selection(|_| Some(page.clone()));
    cx.run_until_parked();
    let html = std::fs::read_to_string(&page).expect("the page was written");
    assert!(
        html.contains("<title>Hello</title>"),
        "named after its heading"
    );
    assert!(html.contains("<em>text</em>") && html.contains(r#"<span class="math"><svg"#));
}

#[gpui_kit::test]
fn copy_as_html_copies_the_selection_as_html_and_markdown(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "Keep **this** part. Not this.");
    editor.update(cx, |e, cx| e.select(0..19, cx));
    act(cx, window, |window, cx| {
        window.press("secondary-alt-shift-c", cx);
    });
    cx.run_until_parked();
    let (html, plain) = crate::platform::copied_html().expect("something was copied");
    assert!(html.contains("<strong>this</strong>"), "{html}");
    assert!(!html.contains("Not this"), "{html}");
    assert_eq!(plain, "Keep **this** part.");
}

// ---- Drafts ----------------------------------------------------------------------

fn drafts_folder(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("focal-drafts-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn drafts_in(dir: &std::path::Path) -> Vec<String> {
    let mut texts: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(Result::ok)
        .map(|entry| std::fs::read_to_string(entry.path()).unwrap())
        .collect();
    texts.sort();
    texts
}

#[gpui_kit::test]
fn untitled_text_is_kept_as_a_draft_until_saved(cx: &mut TestAppContext) {
    let dir = drafts_folder("kept");
    let (window, _) = open_editor(cx, "");
    cx.update(|cx| cx.set_global(crate::drafts::Drafts::in_dir(dir.clone())));
    act(cx, window, |window, cx| window.input("a draft", cx));
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(1));
    cx.run_until_parked();
    assert_eq!(drafts_in(&dir), ["a draft"]);

    let saved = dir.with_extension("saved.md");
    act(cx, window, |window, cx| window.press("secondary-s", cx));
    cx.simulate_new_path_selection(|_| Some(saved.clone()));
    cx.run_until_parked();
    assert_eq!(std::fs::read_to_string(&saved).unwrap(), "a draft");
    assert!(drafts_in(&dir).is_empty(), "the draft goes once saved");
}

#[gpui_kit::test]
fn emptied_untitled_text_leaves_no_draft(cx: &mut TestAppContext) {
    let dir = drafts_folder("emptied");
    let (window, _) = open_editor(cx, "");
    cx.update(|cx| cx.set_global(crate::drafts::Drafts::in_dir(dir.clone())));
    act(cx, window, |window, cx| window.input("x", cx));
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(1));
    cx.run_until_parked();
    act(cx, window, |window, cx| window.press("backspace", cx));
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(1));
    cx.run_until_parked();
    assert!(drafts_in(&dir).is_empty());
}

#[gpui_kit::test]
fn drafts_reopen_as_unsaved_untitled_documents(cx: &mut TestAppContext) {
    let dir = drafts_folder("restore");
    std::fs::write(dir.join("Untitled 1.md"), "left over").unwrap();
    cx.update(|cx| {
        gpui_kit::init(cx);
        editor::bind_keys(cx);
        cx.set_global(Settings::default());
        crate::windows::init(cx);
        cx.set_global(crate::drafts::Drafts::in_dir(dir.clone()));
        crate::drafts::restore(cx);
    });
    cx.run_until_parked();
    let workspaces = cx.update(|cx| crate::windows::workspaces(cx));
    assert_eq!(workspaces.len(), 1);
    workspaces[0].read_with(cx, |w, cx| {
        let editor = w.editor().read(cx);
        assert_eq!(editor.text(), "left over");
        assert!(editor.asks_before_closing(), "a restored draft is unsaved");
    });
}

// ---- Dialects ------------------------------------------------------------------

#[gpui_kit::test]
fn bracket_and_fenced_math_are_islands(cx: &mut TestAppContext) {
    let (window, _) = open_editor(cx, "Intro\n\n\\[\nE = mc^2\n\\]\n\n```math\nx = 1\n```\n");
    act(cx, window, |window, _| {
        assert!(
            window.try_find(("math-island", 2usize)).is_some(),
            "\\[ … \\]"
        );
        assert!(
            window.try_find(("math-island", 6usize)).is_some(),
            "```math"
        );
    });
}

#[gpui_kit::test]
fn an_obsidian_image_embed_is_found_anywhere_in_the_folder(cx: &mut TestAppContext) {
    let root = crate::folder::tests::temp_folder("embed");
    std::fs::create_dir_all(root.join("attachments")).unwrap();
    std::fs::write(root.join("attachments/pixel.png"), PIXEL).unwrap();
    std::fs::write(root.join("notes.md"), "Above\n\n![[pixel.png|40]]\n").unwrap();
    let (window, _) = open_folder(cx, &root);
    act(cx, window, |window, _| {
        assert!(
            window.try_find(("image-island", 2usize)).is_some(),
            "found in attachments/"
        );
    });
}

#[gpui_kit::test]
fn a_table_of_contents_lists_the_headings_and_jumps(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "# Guide\n\n[TOC]\n\n## First\n\n## Second\n");
    act(cx, window, |window, _| {
        assert!(window.try_find(("toc-island", 2usize)).is_some());
    });
    act(cx, window, |window, cx| {
        window.click(("toc-entry", 2usize), cx);
    });
    editor.read_with(cx, |e, _| assert_eq!(e.selection(), 29..29, "at “Second”"));
    act(cx, window, |window, cx| window.press("secondary-[", cx));
    editor.read_with(cx, |e, _| assert_eq!(e.selection(), 0..0, "back"));
}

#[gpui_kit::test]
fn graphviz_svgbob_and_pikchr_blocks_are_diagrams(cx: &mut TestAppContext) {
    let text = "Intro\n\n```dot\ndigraph { a -> b }\n```\n\n```bob\n+--+\n|a |\n+--+\n```\n\n```pikchr\nbox \"x\"\n```\n";
    let (window, _) = open_editor(cx, text);
    act(cx, window, |window, _| {
        for line in [2usize, 6, 12] {
            assert!(
                window.try_find(("diagram-island", line)).is_some(),
                "line {line}"
            );
        }
    });
}

// ---- Folding -------------------------------------------------------------------

fn shows_line(cx: &mut TestAppContext, editor: &Entity<Editor>, line: usize) -> bool {
    editor.read_with(cx, |e, _| {
        e.snapshot.rows.contains(&editor::Row::Line(line))
    })
}

#[gpui_kit::test]
fn a_folded_callout_opens_and_closes_from_its_title(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "Intro\n\n> [!faq]- Why?\n> Hidden answer\n\nAfter\n");
    assert!(!shows_line(cx, &editor, 3), "folded as written");
    act(cx, window, |window, cx| {
        window.click(("fold-toggle", 2usize), cx);
    });
    assert!(shows_line(cx, &editor, 3), "opened");
    act(cx, window, |window, cx| {
        window.click(("fold-toggle", 2usize), cx);
    });
    assert!(!shows_line(cx, &editor, 3), "closed again");
}

#[gpui_kit::test]
fn the_caret_entering_a_folded_body_shows_it(cx: &mut TestAppContext) {
    let text = "Intro\n\n<details>\n<summary>More</summary>\n\nHidden\n\n</details>\n";
    let (_, editor) = open_editor(cx, text);
    assert!(!shows_line(cx, &editor, 5));
    let hidden = text.find("Hidden").unwrap();
    editor.update(cx, |e, cx| e.move_to(hidden, cx));
    assert!(shows_line(cx, &editor, 5), "the caret's line shows");
}

#[gpui_kit::test]
fn down_from_a_folded_title_skips_its_body(cx: &mut TestAppContext) {
    let text = "> [!faq]- Why?\n> Hidden one\n> Hidden two\n\nAfter\n";
    let (window, editor) = open_editor(cx, text);
    act(cx, window, |window, cx| window.press("down", cx));
    act(cx, window, |_, _| {});
    editor.read_with(cx, |e, _| {
        let line = e.snapshot.analysis.lines.line_of(e.selection().start);
        assert!(line >= 3, "past the body, on line {line}");
    });
    assert!(!shows_line(cx, &editor, 1), "still folded");
    // And back up from below lands on the title, not in the body.
    let after = text.find("After").unwrap();
    editor.update(cx, |e, cx| e.move_to(after, cx));
    act(cx, window, |window, cx| {
        window.press("up", cx);
        window.press("up", cx);
    });
    editor.read_with(cx, |e, _| {
        assert_eq!(e.snapshot.analysis.lines.line_of(e.selection().start), 0);
    });
    assert!(!shows_line(cx, &editor, 1), "still folded");
}

#[gpui_kit::test]
fn folds_opened_by_hand_stay_open_when_the_file_opens_again(cx: &mut TestAppContext) {
    let dir = std::env::temp_dir().join(format!("focal-fold-memory-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("faq.md");
    std::fs::write(&path, "> [!faq]- Why?\n> Because.\n").unwrap();
    let (document, text) = Document::open(path.clone()).unwrap();
    let (window, workspace) = open_document(cx, document, &text);
    cx.update(|cx| cx.set_global(crate::fold_memory::FoldMemory::default()));
    let editor = workspace.read_with(cx, |w, _| w.editor().clone());
    act(cx, window, |window, cx| {
        window.click(("fold-toggle", 0usize), cx);
    });
    assert!(shows_line(cx, &editor, 1));
    let (document, text) = Document::open(path).unwrap();
    let (_, again) = open_document(cx, document, &text);
    let editor = again.read_with(cx, |w, _| w.editor().clone());
    assert!(shows_line(cx, &editor, 1), "opened as it was left");
}

#[gpui_kit::test]
fn an_html_table_draws_as_a_grid_until_the_caret_enters(cx: &mut TestAppContext) {
    let text = "Intro\n\n<table>\n<tr><th>A</th><th>B</th></tr>\n<tr><td>1</td><td>2</td></tr>\n</table>\n";
    let (window, editor) = open_editor(cx, text);
    act(cx, window, |window, _| {
        assert!(window.try_find(("html-table", 2usize)).is_some());
    });
    let inside = text.find("<tr>").unwrap();
    editor.update(cx, |e, cx| e.move_to(inside, cx));
    act(cx, window, |window, _| {
        assert!(
            window.try_find(("html-table", 2usize)).is_none(),
            "the source shows"
        );
    });
}

#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn grammar_issues_are_found_in_prose_and_can_be_turned_off(cx: &mut TestAppContext) {
    let (_, editor) = open_editor(cx, "I has a apple.\n\n`I has a apple.`\n");
    editor.update(cx, |editor, _| {
        let issues = editor.grammar_issues(0, false);
        assert!(
            issues
                .iter()
                .any(|issue| issue.corrections.contains(&"an".to_owned())),
            "{issues:?}"
        );
        assert!(
            editor.grammar_issues(2, false).is_empty(),
            "code is not prose"
        );
        editor.check_grammar = false;
        assert!(editor.grammar_issues(0, false).is_empty());
    });
}

/// Types `typed` at the end of `text` with automatic correction on or off.
#[cfg(target_os = "macos")]
fn type_with_correction(cx: &mut TestAppContext, text: &str, typed: &str, on: bool) -> String {
    let (window, editor) = open_editor(cx, text);
    editor.update(cx, |editor, _| editor.correct_spelling = on);
    act(cx, window, |window, cx| {
        window.press(DOC_END, cx);
        for ch in typed.chars() {
            window.input(&ch.to_string(), cx);
        }
    });
    editor.read_with(cx, |editor, _| editor.text().to_owned())
}

#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn a_misspelled_word_is_corrected_when_it_is_finished(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "I saw");
    editor.update(cx, |editor, _| editor.correct_spelling = true);
    act(cx, window, |window, cx| {
        window.press(DOC_END, cx);
        for ch in " teh ".chars() {
            window.input(&ch.to_string(), cx);
        }
    });
    editor.read_with(cx, |editor, _| {
        assert_eq!(editor.text(), "I saw the ");
        assert_eq!(editor.selection(), 10..10);
    });
    act(cx, window, |window, cx| {
        window.press("secondary-z", cx);
    });
    editor.read_with(cx, |editor, _| {
        assert_eq!(
            editor.text(),
            "I saw teh ",
            "undo takes the correction back"
        );
    });
}

#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn words_are_left_alone_without_correction_in_code_and_urls(cx: &mut TestAppContext) {
    assert_eq!(
        type_with_correction(cx, "I saw", " teh ", false),
        "I saw teh "
    );
    assert_eq!(
        type_with_correction(cx, "```\nlet", " teh ", true),
        "```\nlet teh "
    );
    assert_eq!(
        type_with_correction(cx, "See https://example.com/teh", ".", true),
        "See https://example.com/teh."
    );
    assert_eq!(
        type_with_correction(cx, "I saw", " Teh,", true),
        "I saw The,"
    );
}

/// Makes `window` the active one; test windows start without being told.
fn activate(cx: &mut TestAppContext, window: AnyWindowHandle) {
    gpui_kit::VisualTestContext::from_window(window, cx).deactivate_window();
    act(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    act(cx, window, |_, _| {});
}

#[gpui_kit::test]
fn writing_tools_get_the_selection_and_replace_it_as_one_step(cx: &mut TestAppContext) {
    let text = "Intro.\n\nThis are a sentense.\n";
    let (window, editor) = open_editor(cx, text);
    let start = text.find("This").unwrap();
    let end = text.len() - 1;
    editor.update(cx, |e, cx| {
        e.move_to(start, cx);
        e.select_to(end, cx);
    });
    activate(cx, window);
    assert_eq!(
        crate::writing_tools::offered_text().as_deref(),
        Some("This are a sentense.")
    );
    assert!(crate::writing_tools::replace("This is a sentence.".into()));
    cx.run_until_parked();
    editor.read_with(cx, |e, _| {
        assert_eq!(e.text(), "Intro.\n\nThis is a sentence.\n");
    });
    act(cx, window, |window, cx| {
        window.press("secondary-z", cx);
    });
    editor.read_with(cx, |e, _| assert_eq!(e.text(), text, "one undo step"));
}

#[gpui_kit::test]
fn writing_tools_take_the_whole_document_without_a_selection(cx: &mut TestAppContext) {
    let (window, _) = open_editor(cx, "Some text.\n");
    activate(cx, window);
    assert_eq!(
        crate::writing_tools::offered_text().as_deref(),
        Some("Some text.\n")
    );
}

#[gpui_kit::test]
fn revealing_syntax_in_view_does_not_scroll(cx: &mut TestAppContext) {
    // Longer than the window, so that it can scroll.
    let text = format!(
        "# Title\n\nSome **bold** words in a paragraph.\n\n{}",
        "More text.\n\n".repeat(80)
    );
    let text = text.as_str();
    let (window, editor) = open_editor(cx, text);
    for _ in 0..3 {
        act(cx, window, |_, _| {});
    }
    editor.update(cx, |e, cx| e.move_to(text.find("bold").unwrap(), cx));
    for _ in 0..5 {
        act(cx, window, |_, _| {});
    }
    editor.read_with(cx, |e, _| {
        assert_eq!(
            e.scroll_top(),
            (0, px(0.)),
            "the document stays where it was"
        );
    });
}

#[gpui_kit::test]
fn moving_to_the_end_of_a_short_document_does_not_scroll(cx: &mut TestAppContext) {
    let text = format!("# Title\n\n{}", "A line of text.\n\n".repeat(8));
    let (window, editor) = open_editor(cx, &text);
    for _ in 0..3 {
        act(cx, window, |_, _| {});
    }
    editor.update(cx, |e, cx| e.move_to(text.len(), cx));
    for _ in 0..5 {
        act(cx, window, |_, _| {});
    }
    editor.read_with(cx, |e, _| {
        assert_eq!(e.scroll_top(), (0, px(0.)), "the caret was already in view");
        let caret = e.head_row_bounds().expect("the last row is drawn");
        assert!(caret.top() >= px(0.));
    });
}

fn open_settings(
    cx: &mut TestAppContext,
) -> (AnyWindowHandle, Entity<crate::settings::SettingsView>) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::settings::init(cx);
        cx.set_global(Settings::default());
        crate::updates::init(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| crate::settings::SettingsView::new(window, cx))
        })
        .expect("open the settings")
    })
}

#[gpui_kit::test]
fn settings_switch_panes_from_the_toolbar_and_the_keys(cx: &mut TestAppContext) {
    use crate::settings::Pane;
    let (window, view) = open_settings(cx);
    act(cx, window, |window, _| {
        assert!(window.try_find("settings-preview").is_some(), "Text first");
    });
    act(cx, window, |window, cx| window.click("pane-Focus", cx));
    view.read_with(cx, |view, _| assert_eq!(view.pane(), Pane::Focus));
    act(cx, window, |window, cx| window.press("secondary-5", cx));
    view.read_with(cx, |view, _| assert_eq!(view.pane(), Pane::General));
    act(cx, window, |window, cx| window.press("ctrl-tab", cx));
    view.read_with(cx, |view, _| assert_eq!(view.pane(), Pane::Text, "wraps"));
}

#[gpui_kit::test]
fn settings_segments_change_the_setting(cx: &mut TestAppContext) {
    use crate::settings::{Appearance, ProseFont, TextSize};
    let (window, _) = open_settings(cx);
    act(cx, window, |window, cx| window.click("prose-font-Duo", cx));
    act(cx, window, |window, cx| window.click("text-size-Huge", cx));
    act(cx, window, |window, cx| window.click("appearance-Dark", cx));
    cx.update(|cx| {
        let settings = cx.global::<Settings>();
        assert_eq!(settings.prose_font, ProseFont::Duo);
        assert_eq!(settings.text_size, TextSize::Huge);
        assert_eq!(settings.appearance, Appearance::Dark);
    });
}

#[gpui_kit::test]
fn the_about_window_names_the_version_and_closes_with_escape(cx: &mut TestAppContext) {
    let window = cx.update(|cx| {
        gpui_kit::init(cx);
        crate::about::init(cx);
        cx.set_global(Settings::default());
        crate::updates::init(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| crate::about::AboutView::new(window, cx))
        })
        .expect("open About")
        .0
    });
    act(cx, window, |window, _| {
        assert!(window.try_find("about-version").is_some());
        assert!(
            window.try_find("about-updates").is_none(),
            "a development build cannot update itself"
        );
    });
    assert!(crate::about::version_line().contains(env!("CARGO_PKG_VERSION")));
    act(cx, window, |window, cx| window.press("escape", cx));
    assert!(cx.update_window(window, |_, _, _| ()).is_err(), "closed");
}

/// An editor with Vim mode on, in normal mode.
fn open_vim(cx: &mut TestAppContext, text: &str) -> (AnyWindowHandle, Entity<Editor>) {
    let (window, editor) = open_editor(cx, text);
    set_settings(cx, |s| s.keyboard = crate::settings::Keyboard::Vim);
    act(cx, window, |_, _| {});
    (window, editor)
}

fn vim_status(window: &mut Window) -> bool {
    window.try_find("modal-status").is_some()
}

/// The mode the pill in the bottom corner names.
fn mode_pill(window: &mut Window) -> String {
    window
        .find("modal-mode")
        .label()
        .unwrap_or_default()
        .to_owned()
}

#[gpui_kit::test]
fn vim_normal_mode_moves_and_edits_without_typing(cx: &mut TestAppContext) {
    let (window, editor) = open_vim(cx, "one two three");
    editor.update(cx, |editor, cx| editor.move_to(0, cx));
    act(cx, window, |window, cx| window.input("w", cx));
    editor.read_with(cx, |editor, _| {
        assert_eq!(editor.text(), "one two three", "no text typed");
        assert_eq!(editor.selection(), 4..4);
    });
    act(cx, window, |window, cx| window.input("dw", cx));
    editor.read_with(cx, |editor, _| assert_eq!(editor.text(), "one three"));
    act(cx, window, |window, cx| window.input("u", cx));
    editor.read_with(cx, |editor, _| assert_eq!(editor.text(), "one two three"));
}

#[gpui_kit::test]
fn vim_insert_mode_types_and_escape_returns(cx: &mut TestAppContext) {
    let (window, editor) = open_vim(cx, "ab");
    editor.update(cx, |editor, cx| editor.move_to(0, cx));
    act(cx, window, |window, cx| window.input("iXY", cx));
    act(cx, window, |window, _| {
        assert_eq!(mode_pill(window), "INSERT mode");
    });
    act(cx, window, |window, cx| window.press("escape", cx));
    act(cx, window, |window, cx| window.input("x", cx));
    editor.read_with(cx, |editor, _| {
        assert_eq!(
            editor.text(),
            "Xab",
            "Esc stepped back onto Y, x deleted it"
        );
    });
    act(cx, window, |window, _| {
        assert_eq!(mode_pill(window), "NORMAL mode");
        assert!(!vim_status(window), "nothing typed");
        assert!(
            window.try_find("modal-menu-hint").is_some(),
            "the key to Focal's menu"
        );
    });
}

#[gpui_kit::test]
fn vim_searches_on_the_modal_line(cx: &mut TestAppContext) {
    let (window, editor) = open_vim(cx, "one two\nthree two");
    editor.update(cx, |editor, cx| editor.move_to(0, cx));
    act(cx, window, |window, cx| window.input("/two", cx));
    act(cx, window, |window, _| {
        assert!(window.try_find("find-bar").is_none(), "no find bar");
        assert_eq!(
            window.find("modal-status").label(),
            Some("/two  1 of 2"),
            "the query and its matches, in the corner"
        );
    });
    act(cx, window, |window, cx| window.press("enter", cx));
    editor.read_with(cx, |editor, _| {
        assert_eq!(editor.text(), "one two\nthree two", "nothing typed");
        assert_eq!(editor.selection(), 4..4);
        assert_eq!(editor.find_status(), Some((None, 2)), "matches highlighted");
    });
    act(cx, window, |window, cx| window.input("n", cx));
    editor.read_with(cx, |editor, _| assert_eq!(editor.selection(), 14..14));
    act(cx, window, |window, cx| window.press("escape", cx));
    editor.read_with(cx, |editor, _| assert_eq!(editor.find_status(), None));
}

#[gpui_kit::test]
fn helix_search_selects_the_match(cx: &mut TestAppContext) {
    let (window, editor) = open_helix(cx, "one two two");
    act(cx, window, |window, cx| window.input("/two", cx));
    act(cx, window, |window, cx| window.press("enter", cx));
    editor.read_with(cx, |editor, _| assert_eq!(editor.selection(), 4..7));
    act(cx, window, |window, cx| window.input("n", cx));
    editor.read_with(cx, |editor, _| assert_eq!(editor.selection(), 8..11));
}

#[gpui_kit::test]
fn the_mode_pill_opens_the_key_reference(cx: &mut TestAppContext) {
    let (window, _) = open_vim(cx, "text");
    act(cx, window, |window, cx| window.click("modal-mode", cx));
    act(cx, window, |window, _| {
        assert!(window.try_find("key-reference").is_some());
    });
}

#[gpui_kit::test]
fn vim_change_and_its_typing_undo_together_and_repeat(cx: &mut TestAppContext) {
    let (window, editor) = open_vim(cx, "one two three");
    editor.update(cx, |editor, cx| editor.move_to(0, cx));
    act(cx, window, |window, cx| window.input("cwnew", cx));
    act(cx, window, |window, cx| window.press("escape", cx));
    act(cx, window, |window, cx| window.input("w.", cx));
    editor.read_with(cx, |editor, _| assert_eq!(editor.text(), "new new three"));
    act(cx, window, |window, cx| window.input("u", cx));
    editor.read_with(cx, |editor, _| {
        assert_eq!(editor.text(), "new two three", "one undo per change");
    });
}

#[gpui_kit::test]
fn vim_o_continues_a_list(cx: &mut TestAppContext) {
    let (window, editor) = open_vim(cx, "- one");
    act(cx, window, |window, cx| window.input("otwo", cx));
    act(cx, window, |window, cx| window.press("escape", cx));
    editor.read_with(cx, |editor, _| assert_eq!(editor.text(), "- one\n- two"));
}

#[gpui_kit::test]
fn vim_leaves_command_keys_to_focal(cx: &mut TestAppContext) {
    let (window, editor) = open_vim(cx, "word");
    act(cx, window, |window, cx| {
        window.press("secondary-a", cx);
        window.press("secondary-b", cx);
    });
    editor.read_with(cx, |editor, _| assert_eq!(editor.text(), "**word**"));
}

#[gpui_kit::test]
fn vim_shows_pending_keys_and_the_command_line(cx: &mut TestAppContext) {
    let (window, editor) = open_vim(cx, "a\nb\nc");
    act(cx, window, |window, cx| window.input("2d", cx));
    act(cx, window, |window, _| assert!(vim_status(window)));
    act(cx, window, |window, cx| window.press("escape", cx));
    act(cx, window, |window, cx| window.input(":3", cx));
    act(cx, window, |window, _| assert!(vim_status(window)));
    act(cx, window, |window, cx| window.press("enter", cx));
    editor.read_with(cx, |editor, _| {
        assert_eq!(editor.text(), "a\nb\nc");
        assert_eq!(editor.selection(), 4..4, ":3 goes to the third line");
    });
}

#[gpui_kit::test]
fn vim_mode_off_types_normally(cx: &mut TestAppContext) {
    let (window, editor) = open_vim(cx, "");
    set_settings(cx, |s| s.keyboard = crate::settings::Keyboard::Standard);
    act(cx, window, |window, cx| window.input("dw", cx));
    editor.read_with(cx, |editor, _| assert_eq!(editor.text(), "dw"));
}

#[gpui_kit::test]
fn highlight_wraps_the_selection(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "word");
    act(cx, window, |window, cx| {
        window.press("secondary-a", cx);
        window.press("secondary-shift-h", cx);
    });
    editor.read_with(cx, |editor, _| assert_eq!(editor.text(), "==word=="));
}

#[gpui_kit::test]
fn command_equals_and_minus_step_the_text_size(cx: &mut TestAppContext) {
    use crate::settings::TextSize;
    let (window, _) = open_editor(cx, "text");
    cx.update(|cx| {
        crate::settings::init(cx);
        cx.set_global(Settings::default());
    });
    act(cx, window, |window, cx| window.press("secondary-=", cx));
    cx.update(|cx| assert_eq!(cx.global::<Settings>().text_size, TextSize::Large));
    act(cx, window, |window, cx| {
        window.press("secondary--", cx);
        window.press("secondary--", cx);
    });
    cx.update(|cx| assert_eq!(cx.global::<Settings>().text_size, TextSize::Small));
}

/// An editor with Helix mode on, in normal mode.
fn open_helix(cx: &mut TestAppContext, text: &str) -> (AnyWindowHandle, Entity<Editor>) {
    let (window, editor) = open_editor(cx, text);
    set_settings(cx, |s| s.keyboard = crate::settings::Keyboard::Helix);
    act(cx, window, |_, _| {});
    editor.update(cx, |editor, cx| editor.move_to(0, cx));
    (window, editor)
}

#[gpui_kit::test]
fn helix_selects_first_then_acts(cx: &mut TestAppContext) {
    let (window, editor) = open_helix(cx, "one two three");
    act(cx, window, |window, cx| window.input("w", cx));
    editor.read_with(cx, |editor, _| {
        assert_eq!(editor.selection(), 0..4, "w selects the word and its space");
        assert_eq!(editor.text(), "one two three");
    });
    act(cx, window, |window, cx| window.input("d", cx));
    editor.read_with(cx, |editor, _| assert_eq!(editor.text(), "two three"));
    act(cx, window, |window, cx| window.input("u", cx));
    editor.read_with(cx, |editor, _| assert_eq!(editor.text(), "one two three"));
}

#[gpui_kit::test]
fn helix_x_selects_lines_and_c_changes_them(cx: &mut TestAppContext) {
    let (window, editor) = open_helix(cx, "first\nsecond");
    act(cx, window, |window, cx| window.input("miwcnew", cx));
    act(cx, window, |window, _| {
        assert_eq!(mode_pill(window), "INSERT mode");
    });
    act(cx, window, |window, cx| window.press("escape", cx));
    editor.read_with(cx, |editor, _| assert_eq!(editor.text(), "new\nsecond"));
    act(cx, window, |window, cx| window.input("xd", cx));
    editor.read_with(cx, |editor, _| assert_eq!(editor.text(), "second"));
}

#[gpui_kit::test]
fn the_info_panel_opens_from_the_corner_and_the_keys(cx: &mut TestAppContext) {
    let (window, _) = open_workspace(cx, "# Title\n\nSome words here.");
    act(cx, window, |window, _| {
        assert!(window.try_find("panel").is_none());
    });
    act(cx, window, |window, cx| window.click("corner-info", cx));
    act(cx, window, |window, _| {
        assert!(
            window.try_find("panel").is_some(),
            "the info button opens it"
        );
    });
    act(cx, window, |window, cx| window.press("secondary-alt-i", cx));
    act(cx, window, |window, _| {
        assert!(window.try_find("panel").is_none(), "⌥⌘I closes it again");
    });
}

#[gpui_kit::test]
fn the_outline_moves_the_caret_to_a_heading(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace(cx, "# One\n\ntext\n\n## Two\n\nmore");
    act(cx, window, |window, cx| window.press("secondary-alt-o", cx));
    act(cx, window, |window, cx| {
        window.click(("outline", 1usize), cx);
    });
    let editor = workspace.read_with(cx, |w, _| w.editor().clone());
    editor.read_with(cx, |editor, _| assert_eq!(editor.selection(), 16..16));
}

#[gpui_kit::test]
fn the_panel_switches_light_and_dark(cx: &mut TestAppContext) {
    use crate::settings::Appearance;
    let (window, _) = open_workspace(cx, "text");
    act(cx, window, |window, cx| window.click("corner-info", cx));
    act(cx, window, |window, cx| {
        window.click("panel-appearance-Dark", cx);
    });
    cx.update(|cx| assert_eq!(cx.global::<Settings>().appearance, Appearance::Dark));
}

#[gpui_kit::test]
fn the_info_panel_uses_the_settings_names(cx: &mut TestAppContext) {
    let (window, _) = open_workspace(cx, "text");
    act(cx, window, |window, cx| window.click("corner-info", cx));
    act(cx, window, |window, _| {
        for id in [
            "panel-appearance-System",
            "panel-appearance-Light",
            "panel-appearance-Dark",
            "panel-column-Narrow",
            "panel-column-Medium",
            "panel-column-Wide",
            "panel-keys-Standard",
            "panel-keys-Vim",
            "panel-keys-Helix",
        ] {
            assert!(window.try_find(id).is_some(), "{id} is shown");
        }
        assert!(window.try_find("panel-appearance-Auto").is_none());
    });
}

#[gpui_kit::test]
fn other_typeface_lists_installed_families(cx: &mut TestAppContext) {
    let (window, _) = open_settings(cx);
    cx.update(crate::switcher::bind_keys);
    act(cx, window, |window, cx| window.click("code-font-Other", cx));
    act(cx, window, |window, _| {
        assert!(window.try_find("switcher").is_some(), "the list opens");
    });
    act(cx, window, |window, cx| window.press("escape", cx));
    act(cx, window, |window, _| {
        assert!(window.try_find("switcher").is_none());
    });
}

fn hints_shown(window: &mut Window) -> bool {
    window.try_find("modal-hints").is_some()
}

#[gpui_kit::test]
fn helix_shows_what_a_waiting_key_can_do(cx: &mut TestAppContext) {
    let (window, _) = open_helix(cx, "text");
    act(cx, window, |window, cx| window.input("g", cx));
    act(cx, window, |window, _| {
        assert!(hints_shown(window), "goto hints");
    });
    act(cx, window, |window, cx| window.press("escape", cx));
    act(cx, window, |window, _| assert!(!hints_shown(window)));
}

#[gpui_kit::test]
fn the_space_menu_opens_the_key_reference(cx: &mut TestAppContext) {
    let (window, _) = open_helix(cx, "text");
    act(cx, window, |window, cx| window.input(" ", cx));
    act(cx, window, |window, _| {
        assert!(hints_shown(window), "Focal's menu");
    });
    act(cx, window, |window, cx| window.input("?", cx));
    act(cx, window, |window, _| {
        assert!(window.try_find("key-reference").is_some());
    });
    act(cx, window, |window, cx| window.press("escape", cx));
    act(cx, window, |window, _| {
        assert!(window.try_find("key-reference").is_none());
    });
}

#[gpui_kit::test]
fn colon_lists_and_runs_focal_commands(cx: &mut TestAppContext) {
    use crate::settings::Appearance;
    let (window, _) = open_vim(cx, "text");
    act(cx, window, |window, cx| window.input(":da", cx));
    act(cx, window, |window, _| {
        assert!(hints_shown(window), "matching commands");
    });
    act(cx, window, |window, cx| window.press("tab", cx));
    act(cx, window, |window, cx| window.press("enter", cx));
    cx.update(|cx| {
        assert_eq!(cx.global::<Settings>().appearance, Appearance::Dark);
    });
}

#[gpui_kit::test]
fn vim_leader_opens_the_outline(cx: &mut TestAppContext) {
    let (window, _) = open_vim(cx, "# One\n\ntext");
    act(cx, window, |window, cx| window.input("\\o", cx));
    act(cx, window, |window, _| {
        assert!(window.try_find("panel").is_some());
    });
}

#[gpui_kit::test]
fn the_recent_tab_lists_opened_files(cx: &mut TestAppContext) {
    let root = notes_folder("recent-tab", "text");
    let (window, _) = open_workspace(cx, "text");
    cx.update(|cx| {
        let mut recent = crate::recent::Recent::default();
        recent.add(root.join("old.md"));
        recent.add(root.join("new.md"));
        cx.set_global(recent);
    });
    act(cx, window, |window, cx| {
        window.dispatch_action(Box::new(crate::workspace::ToggleRecent), cx);
    });
    act(cx, window, |window, _| {
        assert!(window.try_find(("recent", 0usize)).is_some());
        assert!(window.try_find(("recent", 1usize)).is_some());
    });
}

#[gpui_kit::test]
fn a_word_goal_is_set_from_the_panel_and_from_colon(cx: &mut TestAppContext) {
    let root = notes_folder("goal", "a few words here");
    let path = root.join("new.md");
    let (document, text) = Document::open(path.clone()).unwrap();
    let (window, _) = open_document(cx, document, &text);
    cx.update(|cx| cx.set_global(crate::goals::Goals::default()));
    act(cx, window, |window, cx| window.click("corner-info", cx));
    act(cx, window, |window, cx| window.click("goal-1000", cx));
    cx.update(|cx| assert_eq!(crate::goals::goal(Some(&path), cx), Some(1000)));
    act(cx, window, |window, _| {
        assert!(window.try_find("goal-progress").is_some());
    });
    set_settings(cx, |s| s.keyboard = crate::settings::Keyboard::Vim);
    act(cx, window, |window, cx| window.input(":goal 500", cx));
    act(cx, window, |window, cx| window.press("enter", cx));
    cx.update(|cx| assert_eq!(crate::goals::goal(Some(&path), cx), Some(500)));
}

#[gpui_kit::test]
fn sidebar_tags_filter_the_files(cx: &mut TestAppContext) {
    let root = crate::folder::tests::temp_folder("sidebar-tags");
    std::fs::write(root.join("a.md"), "An #idea").unwrap();
    std::fs::write(root.join("b.md"), "Nothing tagged").unwrap();
    let (window, _) = open_folder(cx, &root);
    cx.run_until_parked();
    act(cx, window, |window, cx| window.press(TOGGLE_SIDEBAR, cx));
    act(cx, window, |window, _| {
        assert!(
            window.try_find(("tag", 0usize)).is_some(),
            "#idea is listed"
        );
        assert!(window.try_find(("file", 1usize)).is_some());
    });
    act(cx, window, |window, cx| window.click(("tag", 0usize), cx));
    act(cx, window, |window, _| {
        assert!(
            window.try_find(("file", 0usize)).is_some(),
            "a.md has the tag"
        );
        assert!(window.try_find(("file", 1usize)).is_none(), "b.md does not");
    });
    act(cx, window, |window, cx| window.click(("tag", 0usize), cx));
    act(cx, window, |window, _| {
        assert!(
            window.try_find(("file", 1usize)).is_some(),
            "all files again"
        );
    });
}

// ---- Paste and drop (M13) ---------------------------------------------------

fn paste_string(cx: &mut TestAppContext, window: AnyWindowHandle, text: &str, keys: &str) {
    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text.to_owned()));
    act(cx, window, |window, cx| window.press(keys, cx));
}

#[gpui_kit::test]
fn pasting_a_url_over_a_selection_makes_a_link(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "see the docs");
    editor.update(cx, |e, cx| e.select(4..12, cx));
    paste_string(cx, window, "https://a.com", "secondary-v");
    editor.read_with(cx, |e, _| {
        assert_eq!(e.text(), "see [the docs](https://a.com)");
    });
    act(cx, window, |window, cx| window.press("secondary-z", cx));
    editor.read_with(cx, |e, _| {
        assert_eq!(e.text(), "see the docs", "one undo step");
    });
}

#[gpui_kit::test]
fn a_url_without_a_selection_pastes_as_written(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "");
    paste_string(cx, window, "https://a.com", "secondary-v");
    editor.read_with(cx, |e, _| assert_eq!(e.text(), "https://a.com"));
}

#[gpui_kit::test]
fn rich_text_pastes_as_markdown_unless_plain_is_asked(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "");
    crate::platform::set_test_pasteboard_html(Some("<p><b>bold</b> text</p>"));
    paste_string(cx, window, "bold text", "secondary-v");
    editor.read_with(cx, |e, _| assert_eq!(e.text(), "**bold** text"));
    paste_string(cx, window, "bold text", "secondary-alt-shift-v");
    crate::platform::set_test_pasteboard_html(None);
    editor.read_with(cx, |e, _| assert_eq!(e.text(), "**bold** textbold text"));
}

#[gpui_kit::test]
fn paste_in_a_code_block_stays_plain(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "```\n\n```");
    editor.update(cx, |e, cx| e.move_to(4, cx));
    crate::platform::set_test_pasteboard_html(Some("<p><b>bold</b></p>"));
    paste_string(cx, window, "bold", "secondary-v");
    crate::platform::set_test_pasteboard_html(None);
    editor.read_with(cx, |e, _| assert_eq!(e.text(), "```\nbold\n```"));
}

#[gpui_kit::test]
fn a_pasted_image_is_saved_into_assets(cx: &mut TestAppContext) {
    let root = notes_folder("paste-image", "");
    let (window, workspace) = open_folder(cx, &root);
    let editor = workspace.read_with(cx, |w, _| w.editor().clone());
    let image = gpui_kit::Image {
        format: gpui_kit::ImageFormat::Png,
        bytes: vec![1, 2, 3],
        id: 1,
    };
    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_image(&image));
    act(cx, window, |window, cx| window.press("secondary-v", cx));
    let text = editor.read_with(cx, |e, _| e.text().to_owned());
    let path = text
        .strip_prefix("![](")
        .and_then(|rest| rest.strip_suffix(')'))
        .unwrap_or_else(|| panic!("an image link: {text}"));
    assert!(path.starts_with("assets/pasted-"), "{path}");
    assert_eq!(std::fs::read(root.join(path)).unwrap(), [1, 2, 3]);
}

#[gpui_kit::test]
fn dropped_files_are_copied_or_linked(cx: &mut TestAppContext) {
    let root = notes_folder("drop-files", "");
    let outside = crate::folder::tests::temp_folder("drop-files-source");
    std::fs::write(outside.join("My Photo.png"), [9]).unwrap();
    let (window, workspace) = open_folder(cx, &root);
    let editor = workspace.read_with(cx, |w, _| w.editor().clone());
    act(cx, window, |window, cx| {
        editor.update(cx, |e, cx| {
            e.drop_paths(
                &[outside.join("My Photo.png"), root.join("old.md")],
                window,
                cx,
            );
        });
    });
    editor.read_with(cx, |e, _| {
        assert_eq!(e.text(), "![](assets/My%20Photo.png)\n[old](old.md)");
    });
    assert_eq!(
        std::fs::read(root.join("assets/My Photo.png")).unwrap(),
        [9]
    );
}

#[gpui_kit::test]
fn the_images_folder_is_chosen_in_settings(cx: &mut TestAppContext) {
    let (window, _) = open_settings(cx);
    act(cx, window, |window, cx| window.click("pane-Writing", cx));
    act(cx, window, |window, cx| {
        window.click("images-folder-Beside the file", cx);
    });
    cx.update(|cx| assert_eq!(cx.global::<Settings>().images_folder, ""));
    act(cx, window, |window, cx| {
        window.click("images-folder-images/", cx);
    });
    cx.update(|cx| assert_eq!(cx.global::<Settings>().images_folder, "images"));
}

#[gpui_kit::test]
fn a_drag_says_what_dropping_will_do(cx: &mut TestAppContext) {
    let root = crate::folder::tests::temp_folder("drop-hint");
    std::fs::write(root.join("a.png"), [1]).unwrap();
    std::fs::write(root.join("b.md"), "").unwrap();
    let (_, _) = open_editor(cx, "");
    cx.update(|cx| {
        let paths = [root.join("a.png"), root.join("b.md"), root.clone()];
        assert_eq!(
            crate::editor::paste_drop_hint(&paths, cx).as_deref(),
            Some("Add 1 image to assets/ and link 1 file"),
            "the folder is left out"
        );
    });
}

// ---- Backlinks (M13) ----------------------------------------------------------

#[gpui_kit::test]
fn the_info_panel_lists_files_linking_here(cx: &mut TestAppContext) {
    let root = notes_folder("backlinks-ui", "# Target");
    std::fs::write(root.join("other.md"), "Intro\nSee [[new]].").unwrap();
    // Older than new.md, which the folder opens.
    std::fs::File::options()
        .write(true)
        .open(root.join("other.md"))
        .unwrap()
        .set_modified(std::time::SystemTime::now() - std::time::Duration::from_hours(2))
        .unwrap();
    let (window, workspace) = open_folder(cx, &root);
    act(cx, window, |window, cx| {
        window.dispatch_action(Box::new(crate::workspace::ShowLinkedFrom), cx);
    });
    cx.run_until_parked();
    act(cx, window, |window, _| {
        assert_eq!(
            window.find(("backlink", 0usize)).label(),
            Some("other.md: See [[new]].")
        );
    });
    act(cx, window, |window, cx| {
        window.click(("backlink", 0usize), cx);
    });
    assert_eq!(current_title(cx, &workspace), "other.md");
    let editor = workspace.read_with(cx, |w, _| w.editor().clone());
    editor.read_with(cx, |e, _| assert_eq!(e.selection(), 10..10, "on the link"));
}

#[gpui_kit::test]
fn a_file_nobody_links_to_says_so(cx: &mut TestAppContext) {
    let root = notes_folder("backlinks-none", "# Alone");
    let (window, _) = open_folder(cx, &root);
    act(cx, window, |window, cx| {
        window.dispatch_action(Box::new(crate::workspace::ShowLinkedFrom), cx);
    });
    cx.run_until_parked();
    act(cx, window, |window, _| {
        assert_eq!(
            window.find("backlinks-empty").label(),
            Some("No other file links here.")
        );
    });
}

#[gpui_kit::test]
fn space_l_and_colon_links_open_the_linked_from_list(cx: &mut TestAppContext) {
    let (window, _) = open_helix(cx, "text");
    act(cx, window, |window, cx| window.input(" l", cx));
    act(cx, window, |window, _| {
        assert!(window.try_find("panel").is_some());
    });
    let (window, _) = open_vim(cx, "text");
    act(cx, window, |window, cx| window.input(":links", cx));
    act(cx, window, |window, cx| window.press("enter", cx));
    act(cx, window, |window, _| {
        assert!(window.try_find("panel").is_some());
    });
}

// ---- What changed (M13) -----------------------------------------------------

#[gpui_kit::test]
fn an_outside_change_shows_and_dismisses(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "The fox jumps.\n");
    editor.update(cx, |e, cx| {
        e.load_theirs_for_test("The quick fox jumps.\n", cx);
    });
    act(cx, window, |window, _| {
        assert_eq!(window.find("changes-count").label(), Some("1 change"));
    });
    editor.read_with(cx, |e, _| {
        assert_eq!(
            e.changes_for_test().inserted,
            std::iter::once(4..9).collect::<Vec<_>>()
        );
    });
    act(cx, window, |window, cx| window.click("changes-dismiss", cx));
    act(cx, window, |window, _| {
        assert!(window.try_find("changes-count").is_none());
    });
    editor.read_with(cx, |e, _| assert_eq!(e.changes_for_test().count(), 0));
}

#[gpui_kit::test]
fn two_reloads_keep_the_first_baseline(cx: &mut TestAppContext) {
    let (_, editor) = open_editor(cx, "one\n");
    editor.update(cx, |e, cx| e.load_theirs_for_test("one\ntwo\n", cx));
    editor.update(cx, |e, cx| e.load_theirs_for_test("one\ntwo\nthree\n", cx));
    editor.read_with(cx, |e, _| {
        assert_eq!(e.changes_for_test().inserted, [4..7, 8..13]);
    });
}

#[gpui_kit::test]
fn own_typing_is_not_a_change(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "x");
    act(cx, window, |window, cx| window.input("abc", cx));
    editor.read_with(cx, |e, _| assert_eq!(e.changes_for_test().count(), 0));
    act(cx, window, |window, _| {
        assert!(window.try_find("changes-count").is_none());
    });
}

#[gpui_kit::test]
fn typing_after_an_outside_change_keeps_the_marks_in_step(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "one two\n");
    editor.update(cx, |e, cx| e.load_theirs_for_test("one two\nnew\n", cx));
    editor.update(cx, |e, cx| e.move_to(0, cx));
    act(cx, window, |window, cx| window.input("so ", cx));
    editor.read_with(cx, |e, _| {
        let text = e.text();
        assert_eq!(text, "so one two\nnew\n");
        let marked: Vec<&str> = e
            .changes_for_test()
            .inserted
            .iter()
            .map(|range| text[range.clone()].trim())
            .collect();
        assert_eq!(marked, ["so", "new"], "in step with the typing");
    });
}

#[gpui_kit::test]
fn alt_cmd_down_goes_to_the_next_change(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "a\nb\nc\nd\n");
    editor.update(cx, |e, cx| e.load_theirs_for_test("a\nB\nc\nD\n", cx));
    editor.update(cx, |e, cx| e.move_to(0, cx));
    act(cx, window, |window, cx| {
        window.press("secondary-alt-down", cx);
    });
    editor.read_with(cx, |e, _| assert_eq!(e.selection(), 2..2));
    act(cx, window, |window, cx| {
        window.press("secondary-alt-down", cx);
    });
    editor.read_with(cx, |e, _| assert_eq!(e.selection(), 6..6));
    act(cx, window, |window, cx| {
        window.press("secondary-alt-up", cx);
    });
    editor.read_with(cx, |e, _| assert_eq!(e.selection(), 2..2));
}

#[gpui_kit::test]
fn escape_dismisses_changes_but_closes_the_find_bar_first(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "one\n");
    editor.update(cx, |e, cx| e.load_theirs_for_test("one\ntwo\n", cx));
    act(cx, window, |window, cx| window.press("secondary-f", cx));
    act(cx, window, |window, cx| window.press("escape", cx));
    act(cx, window, |window, _| {
        assert!(window.try_find("find-bar").is_none());
        assert!(window.try_find("changes-count").is_some(), "still showing");
    });
    act(cx, window, |window, cx| window.press("escape", cx));
    act(cx, window, |window, _| {
        assert!(window.try_find("changes-count").is_none());
    });
}

#[gpui_kit::test]
fn vim_brackets_step_through_changes(cx: &mut TestAppContext) {
    let (window, editor) = open_vim(cx, "a\nb\nc\nd\n");
    editor.update(cx, |e, cx| e.load_theirs_for_test("a\nB\nc\nD\n", cx));
    editor.update(cx, |e, cx| e.move_to(0, cx));
    act(cx, window, |window, cx| window.input("]c", cx));
    editor.read_with(cx, |e, _| assert_eq!(e.selection(), 2..2));
    act(cx, window, |window, cx| window.press("escape", cx));
    act(cx, window, |window, _| {
        assert!(
            window.try_find("changes-count").is_some(),
            "Esc stays Vim's"
        );
    });
}

#[gpui_kit::test]
fn a_reload_without_changes_leaves_typing_unmarked(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "same\n");
    editor.update(cx, |e, cx| e.load_theirs_for_test("same\n", cx));
    act(cx, window, |window, cx| window.input("typed", cx));
    editor.read_with(cx, |e, _| assert_eq!(e.changes_for_test().count(), 0));
}

#[gpui_kit::test]
fn changes_since_the_last_commit(cx: &mut TestAppContext) {
    use crate::git::tests::git;
    let root = notes_folder("changes-commit", "committed line\n");
    git(&root, &["init", "-q"]);
    git(&root, &["add", "."]);
    git(&root, &["commit", "-q", "-m", "one"]);
    std::fs::write(root.join("new.md"), "committed line\nadded line\n").unwrap();
    let (window, workspace) = open_folder(cx, &root);
    let editor = workspace.read_with(cx, |w, _| w.editor().clone());
    editor.read_with(cx, |e, _| {
        assert_eq!(e.text(), "committed line\nadded line\n");
    });
    act(cx, window, |window, cx| {
        window.dispatch_action(Box::new(crate::editor::CompareWithLastCommit), cx);
    });
    cx.run_until_parked();
    act(cx, window, |window, _| {
        assert_eq!(
            window.find("changes-count").label(),
            Some("1 change since last commit")
        );
        assert!(
            window.try_find("changes-dismiss").is_none(),
            "turned off in the menu"
        );
    });
    act(cx, window, |window, cx| {
        window.dispatch_action(Box::new(crate::editor::CompareWithLastCommit), cx);
    });
    act(cx, window, |window, _| {
        assert!(window.try_find("changes-count").is_none());
    });
}

// ---- Style tools (M13) --------------------------------------------------------

#[gpui_kit::test]
fn style_check_marks_fillers_only_when_on(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "It was very late.\n\n```\nvery code\n```");
    editor.read_with(cx, |e, _| {
        assert!(e.style_issues_for_test(0).is_empty(), "off by default");
    });
    set_settings(cx, |s| s.style_check = true);
    act(cx, window, |_, _| {});
    editor.read_with(cx, |e, _| {
        assert_eq!(
            e.style_issues_for_test(0),
            std::iter::once(7..11).collect::<Vec<_>>()
        );
        assert!(e.style_issues_for_test(3).is_empty(), "never in code");
    });
}

#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn syntax_highlight_colors_the_chosen_parts(cx: &mut TestAppContext) {
    use crate::style::Part;
    let (window, editor) = open_editor(cx, "The quick fox jumps over the lazy dog.");
    editor.read_with(cx, |e, _| {
        assert!(e.parts_for_test(0).is_empty(), "off by default");
    });
    set_settings(cx, |s| s.syntax_highlight = vec![Part::Adjective]);
    act(cx, window, |_, _| {});
    editor.read_with(cx, |e, _| {
        let text = e.text().to_owned();
        let words: Vec<&str> = e
            .parts_for_test(0)
            .into_iter()
            .map(|(range, _)| &text[range])
            .collect();
        assert_eq!(words, ["quick", "lazy"]);
    });
}

#[gpui_kit::test]
fn style_tools_are_chosen_in_settings_and_the_menu(cx: &mut TestAppContext) {
    use crate::style::Part;
    let (window, _) = open_settings(cx);
    act(cx, window, |window, cx| window.click("pane-Writing", cx));
    act(cx, window, |window, cx| {
        window.click("syntax-Adjectives", cx);
    });
    act(cx, window, |window, cx| window.click("syntax-Verbs", cx));
    act(cx, window, |window, cx| {
        window.click("syntax-Adjectives", cx);
    });
    act(cx, window, |window, cx| window.click("style-check", cx));
    cx.update(|cx| {
        let settings = cx.global::<Settings>();
        assert_eq!(settings.syntax_highlight, [Part::Verb]);
        assert!(settings.style_check);
    });
    cx.update(|cx| {
        cx.dispatch_action(&crate::settings::ToggleStyleCheck);
        cx.dispatch_action(&crate::settings::ToggleSyntaxPart(Part::Noun));
    });
    cx.update(|cx| {
        let settings = cx.global::<Settings>();
        assert!(!settings.style_check);
        assert_eq!(settings.syntax_highlight, [Part::Verb, Part::Noun]);
    });
}

#[gpui_kit::test]
fn a_filler_word_is_removed_or_ignored(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "It was very late. Very good.");
    set_settings(cx, |s| s.style_check = true);
    act(cx, window, |window, cx| {
        window.dispatch_action(
            Box::new(crate::editor::RemoveStyleWord {
                range: 7..11,
                word: "very".into(),
            }),
            cx,
        );
    });
    editor.read_with(cx, |e, _| {
        assert_eq!(e.text(), "It was late. Very good.", "with one space");
        assert_eq!(
            e.style_issues_for_test(0),
            std::iter::once(13..17).collect::<Vec<_>>()
        );
    });
    act(cx, window, |window, cx| {
        window.dispatch_action(
            Box::new(crate::editor::IgnoreStyle {
                word: "Very".into(),
            }),
            cx,
        );
    });
    editor.read_with(cx, |e, _| {
        assert!(e.style_issues_for_test(0).is_empty(), "ignored here");
    });
}

// ---- Review notes (M13) -------------------------------------------------------

fn review_folder(name: &str, sidecar: Option<&str>) -> std::path::PathBuf {
    let root = notes_folder(name, "The fox jumps.\n");
    if let Some(sidecar) = sidecar {
        std::fs::write(root.join("new.review.md"), sidecar).unwrap();
    }
    root
}

const ONE_NOTE: &str = "# Review notes for new.md\n\n## Line 1\n\n> fox\n\nMake it a cat.\n";

#[gpui_kit::test]
fn adding_a_note_writes_the_sidecar_and_copy_makes_a_prompt(cx: &mut TestAppContext) {
    let root = review_folder("review-add", None);
    let (window, workspace) = open_folder(cx, &root);
    let editor = workspace.read_with(cx, |w, _| w.editor().clone());
    editor.update(cx, |e, cx| e.select(4..7, cx));
    act(cx, window, |window, cx| window.press("secondary-alt-m", cx));
    act(cx, window, |window, _| {
        assert!(
            window.try_find("note-draft").is_some(),
            "the note card opens"
        );
    });
    act(cx, window, |window, cx| window.input("Make it a cat.", cx));
    act(cx, window, |window, cx| window.press("enter", cx));
    let sidecar = std::fs::read_to_string(root.join("new.review.md")).unwrap();
    assert_eq!(sidecar, ONE_NOTE);
    editor.read_with(cx, |e, _| {
        assert_eq!(e.text(), "The fox jumps.\n", "the document is untouched");
    });
    act(cx, window, |window, _| {
        assert!(window.try_find("note-draft").is_none());
        assert!(
            window.try_find(("note-dot", 0usize)).is_some(),
            "a dot in the margin"
        );
    });
    act(cx, window, |window, cx| {
        window.dispatch_action(Box::new(crate::editor::CopyNotesForAgent), cx);
    });
    let copied = cx
        .read_from_clipboard()
        .and_then(|item| item.text())
        .unwrap();
    assert!(copied.starts_with("Please revise new.md"), "{copied}");
    assert!(
        copied.contains("1. Line 1: \"fox\"\n   Make it a cat.\n"),
        "{copied}"
    );
}

#[gpui_kit::test]
fn escape_cancels_a_note(cx: &mut TestAppContext) {
    let root = review_folder("review-cancel", None);
    let (window, workspace) = open_folder(cx, &root);
    let editor = workspace.read_with(cx, |w, _| w.editor().clone());
    editor.update(cx, |e, cx| e.select(4..7, cx));
    act(cx, window, |window, cx| window.press("secondary-alt-m", cx));
    act(cx, window, |window, cx| window.input("never mind", cx));
    act(cx, window, |window, cx| window.press("escape", cx));
    act(cx, window, |window, cx| {
        assert!(window.try_find("note-draft").is_none());
        assert!(
            editor.read(cx).focus_handle.is_focused(window),
            "back to the text"
        );
    });
    assert!(!root.join("new.review.md").exists());
}

#[gpui_kit::test]
fn the_notes_tab_lists_and_deletes_notes(cx: &mut TestAppContext) {
    let root = review_folder("review-tab", Some(ONE_NOTE));
    let (window, _) = open_folder(cx, &root);
    act(cx, window, |window, cx| {
        window.dispatch_action(Box::new(crate::workspace::ShowNotes), cx);
    });
    act(cx, window, |window, _| {
        assert_eq!(
            window.find(("note", 0usize)).label(),
            Some("Line 1: fox. Make it a cat.")
        );
        assert_eq!(window.find("panel-tab-notes").label(), Some("Notes 1"));
    });
    act(cx, window, |window, cx| {
        window.click(("note-delete", 0usize), cx);
    });
    assert!(
        !root.join("new.review.md").exists(),
        "the last note takes the file"
    );
    act(cx, window, |window, _| {
        assert!(window.try_find("notes-empty").is_some());
    });
}

#[gpui_kit::test]
fn the_empty_notes_tab_explains_itself(cx: &mut TestAppContext) {
    let root = review_folder("review-empty", None);
    let (window, _) = open_folder(cx, &root);
    act(cx, window, |window, cx| {
        window.dispatch_action(Box::new(crate::workspace::ShowNotes), cx);
    });
    act(cx, window, |window, _| {
        let label = window
            .find("notes-empty")
            .label()
            .unwrap_or_default()
            .to_owned();
        let keys = if cfg!(target_os = "macos") {
            "Add Note (⌥⌘M)"
        } else {
            "Add Note (Ctrl+Alt+M)"
        };
        assert!(label.contains(keys), "{label}");
        assert!(label.contains("new.review.md"), "{label}");
    });
}

#[gpui_kit::test]
fn a_rewritten_passage_marks_its_note_changed(cx: &mut TestAppContext) {
    let root = review_folder("review-changed", Some(ONE_NOTE));
    let (window, workspace) = open_folder(cx, &root);
    let editor = workspace.read_with(cx, |w, _| w.editor().clone());
    editor.update(cx, |e, cx| e.load_theirs_for_test("The cat jumps.\n", cx));
    act(cx, window, |window, cx| {
        window.dispatch_action(Box::new(crate::workspace::ShowNotes), cx);
    });
    act(cx, window, |window, _| {
        let label = window
            .find(("note", 0usize))
            .label()
            .unwrap_or_default()
            .to_owned();
        assert!(label.contains("passage changed"), "{label}");
    });
}

#[gpui_kit::test]
fn a_sidecar_changed_on_disk_is_read_again(cx: &mut TestAppContext) {
    let root = review_folder("review-reload", Some(ONE_NOTE));
    let (_, workspace) = open_folder(cx, &root);
    let editor = workspace.read_with(cx, |w, _| w.editor().clone());
    editor.read_with(cx, |e, _| assert_eq!(e.notes().len(), 1));
    std::fs::remove_file(root.join("new.review.md")).unwrap();
    editor.update(cx, |e, cx| e.reload_notes(cx));
    editor.read_with(cx, |e, _| assert!(e.notes().is_empty()));
}

#[gpui_kit::test]
fn the_new_tools_leave_the_file_untouched(cx: &mut TestAppContext) {
    use crate::style::Part;
    let original = "# Notes\r\n\r\nIt was very late, the end result.\r\nNo trailing newline";
    let root = notes_folder("round-trip-m13", original);
    let (window, workspace) = open_folder(cx, &root);
    let editor = workspace.read_with(cx, |w, _| w.editor().clone());
    set_settings(cx, |s| {
        s.style_check = true;
        s.syntax_highlight = Part::ALL.to_vec();
    });
    act(cx, window, |window, cx| {
        window.dispatch_action(Box::new(crate::workspace::ShowLinkedFrom), cx);
    });
    editor.update(cx, |e, cx| e.select(17..21, cx));
    act(cx, window, |window, cx| window.press("secondary-alt-m", cx));
    act(cx, window, |window, cx| window.input("Cut this.", cx));
    act(cx, window, |window, cx| window.press("enter", cx));
    act(cx, window, |window, cx| {
        window.dispatch_action(Box::new(crate::editor::CopyNotesForAgent), cx);
    });
    act(cx, window, |window, cx| {
        window.dispatch_action(Box::new(crate::workspace::ShowNotes), cx);
    });
    act(cx, window, |window, cx| {
        window.click(("note-delete", 0usize), cx);
    });
    act(cx, window, |window, cx| {
        editor.update(cx, |e, cx| e.flush(window, cx));
    });
    cx.run_until_parked();
    assert_eq!(
        std::fs::read(root.join("new.md")).unwrap(),
        original.as_bytes(),
        "identical bytes"
    );
    assert!(!root.join("new.review.md").exists());
}

#[gpui_kit::test]
fn a_note_survives_the_text_changing_while_it_is_written(cx: &mut TestAppContext) {
    let root = review_folder("review-stale", None);
    let (window, workspace) = open_folder(cx, &root);
    let editor = workspace.read_with(cx, |w, _| w.editor().clone());
    editor.update(cx, |e, cx| e.select(8..14, cx));
    act(cx, window, |window, cx| window.press("secondary-alt-m", cx));
    act(cx, window, |window, cx| window.input("Shorter.", cx));
    // An agent rewrites the file while the note is being written.
    editor.update(cx, |e, cx| e.load_theirs_for_test("Short.\n", cx));
    act(cx, window, |window, cx| window.press("enter", cx));
    let sidecar = std::fs::read_to_string(root.join("new.review.md")).unwrap();
    assert!(sidecar.contains("> jumps.\n\nShorter.\n"), "{sidecar}");
}

#[gpui_kit::test]
fn editing_a_note_after_the_notes_file_changed_edits_that_note(cx: &mut TestAppContext) {
    let two = "# Review notes for new.md\n\n## Line 1\n\n> The\n\nFirst.\n\n## Line 1\n\n> fox\n\nSecond.\n";
    let root = review_folder("review-edit-stale", Some(two));
    let (window, workspace) = open_folder(cx, &root);
    let editor = workspace.read_with(cx, |w, _| w.editor().clone());
    act(cx, window, |window, cx| {
        editor.update(cx, |e, cx| e.edit_note(1, window, cx));
    });
    // An agent handled the first note and removed it.
    std::fs::write(
        root.join("new.review.md"),
        "# Review notes for new.md\n\n## Line 1\n\n> fox\n\nSecond.\n",
    )
    .unwrap();
    editor.update(cx, |e, cx| e.reload_notes(cx));
    act(cx, window, |window, cx| window.input(" Edited.", cx));
    act(cx, window, |window, cx| window.press("enter", cx));
    editor.read_with(cx, |e, _| {
        let texts: Vec<&str> = e.notes().iter().map(|n| n.text.as_str()).collect();
        assert_eq!(texts, ["Second. Edited."]);
    });
}

#[gpui_kit::test]
fn a_note_follows_its_passage_past_a_repeated_one(cx: &mut TestAppContext) {
    let root = notes_folder("review-follow", "x\nfox\nfox\n");
    std::fs::write(
        root.join("new.review.md"),
        "# Review notes for new.md\n\n## Line 3\n\n> fox\n\nThe second one.\n",
    )
    .unwrap();
    let (window, workspace) = open_folder(cx, &root);
    let editor = workspace.read_with(cx, |w, _| w.editor().clone());
    editor.update(cx, |e, cx| e.move_to(0, cx));
    act(cx, window, |window, cx| window.input("new\n", cx));
    act(cx, window, |window, cx| window.input("more\n", cx));
    editor.read_with(cx, |e, _| {
        assert_eq!(e.text(), "new\nmore\nx\nfox\nfox\n");
        assert_eq!(
            e.note_anchors(),
            [focal_core::review::Anchor::Found(15..18)],
            "still the second fox"
        );
        assert_eq!(e.notes()[0].line, 5);
    });
}

#[gpui_kit::test]
fn escape_with_a_selection_keeps_the_changes(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "one\n");
    editor.update(cx, |e, cx| e.load_theirs_for_test("one\ntwo\n", cx));
    editor.update(cx, |e, cx| e.select(0..3, cx));
    act(cx, window, |window, cx| window.press("escape", cx));
    act(cx, window, |window, _| {
        assert!(window.try_find("changes-count").is_some(), "still showing");
    });
}

#[gpui_kit::test]
fn a_changed_table_is_marked_in_the_margin(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "Intro\n\n| x |\n|---|\n| 1 |\n");
    editor.update(cx, |e, cx| {
        e.load_theirs_for_test("Intro\n\n| x |\n|---|\n| 2 |\n", cx);
    });
    act(cx, window, |window, _| {
        assert!(
            window.try_find(("change-bar", 2usize)).is_some(),
            "the table's bar, beside its first line"
        );
    });
}

#[gpui_kit::test]
fn typing_at_the_end_of_a_long_paragraph_keeps_the_view_still(cx: &mut TestAppContext) {
    // One paragraph taller than the window: a single row, scrolled into.
    let paragraph = "Words that wrap across many lines of the column. ".repeat(300);
    let text = format!("# Title\n\n{paragraph}\n\nAfter.\n");
    let (window, editor) = open_editor(cx, &text);
    for _ in 0..3 {
        act(cx, window, |_, _| {});
    }
    let end = text.find("\n\nAfter").unwrap();
    editor.update(cx, |e, cx| e.move_to(end, cx));
    for _ in 0..8 {
        act(cx, window, |_, _| {});
    }
    let before = editor.read_with(cx, |e, _| {
        assert!(e.caret_in_view(), "the caret was revealed");
        e.scroll_top()
    });
    assert!(before.1 > px(0.), "the view is inside the paragraph");
    for _ in 0..5 {
        act(cx, window, |window, cx| window.input("x", cx));
        // Every frame, not only the settled one: a jump and its correction
        // read as flicker.
        for _ in 0..3 {
            act(cx, window, |_, _| {});
            editor.read_with(cx, |e, _| {
                let now = e.scroll_top();
                assert_eq!(now.0, before.0, "the same row stays on top");
                assert!(
                    (now.1 - before.1).abs() <= px(40.),
                    "the view moved from {before:?} to {now:?}"
                );
                assert!(e.caret_in_view(), "the caret stays in view");
            });
        }
    }
}

/// A 4000×1000 PNG's header: enough for its size, which is all the viewer
/// reads before drawing.
fn wide_png() -> Vec<u8> {
    let mut png = PIXEL.to_vec();
    png[16..20].copy_from_slice(&4000u32.to_be_bytes());
    png[20..24].copy_from_slice(&1000u32.to_be_bytes());
    png
}

#[gpui_kit::test]
fn the_image_viewer_zooms_steps_and_closes(cx: &mut TestAppContext) {
    let root = image_folder("viewer", "![A pixel](pixel.png)\n\nText\n\n![](wide.png)\n");
    std::fs::write(root.join("wide.png"), wide_png()).unwrap();
    let (window, workspace) = open_folder(cx, &root);
    act(cx, window, |_, _| {});
    // From the second image's line.
    let editor = editor_of(cx, &workspace);
    editor.update(cx, |e, cx| e.move_to(29, cx));
    act(cx, window, |window, cx| window.press("secondary-y", cx));
    act(cx, window, |window, _| {
        assert!(
            window.try_find("image-viewer").is_some(),
            "the viewer opened"
        );
    });
    let viewer = workspace.read_with(cx, |w, _| w.viewer().cloned().expect("open"));
    let fitted = viewer.read_with(cx, |v, _| {
        assert!(v.current().unwrap().path.ends_with("wide.png"));
        assert_eq!(v.current().unwrap().title, "wide.png");
        v.scale()
    });
    assert!(fitted < 1., "a wide image is shrunk to fit: {fitted}");
    act(cx, window, |window, cx| window.press("=", cx));
    let zoomed = viewer.read_with(cx, |v, _| v.scale());
    assert!(zoomed > fitted);
    act(cx, window, |window, cx| window.press("0", cx));
    viewer.read_with(cx, |v, _| assert!((v.scale() - fitted).abs() < 0.001));
    act(cx, window, |window, cx| window.press("right", cx));
    viewer.read_with(cx, |v, _| {
        assert_eq!(
            v.current().unwrap().title,
            "A pixel",
            "the next image, round"
        );
    });
    act(cx, window, |window, cx| window.press("escape", cx));
    act(cx, window, |window, cx| {
        assert!(window.try_find("image-viewer").is_none(), "closed");
        window.input("x", cx);
    });
    editor.read_with(cx, |e, _| {
        assert!(
            e.text().contains("x![](wide.png)"),
            "the editor has the keys again"
        );
    });
}

#[gpui_kit::test]
fn an_images_button_opens_the_viewer_without_moving_the_caret(cx: &mut TestAppContext) {
    let root = image_folder("viewer-button", "Above\n\n![A strip](wide.png)\n");
    std::fs::write(root.join("wide.png"), wide_png()).unwrap();
    let (window, workspace) = open_folder(cx, &root);
    act(cx, window, |_, _| {});
    let before = editor_of(cx, &workspace).read_with(cx, |e, _| e.selection());
    act(cx, window, |window, _| {
        assert!(
            !window.find(("view-image", 2usize)).visible(),
            "hidden until hovered"
        );
    });
    act(cx, window, |window, cx| {
        window.hover(("image-island", 2usize), cx);
    });
    act(cx, window, |window, cx| {
        window.click(("view-image", 2usize), cx);
    });
    act(cx, window, |_, _| {});
    workspace.read_with(cx, |w, cx| {
        let viewer = w.viewer().expect("the viewer opened");
        assert_eq!(viewer.read(cx).current().unwrap().title, "A strip");
    });
    editor_of(cx, &workspace).read_with(cx, |e, _| assert_eq!(e.selection(), before));
}

/// A file `name` with `text` in a new temporary folder, opened in a window.
fn open_temp_file(
    cx: &mut TestAppContext,
    folder: &str,
    text: &str,
) -> (AnyWindowHandle, Entity<Editor>, std::path::PathBuf) {
    let dir = crate::folder::tests::temp_folder(folder);
    let path = dir.join("note.md");
    std::fs::write(&path, text).unwrap();
    let (document, text) = Document::open(path.clone()).unwrap();
    let (window, workspace) = open_document(cx, document, &text);
    let editor = workspace.read_with(cx, |w, _| w.editor().clone());
    (window, editor, path)
}

#[gpui_kit::test]
fn piped_text_is_unsaved_from_the_start(cx: &mut TestAppContext) {
    let (_, workspace) = open_document(cx, Document::unsaved(), "from a pipe");
    let editor = workspace.read_with(cx, |w, _| w.editor().clone());
    editor.read_with(cx, |e, _| {
        assert!(e.asks_before_closing(), "closing asks before losing it");
    });
}

#[gpui_kit::test]
fn a_save_never_overwrites_a_file_changed_on_disk(cx: &mut TestAppContext) {
    let (window, editor, path) = open_temp_file(cx, "save-conflict", "mine");
    act(cx, window, |window, cx| {
        window.press(DOC_END, cx);
        window.input(" and more", cx);
    });
    // Another program writes the file before Focal noticed (no watcher in
    // tests), then the user saves.
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(&path, "theirs").unwrap();
    act(cx, window, |window, cx| window.press("secondary-s", cx));
    cx.run_until_parked();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "theirs");
    editor.read_with(cx, |e, _| assert!(e.asks_before_closing(), "a conflict"));
    // Saving again still leaves the choice to the banner.
    act(cx, window, |window, cx| window.press("secondary-s", cx));
    cx.run_until_parked();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "theirs");
    act(cx, window, |window, cx| window.click("keep-mine", cx));
    cx.run_until_parked();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "mine and more");
}

#[gpui_kit::test]
fn the_same_text_written_elsewhere_is_no_conflict(cx: &mut TestAppContext) {
    let (window, editor, path) = open_temp_file(cx, "save-same", "mine");
    act(cx, window, |window, cx| {
        window.press(DOC_END, cx);
        window.input("!", cx);
    });
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(&path, "mine!").unwrap();
    act(cx, window, |window, cx| window.press("secondary-s", cx));
    cx.run_until_parked();
    editor.read_with(cx, |e, _| assert!(!e.asks_before_closing()));
}

#[gpui_kit::test]
fn a_failed_save_keeps_the_window_open(cx: &mut TestAppContext) {
    use std::os::unix::fs::PermissionsExt as _;
    let (window, editor, path) = open_temp_file(cx, "save-fails", "text");
    let dir = path.parent().unwrap().to_path_buf();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o444)).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
    act(cx, window, |window, cx| {
        window.press(DOC_END, cx);
        window.input(" more", cx);
    });
    act(cx, window, |window, cx| window.press("secondary-s", cx));
    act(cx, window, |window, cx| window.press("secondary-w", cx));
    cx.run_until_parked();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(cx.update(|cx| cx.windows().len()), 1, "the window stays");
    editor.read_with(cx, |e, _| {
        assert!(e.asks_before_closing());
        assert_eq!(e.text(), "text more");
    });
    act(cx, window, |window, _| {
        let banner = window.find("error-banner");
        assert!(banner.label().unwrap().starts_with("Could not save"));
    });
}

#[gpui_kit::test]
fn opening_another_file_keeps_edits_that_conflict(cx: &mut TestAppContext) {
    let root = crate::folder::tests::temp_folder("switch-conflict");
    std::fs::write(root.join("a.md"), "a").unwrap();
    std::fs::write(root.join("b.md"), "b").unwrap();
    let (window, workspace) = open_folder(cx, &root);
    let a = root.join("a.md");
    act(cx, window, |window, cx| {
        workspace.update(cx, |w, cx| w.open_file(a.clone(), window, cx));
    });
    act(cx, window, |window, cx| {
        window.press(DOC_END, cx);
        window.input(" edited", cx);
    });
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(&a, "theirs").unwrap();
    let b = root.join("b.md");
    act(cx, window, |window, cx| {
        workspace.update(cx, |w, cx| w.open_file(b.clone(), window, cx));
    });
    cx.run_until_parked();
    let editor = editor_of(cx, &workspace);
    editor.read_with(cx, |e, _| {
        assert_eq!(e.path(), Some(a.as_path()), "still on a, asking");
        assert_eq!(e.text(), "a edited");
    });
    assert_eq!(std::fs::read_to_string(&a).unwrap(), "theirs");
}

#[gpui_kit::test]
fn a_reload_keeps_the_caret_on_a_character(cx: &mut TestAppContext) {
    let (window, editor, path) = open_temp_file(cx, "reload-caret", "abc");
    editor.update(cx, |e, cx| e.move_to(1, cx));
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(&path, "ébc").unwrap();
    editor.update(cx, |e, cx| e.check_disk(cx));
    editor.read_with(cx, |e, _| {
        assert_eq!(e.text(), "ébc");
        assert_eq!(e.selection(), 2..2, "after é, before b, as it was");
    });
    act(cx, window, |window, cx| window.press("left", cx));
    editor.read_with(cx, |e, _| assert_eq!(e.selection(), 0..0));
}

#[gpui_kit::test]
fn the_bar_shows_what_is_on_at_the_caret(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "- a **bold** word\n");
    editor.update(cx, |e, cx| e.move_to(7, cx));
    editor.read_with(cx, |e, _| {
        let active = e.bar_state().active;
        assert!(
            active
                .styles
                .contains(focal_core::analysis::InlineStyle::STRONG)
        );
        assert_eq!(active.list, Some(crate::bar::ListKind::Bullets));
        assert!(!active.quote);
    });
    act(cx, window, |window, cx| window.press("secondary-d", cx));
    editor.read_with(cx, |e, _| assert!(e.bar_state().active.focus));
}

#[gpui_kit::test]
fn a_narrow_editor_leaves_the_word_count_to_the_info_panel(cx: &mut TestAppContext) {
    let (window, _) = open_workspace(cx, "text");
    act(cx, window, |window, cx| window.hover("bar-zone", cx));
    act(cx, window, |window, _| {
        assert!(
            window.try_find("bar-words").is_some(),
            "room for everything"
        );
    });
    act(cx, window, |window, cx| {
        window.dispatch_action(Box::new(crate::workspace::ToggleInfo), cx);
    });
    act(cx, window, |window, cx| window.hover("bar-zone", cx));
    act(cx, window, |window, _| {
        assert!(window.try_find("bar-words").is_none());
        assert!(window.try_find("bar-bold").is_some());
    });
}

#[gpui_kit::test]
fn copying_without_notes_says_so_briefly(cx: &mut TestAppContext) {
    let root = crate::folder::tests::temp_folder("toast");
    std::fs::write(root.join("a.md"), "text").unwrap();
    let (document, text) = Document::open(root.join("a.md")).unwrap();
    let (window, workspace) = open_document(cx, document, &text);
    let editor = workspace.read_with(cx, |w, _| w.editor().clone());
    act(cx, window, |window, cx| {
        window.dispatch_action(Box::new(crate::editor::CopyNotesForAgent), cx);
    });
    editor.read_with(cx, |e, _| {
        assert_eq!(e.toast(), Some("There are no review notes to copy yet."));
    });
    act(cx, window, |window, _| {
        assert!(window.try_find("toast").is_some());
    });
    act(cx, window, |window, _| {
        assert!(window.try_find("error-banner").is_none());
    });
}

#[gpui_kit::test]
fn an_error_can_be_dismissed(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "text");
    editor.update(cx, |e, cx| e.show_error("Something went wrong.".into(), cx));
    act(cx, window, |window, cx| window.click("error-dismiss", cx));
    act(cx, window, |window, _| {
        assert!(window.try_find("error-banner").is_none());
    });
}

#[gpui_kit::test]
fn the_corner_pills_make_room_for_the_bar(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "text");
    let resting = editor.read_with(cx, |e, _| e.pill_bottom());
    act(cx, window, |window, cx| window.hover("bar-zone", cx));
    let lifted = editor.read_with(cx, |e, _| e.pill_bottom());
    assert!(lifted > resting);
}

#[gpui_kit::test]
fn an_empty_untitled_document_shows_a_placeholder_until_typing(cx: &mut TestAppContext) {
    let (window, editor) = open_editor(cx, "");
    act(cx, window, |window, _| {
        assert!(
            window.try_find("empty-placeholder").is_some(),
            "an empty untitled document says what to do"
        );
    });
    editor.read_with(cx, |editor, _| {
        assert_eq!(editor.text(), "", "the placeholder is not text");
        assert_eq!(editor.selection(), 0..0, "nor does it move the caret");
    });
    act(cx, window, |window, cx| window.input("a", cx));
    act(cx, window, |window, _| {
        assert!(
            window.try_find("empty-placeholder").is_none(),
            "any text hides the placeholder"
        );
    });
    editor.read_with(cx, |editor, _| assert_eq!(editor.text(), "a"));
}

#[gpui_kit::test]
fn the_welcome_document_closes_without_asking(cx: &mut TestAppContext) {
    let (_, workspace) = open_document(cx, Document::untitled(), &crate::welcome::text());
    let editor = workspace.read_with(cx, |w, _| w.editor().clone());
    editor.read_with(cx, |e, _| assert!(!e.asks_before_closing()));
}
