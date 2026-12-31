//! The window's root: the editor, the bottom bar and the sidebar of files,
//! for a folder or for the folder around a single file.

use std::path::PathBuf;
use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Animation, AnimationExt as _, AnyElement, App, AppContext as _, Context, Entity,
    Focusable as _, FontWeight, InteractiveElement as _, IntoElement, KeyBinding, KeyDownEvent,
    MouseMoveEvent, ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, Task,
    TestSupportExt as _, Window, WindowControlArea, actions, div, px,
};

use crate::bar;
use crate::document::Document;
use crate::editor::AfterSave;
use crate::editor::{Editor, EditorEvent, ToggleFocusMode};
use crate::find_bar::{Find, FindAndReplace, FindBar, FindBarEvent, FindNext, FindPrevious};
use crate::folder;
use crate::instance::Request;
use crate::switcher::{GoToHeading, PickItem, QuickOpen, Switcher, SwitcherEvent};
use crate::theme::Theme;
use crate::viewer::{ImageViewer, ViewedImage, ViewerEvent};

mod keys;
mod notes_tab;
mod panel;

pub use keys::ShowEditingKeys;
pub use panel::{
    OpenNotesFile, PanelTab, ShowLinkedFrom, ShowNotes, ToggleDarkMode, ToggleInfo, ToggleOutline,
    ToggleRecent,
};

actions!(focal, [ToggleSidebar, GoBack, Minimize, Zoom]);

pub fn bind_keys(cx: &mut App) {
    keys::bind_keys(cx);
    cx.bind_keys([
        KeyBinding::new(secondary!("m"), Minimize, None),
        KeyBinding::new(secondary!("alt-i"), ToggleInfo, None),
        KeyBinding::new(secondary!("alt-o"), ToggleOutline, None),
        KeyBinding::new(secondary!("shift-l"), ToggleDarkMode, None),
        #[cfg(target_os = "macos")]
        KeyBinding::new("ctrl-cmd-s", ToggleSidebar, None),
        #[cfg(not(target_os = "macos"))]
        KeyBinding::new("ctrl-alt-s", ToggleSidebar, None),
        KeyBinding::new(secondary!("["), GoBack, None),
    ]);
}

const SIDEBAR_WIDTH: f32 = 240.;
/// How long the file list waits for a burst of changes to settle.
const RESCAN_SETTLE: Duration = Duration::from_millis(200);

/// A folder, its Markdown files and the sidebar listing them: the folder
/// opened in folder mode, or the one around a single file.
struct Folder {
    root: PathBuf,
    /// [`folder::Depth::Tree`] for folder mode, [`folder::Depth::Level`]
    /// beside a single file.
    depth: folder::Depth,
    /// Relative to `root`.
    files: Vec<PathBuf>,
    /// Each tag in the files, with the files that carry it.
    tags: Vec<(String, Vec<PathBuf>)>,
    /// The links between the files, by the file they lead to.
    backlinks: std::collections::HashMap<PathBuf, Vec<folder::Backlink>>,
    sidebar: bool,
    _watch: Option<(notify::RecommendedWatcher, Task<()>)>,
    /// Reads the files' tags in the background; kept to keep it running.
    #[allow(dead_code)]
    tagging: Option<Task<()>>,
}

impl Folder {
    /// Whether `path` is one of the files this folder lists, so following a
    /// link to it stays in this window.
    fn holds(&self, path: &std::path::Path) -> bool {
        match self.depth {
            folder::Depth::Tree => path.starts_with(&self.root),
            folder::Depth::Level => path.parent() == Some(self.root.as_path()),
        }
    }
}

/// How long the bar stays after the pointer leaves it.
const BAR_LINGER: Duration = Duration::from_secs(1);
const BAR_FADE: Duration = Duration::from_millis(150);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Bar {
    Hidden,
    /// Shown for the n-th time, which names its fade-in animation.
    Shown(u32),
    Leaving(u32),
}

pub struct Workspace {
    editor: Entity<Editor>,
    bar: Bar,
    shows: u32,
    bar_timer: Option<Task<()>>,
    folder: Option<Folder>,
    switcher: Option<(Entity<Switcher>, gpui_kit::Subscription)>,
    /// Kept alive to receive the editor's events.
    editor_events: gpui_kit::Subscription,
    /// Where followed links and jumps came from, for "back": the file and
    /// the selection in it.
    history: Vec<(Option<PathBuf>, std::ops::Range<usize>)>,
    find_bar: Option<(Entity<FindBar>, gpui_kit::Subscription)>,
    /// The find bar's query when it closed, for ⌘G.
    last_query: Option<String>,
    /// The panel at the right edge, when open.
    panel: Option<PanelTab>,
    /// The key reference, while it is open, and its focus.
    key_reference: Option<gpui_kit::FocusHandle>,
    /// The sidebar shows only files with this tag.
    tag_filter: Option<String>,
    /// The image viewer, while it is open.
    viewer: Option<(Entity<ImageViewer>, gpui_kit::Subscription)>,
}

impl Workspace {
    pub fn new(
        document: Document,
        text: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let editor = cx.new(|cx| Editor::new(document, text, window, cx));
        crate::settings::follow_appearance(window, cx);
        let events = cx.subscribe_in(&editor, window, Self::editor_event);
        Self {
            editor,
            bar: Bar::Hidden,
            shows: 0,
            bar_timer: None,
            folder: None,
            switcher: None,
            editor_events: events,
            history: Vec::new(),
            find_bar: None,
            last_query: None,
            panel: None,
            key_reference: None,
            tag_filter: None,
            viewer: None,
        }
    }

    fn editor_event(
        &mut self,
        _: &Entity<Editor>,
        event: &EditorEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let editor = self.editor.read(cx);
        let here = editor.path().map(PathBuf::from);
        match event {
            EditorEvent::Jumped(from) => self.history.push((here, from.clone())),
            EditorEvent::Searched(query) => self.last_query = Some(query.clone()),
            EditorEvent::NotesChanged => cx.notify(),
            EditorEvent::ViewImages(images, index) => {
                self.open_viewer(images.clone(), *index, window, cx);
            }
            EditorEvent::Open(path, fragment) => {
                let in_folder = self
                    .folder
                    .as_ref()
                    .is_some_and(|folder| folder.holds(path));
                if in_folder {
                    let from = (here, editor.selection.clone());
                    if self.open_file_at(path.clone(), fragment.as_ref(), window, cx) {
                        self.history.push(from);
                    }
                } else {
                    // The window list reads every workspace, this one too.
                    let request = Request {
                        path: Some(path.clone()),
                        fragment: fragment.clone(),
                        ..Request::default()
                    };
                    cx.defer(move |cx| crate::windows::open(request, None, cx));
                }
            }
        }
    }

    /// Puts the caret on the heading `fragment` names, if the document has
    /// one, without recording a jump.
    pub(crate) fn reveal(
        &mut self,
        fragment: &focal_core::links::Fragment,
        cx: &mut Context<Self>,
    ) {
        self.editor
            .update(cx, |editor, cx| editor.reveal_fragment(fragment, cx));
    }

    /// Returns to where the last followed link or jump came from.
    fn go_back(&mut self, _: &GoBack, window: &mut Window, cx: &mut Context<Self>) {
        let Some((path, selection)) = self.history.pop() else {
            return;
        };
        if let Some(path) = path
            && self.editor.read(cx).path() != Some(path.as_path())
        {
            self.open_file(path, window, cx);
        }
        self.editor
            .update(cx, |editor, cx| editor.select(selection, cx));
    }

    /// Tells the editor which files its wiki links can reach.
    fn share_files(&self, cx: &mut Context<Self>) {
        if let Some(folder) = &self.folder {
            let (root, files) = (folder.root.clone(), folder.files.clone().into());
            self.editor
                .update(cx, |editor, cx| editor.set_link_files(root, files, cx));
        }
    }

    /// Opens `root` in folder mode, with its most recently changed Markdown
    /// file, or a new `Untitled.md` in it.
    pub fn new_folder(root: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let files = folder::scan(&root, folder::Depth::Tree, folder::SCAN_LIMIT);
        let untitled = root.join("Untitled.md");
        let newest = folder::newest(&root, &files).map(|file| root.join(file));
        // A file Focal cannot read (not UTF-8) gives way to a new one, with
        // the reason shown.
        let (opened, failure) = match newest.map(Document::open) {
            Some(Ok(opened)) => (Some(opened), None),
            Some(Err(error)) => (None, Some(format!("Could not open: {error:#}"))),
            None => (None, None),
        };
        let (document, text) = opened
            .or_else(|| Document::open(untitled).ok())
            .unwrap_or_else(|| (Document::untitled(), String::new()));
        window.set_window_title(&document.title());
        let mut this = Self::new(document, text, window, cx);
        if let Some(failure) = failure {
            this.editor
                .update(cx, |editor, cx| editor.show_error(failure, cx));
        }
        this.folder = Some(Self::watched_folder(root, folder::Depth::Tree, files, cx));
        this.share_files(cx);
        this.index_folder(cx);
        this
    }

    /// A folder whose file list follows changes on disk.
    fn watched_folder(
        root: PathBuf,
        depth: folder::Depth,
        files: Vec<PathBuf>,
        cx: &mut Context<Self>,
    ) -> Folder {
        let watching = crate::document::WATCH_FILES.then(|| folder::watch(&root, depth));
        let watch = match watching.transpose() {
            Ok(Some((watcher, events))) => {
                Some((watcher, Self::rescan_on(events, root.clone(), depth, cx)))
            }
            Ok(None) => None,
            Err(error) => {
                eprintln!(
                    "focal: not watching {} for changes: {error:#}",
                    root.display()
                );
                None
            }
        };
        Folder {
            root,
            depth,
            files,
            tags: Vec::new(),
            backlinks: std::collections::HashMap::new(),
            sidebar: false,
            _watch: watch,
            tagging: None,
        }
    }

    /// The window's folder: folder mode's, or else the folder around its
    /// file, listed the first time it is asked for. An untitled document has
    /// none.
    fn folder(&mut self, cx: &mut Context<Self>) -> Option<&mut Folder> {
        if self.folder.is_none() {
            let root = self.editor.read(cx).path()?.parent()?.to_path_buf();
            let files = folder::scan(&root, folder::Depth::Level, folder::SCAN_LIMIT);
            self.folder = Some(Self::watched_folder(root, folder::Depth::Level, files, cx));
            self.index_folder(cx);
        }
        self.folder.as_mut()
    }

    /// Rescans the folder after each settled burst of changes.
    fn rescan_on(
        events: async_channel::Receiver<()>,
        root: PathBuf,
        depth: folder::Depth,
        cx: &mut Context<Self>,
    ) -> Task<()> {
        cx.spawn(async move |this, cx| {
            while events.recv().await.is_ok() {
                cx.background_executor().timer(RESCAN_SETTLE).await;
                while events.try_recv().is_ok() {}
                let scan_root = root.clone();
                let files = cx
                    .background_executor()
                    .spawn(async move { folder::scan(&scan_root, depth, folder::SCAN_LIMIT) })
                    .await;
                let updated = this.update(cx, |this, cx| {
                    if let Some(folder) = &mut this.folder {
                        folder.files = files;
                        this.share_files(cx);
                        this.index_folder(cx);
                        cx.notify();
                    }
                });
                if updated.is_err() {
                    break;
                }
            }
        })
    }

    /// Reads the folder's tags and links in the background; a tag filter
    /// whose tag is gone is cleared.
    fn index_folder(&mut self, cx: &mut Context<Self>) {
        let Some(folder) = &mut self.folder else {
            return;
        };
        let (root, files) = (folder.root.clone(), folder.files.clone());
        folder.tagging = Some(cx.spawn(async move |this, cx| {
            let tags = cx
                .background_executor()
                .spawn(async move {
                    (
                        folder::tags(&root, &files),
                        folder::backlinks(&root, &files),
                    )
                })
                .await;
            let (tags, backlinks) = tags;
            this.update(cx, |this, cx| {
                if this
                    .tag_filter
                    .as_ref()
                    .is_some_and(|filter| !tags.iter().any(|(tag, _)| tag == filter))
                {
                    this.tag_filter = None;
                }
                if let Some(folder) = &mut this.folder {
                    folder.tags = tags;
                    folder.backlinks = backlinks;
                    cx.notify();
                }
            })
            .ok();
        }));
    }

    /// The links to `path` from the other files this window lists, or
    /// `None` when it lists none.
    pub(crate) fn backlinks_for(&self, path: &std::path::Path) -> Option<&[folder::Backlink]> {
        let folder = self.folder.as_ref()?;
        let relative = path.strip_prefix(&folder.root).ok()?;
        Some(folder.backlinks.get(relative).map_or(&[], Vec::as_slice))
    }

    /// The root the window's files are listed under.
    pub(crate) fn folder_root(&self) -> Option<&std::path::Path> {
        self.folder.as_ref().map(|folder| folder.root.as_path())
    }

    /// Saves the current file, then opens `path` in its place.
    pub fn open_file(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.open_file_at(path, None, window, cx);
    }

    /// Saves the current file, then opens `path` in its place with the caret
    /// on the heading `fragment` names. Tells whether it opened now; unsaved
    /// text that cannot be saved asks first, and opens the file itself once
    /// answered.
    fn open_file_at(
        &mut self,
        path: PathBuf,
        fragment: Option<&focal_core::links::Fragment>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.editor.read(cx).path() == Some(path.as_path()) {
            if let Some(fragment) = fragment {
                self.reveal(fragment, cx);
            }
            return true;
        }
        let after = AfterSave::Open(path.clone(), fragment.cloned());
        if !self
            .editor
            .update(cx, |editor, cx| editor.may_leave(after, window, cx))
        {
            return false;
        }
        let (document, text) = match Document::open(path) {
            Ok(opened) => opened,
            Err(error) => {
                self.editor.update(cx, |editor, cx| {
                    editor.show_error(format!("Could not open the file: {error:#}"), cx);
                });
                return false;
            }
        };
        let title = document.title();
        self.editor = cx.new(|cx| Editor::new(document, text, window, cx));
        self.editor_events = cx.subscribe_in(&self.editor, window, Self::editor_event);
        self.share_files(cx);
        if let Some((bar, _)) = &self.find_bar {
            let editor = self.editor.clone();
            bar.update(cx, |bar, cx| bar.set_editor(editor, cx));
        }
        window.set_window_title(&title);
        let handle = self.editor.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        if let Some(fragment) = fragment {
            self.reveal(fragment, cx);
        }
        cx.notify();
        true
    }

    fn quick_open(&mut self, _: &QuickOpen, window: &mut Window, cx: &mut Context<Self>) {
        let Some(folder) = self.folder(cx) else {
            return;
        };
        let root = folder.root.clone();
        let mut files = folder.files.clone();
        // The most recently changed first.
        files.sort_by_cached_key(|file| {
            std::cmp::Reverse(
                std::fs::metadata(root.join(file))
                    .and_then(|m| m.modified())
                    .ok(),
            )
        });
        let items = files
            .iter()
            .map(|file| PickItem {
                label: file
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                detail: file
                    .parent()
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                key: file.to_string_lossy().into_owned(),
                indent: 0,
            })
            .collect();
        let on_pick =
            move |this: &mut Self, ix: usize, window: &mut Window, cx: &mut Context<Self>| {
                this.open_file(root.join(&files[ix]), window, cx);
            };
        self.open_picker(
            items,
            "Open a file…",
            "No matching files",
            on_pick,
            window,
            cx,
        );
    }

    /// Moves the caret to `at`, which ⌘[ comes back from, and gives the
    /// editor the keys again.
    fn jump_to(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let editor = self.editor.read(cx);
        self.history
            .push((editor.path().map(PathBuf::from), editor.selection.clone()));
        self.editor
            .update(cx, |editor, cx| editor.select(at..at, cx));
        let handle = self.editor.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        cx.notify();
    }

    /// "Other…" typeface: every installed family, or every monospaced one
    /// for code.
    fn choose_font(
        &mut self,
        action: &crate::settings::ChooseFont,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let slot = action.0;
        let families = crate::settings::installed_families(cx, slot);
        let items = families
            .iter()
            .map(|family| PickItem {
                label: family.clone(),
                detail: String::new(),
                key: family.clone(),
                indent: 0,
            })
            .collect();
        let on_pick = move |_: &mut Self, ix: usize, _: &mut Window, cx: &mut Context<Self>| {
            if let Some(family) = families.get(ix) {
                crate::settings::choose_installed(slot, family.clone(), cx);
            }
        };
        self.open_picker(
            items,
            "Choose a typeface…",
            "No matching typefaces",
            on_pick,
            window,
            cx,
        );
    }

    /// Lists the document's headings; choosing one moves the caret there,
    /// and ⌘[ comes back.
    fn go_to_heading(&mut self, _: &GoToHeading, window: &mut Window, cx: &mut Context<Self>) {
        let headings = focal_core::outline::outline(self.editor.read(cx).text());
        let empty = if headings.is_empty() {
            "No headings"
        } else {
            "No matching headings"
        };
        let offsets: Vec<usize> = headings.iter().map(|heading| heading.offset).collect();
        let items = headings
            .into_iter()
            .map(|heading| PickItem {
                key: heading.title.clone(),
                label: heading.title,
                detail: String::new(),
                indent: heading.level.saturating_sub(1),
            })
            .collect();
        let on_pick = move |this: &mut Self, ix: usize, _: &mut Window, cx: &mut Context<Self>| {
            let editor = this.editor.read(cx);
            this.history
                .push((editor.path().map(PathBuf::from), editor.selection.clone()));
            let at = offsets[ix];
            this.editor
                .update(cx, |editor, cx| editor.select(at..at, cx));
        };
        self.open_picker(items, "Go to a heading…", empty, on_pick, window, cx);
    }

    fn open_viewer(
        &mut self,
        images: Vec<ViewedImage>,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let viewer = cx.new(|cx| ImageViewer::new(images, index, window, cx));
        let subscription = cx.subscribe_in(&viewer, window, |this, _, event, window, cx| {
            let ViewerEvent::Dismiss = event;
            this.viewer = None;
            let handle = this.editor.read(cx).focus_handle(cx);
            window.focus(&handle, cx);
            cx.notify();
        });
        window.focus(&viewer.focus_handle(cx), cx);
        self.viewer = Some((viewer, subscription));
        cx.notify();
    }

    /// The image viewer, while it is open.
    #[cfg(test)]
    pub(crate) fn viewer(&self) -> Option<&Entity<ImageViewer>> {
        self.viewer.as_ref().map(|(viewer, _)| viewer)
    }

    fn open_picker(
        &mut self,
        items: Vec<PickItem>,
        placeholder: &'static str,
        empty: &'static str,
        on_pick: impl Fn(&mut Self, usize, &mut Window, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let switcher = cx.new(|cx| Switcher::new(items, placeholder, empty, window, cx));
        let subscription = cx.subscribe_in(&switcher, window, move |this, _, event, window, cx| {
            this.switcher = None;
            if let SwitcherEvent::Pick(ix) = event {
                on_pick(this, *ix, window, cx);
            }
            let handle = this.editor.read(cx).focus_handle(cx);
            window.focus(&handle, cx);
            cx.notify();
        });
        self.switcher = Some((switcher, subscription));
        cx.notify();
    }

    /// Opens the find bar, or focuses it, seeded with the selected text or
    /// the last query.
    fn open_find_bar(&mut self, replacing: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((bar, _)) = &self.find_bar {
            bar.update(cx, |bar, cx| bar.show(replacing, window, cx));
            return;
        }
        let seed = self
            .editor
            .read(cx)
            .selected_line_text()
            .or_else(|| self.last_query.clone());
        let editor = self.editor.clone();
        let bar = cx.new(|cx| FindBar::new(editor, seed, replacing, window, cx));
        let subscription = cx.subscribe_in(&bar, window, |this, bar, event, window, cx| {
            let FindBarEvent::Dismiss = event;
            this.last_query = Some(bar.read(cx).query(cx)).filter(|q| !q.is_empty());
            this.find_bar = None;
            this.editor
                .update(cx, |editor, cx| editor.set_query(None, cx));
            let handle = this.editor.read(cx).focus_handle(cx);
            window.focus(&handle, cx);
            cx.notify();
        });
        self.find_bar = Some((bar, subscription));
        cx.notify();
    }

    fn find(&mut self, _: &Find, window: &mut Window, cx: &mut Context<Self>) {
        self.open_find_bar(false, window, cx);
    }

    fn find_and_replace(
        &mut self,
        _: &FindAndReplace,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_find_bar(true, window, cx);
    }

    /// The next or previous match, with or without the find bar.
    fn find_step(&mut self, forward: bool, cx: &mut Context<Self>) {
        if let Some((bar, _)) = &self.find_bar {
            bar.update(cx, |bar, cx| bar.step(forward, cx));
        } else if let Some(query) = self.last_query.clone() {
            self.editor
                .update(cx, |editor, cx| editor.find_again(query, forward, cx));
        }
    }

    fn toggle_sidebar(&mut self, _: &ToggleSidebar, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(folder) = self.folder(cx) {
            folder.sidebar = !folder.sidebar;
            cx.notify();
        }
    }

    fn render_sidebar(&self, theme: &Theme, cx: &Context<Self>) -> Option<AnyElement> {
        let folder = self.folder.as_ref().filter(|f| f.sidebar)?;
        let current = self.editor.read(cx).path().map(PathBuf::from);
        let folder_name = folder.root.file_name().map_or_else(
            || folder.root.to_string_lossy().into_owned(),
            |name| name.to_string_lossy().into_owned(),
        );
        // With a tag chosen, only the files that carry it.
        let tagged = self.tag_filter.as_ref().and_then(|filter| {
            folder
                .tags
                .iter()
                .find(|(tag, _)| tag == filter)
                .map(|(_, files)| files)
        });
        let files = folder
            .files
            .iter()
            .enumerate()
            .filter(|(_, file)| tagged.is_none_or(|tagged| tagged.contains(file)))
            .map(|(ix, file)| {
                Self::file_row(ix, &folder.root, file, current.as_deref(), theme, cx)
            });
        Some(
            div()
                .id("sidebar")
                .test_support()
                .flex_none()
                .w(px(SIDEBAR_WIDTH))
                .h_full()
                .flex()
                .flex_col()
                .bg(theme.code_background)
                .border_r_1()
                .border_color(theme.rule)
                .text_size(px(13.))
                .text_color(theme.text)
                // Room for the window buttons, and a handle to drag the window.
                .child(
                    div()
                        .h(px(40.))
                        .flex_none()
                        .window_control_area(WindowControlArea::Drag),
                )
                .child(
                    div()
                        .id("sidebar-folder")
                        .test_support()
                        .flex_none()
                        .px(px(16.))
                        .pb(px(8.))
                        .text_size(px(11.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.marker)
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .child(folder_name),
                )
                .child(
                    div()
                        .id("sidebar-files")
                        .flex_1()
                        .overflow_y_scroll()
                        .children(self.render_tags(folder, theme, cx))
                        .children(files)
                        .when(folder.files.is_empty(), |d| {
                            d.child(
                                div()
                                    .px(px(16.))
                                    .py(px(5.))
                                    .text_color(theme.marker)
                                    .child("No Markdown files"),
                            )
                        }),
                )
                .into_any_element(),
        )
    }

    /// One file in the sidebar: its name, its subfolder below, the open one
    /// marked.
    fn file_row(
        ix: usize,
        root: &std::path::Path,
        file: &std::path::Path,
        current: Option<&std::path::Path>,
        theme: &Theme,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let path = root.join(file);
        let selected = current == Some(path.as_path());
        let name = file
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let parent = file
            .parent()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        let hover = theme.code_background;
        div()
            .id(("file", ix))
            .test_support()
            .px(px(16.))
            .py(px(5.))
            .cursor_pointer()
            .when(selected, |d| d.bg(theme.selection))
            .when(!selected, |d| d.hover(move |style| style.bg(hover)))
            .child(name)
            .when(!parent.is_empty(), |d| {
                d.child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.marker)
                        .child(parent),
                )
            })
            .on_click(cx.listener(move |this, _, window, cx| {
                this.open_file(path.clone(), window, cx);
            }))
    }

    /// The folder's tags, Bear's way: each with how many files carry it,
    /// nested ones indented under their parents; choosing one shows only
    /// its files, choosing it again shows all.
    fn render_tags(
        &self,
        folder: &Folder,
        theme: &Theme,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        if folder.tags.is_empty() {
            return None;
        }
        let hover = theme.code_background;
        let rows = folder.tags.iter().enumerate().map(|(ix, (tag, files))| {
            let selected = self.tag_filter.as_ref() == Some(tag);
            let depth = tag.matches('/').count();
            let name = tag.rsplit('/').next().unwrap_or(tag).to_owned();
            let chosen = tag.clone();
            div()
                .id(("tag", ix))
                .test_support()
                .pl(px(
                    16. + 12. * f32::from(u8::try_from(depth).unwrap_or(u8::MAX))
                ))
                .pr(px(16.))
                .py(px(4.))
                .flex()
                .items_center()
                .gap(px(6.))
                .cursor_pointer()
                .when(selected, |d| d.bg(theme.selection))
                .when(!selected, |d| d.hover(move |style| style.bg(hover)))
                .child(
                    crate::icons::Icon::Hash
                        .element(12.)
                        .text_color(theme.marker),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .overflow_hidden()
                        .text_ellipsis()
                        .child(name),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.marker)
                        .child(files.len().to_string()),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.tag_filter = if this.tag_filter.as_ref() == Some(&chosen) {
                        None
                    } else {
                        Some(chosen.clone())
                    };
                    cx.notify();
                }))
        });
        let heading = |text: &'static str| {
            div()
                .px(px(16.))
                .pt(px(8.))
                .pb(px(4.))
                .text_size(px(11.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.marker)
                .child(text)
        };
        Some(
            div()
                .id("sidebar-tags")
                .test_support()
                .flex()
                .flex_col()
                .child(heading("Tags"))
                .children(rows)
                .child(heading(if self.tag_filter.is_some() {
                    "Tagged files"
                } else {
                    "Files"
                }))
                .into_any_element(),
        )
    }

    pub fn editor(&self) -> &Entity<Editor> {
        &self.editor
    }

    /// Whether this window shows `path`, as its file or as the folder it
    /// opened (not the folder around a single file).
    pub fn shows(&self, path: &std::path::Path, cx: &gpui_kit::App) -> bool {
        self.editor.read(cx).path() == Some(path)
            || self
                .folder
                .as_ref()
                .is_some_and(|folder| folder.depth == folder::Depth::Tree && folder.root == path)
    }

    /// Gives the editor keyboard focus.
    pub fn focus_editor(this: &Entity<Self>, window: &mut Window, cx: &mut gpui_kit::App) {
        let handle = this.read(cx).editor.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
    }

    fn hide_bar(&mut self, cx: &mut Context<Self>) {
        self.bar_timer = None;
        if self.bar != Bar::Hidden {
            self.bar = Bar::Hidden;
            self.editor
                .update(cx, |editor, cx| editor.set_bar_shown(false, cx));
            cx.notify();
        }
    }

    fn pointer_moved(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let from_bottom = window.viewport_size().height - event.position.y;
        let reach = if matches!(self.bar, Bar::Shown(_)) {
            bar::BAR_REACH
        } else {
            bar::SHOW_ZONE
        };
        if from_bottom <= px(reach) {
            self.bar_timer = None;
            if !matches!(self.bar, Bar::Shown(_)) {
                self.shows += 1;
                self.bar = Bar::Shown(self.shows);
                self.editor
                    .update(cx, |editor, cx| editor.set_bar_shown(true, cx));
                cx.notify();
            }
        } else if matches!(self.bar, Bar::Shown(_)) && self.bar_timer.is_none() {
            self.bar_timer = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(BAR_LINGER).await;
                this.update(cx, |this, cx| {
                    if let Bar::Shown(n) = this.bar {
                        this.bar = Bar::Leaving(n);
                        cx.notify();
                    }
                })
                .ok();
                cx.background_executor().timer(BAR_FADE).await;
                this.update(cx, |this, cx| this.hide_bar(cx)).ok();
            }));
        }
    }
}

impl Workspace {
    /// The bar, fading in or out, while the pointer asks for it. Focus mode
    /// keeps it out of the way while you write, but the pointer still
    /// brings it up.
    fn render_bar(&self, room: f32, theme: &Theme, cx: &Context<Self>) -> Option<AnyElement> {
        // The word count reads the whole text; only count while the bar shows.
        let (n, fading_in) = match self.bar {
            Bar::Hidden => return None,
            Bar::Shown(n) => (n, true),
            Bar::Leaving(n) => (n, false),
        };
        let editor = self.editor.read(cx);
        let state = editor.bar_state();
        let goal = crate::goals::goal(editor.path(), cx);
        let bar = div()
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .child(bar::render(&state, goal, room, theme));
        Some(if fading_in {
            bar.with_animation(("bar-in", n), Animation::new(BAR_FADE), |el, t| {
                el.opacity(t)
            })
            .into_any_element()
        } else {
            bar.with_animation(("bar-out", n), Animation::new(BAR_FADE), |el, t| {
                el.opacity(1. - t)
            })
            .into_any_element()
        })
    }
}

impl Render for Workspace {
    #[allow(clippy::too_many_lines)]
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::for_appearance(crate::settings::effective_appearance(window, cx));
        let editor = self.editor.read(cx);
        let focus_mode = editor.focus_mode();
        let sidebar = if focus_mode {
            None
        } else {
            self.render_sidebar(&theme, cx)
        };
        let corner = self.render_corner(&theme, focus_mode, cx);
        let panel = self.render_panel(&theme, cx);
        // The width the editor gets, for the bar to fit in.
        let room = f32::from(window.viewport_size().width)
            - if sidebar.is_some() { SIDEBAR_WIDTH } else { 0. }
            - if panel.is_some() {
                crate::workspace::panel::PANEL_WIDTH
            } else {
                0.
            };
        let main = div()
            .relative()
            .flex_1()
            .min_w(px(0.))
            .h_full()
            .child(self.editor.clone())
            // Where the pointer shows the bar; tests hover it.
            .child(
                div()
                    .id("bar-zone")
                    .test_support()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .h(px(bar::SHOW_ZONE)),
            )
            .children(self.render_bar(room, &theme, cx));
        div()
            .id("workspace")
            .size_full()
            .flex()
            .bg(theme.background)
            .on_mouse_move(cx.listener(Self::pointer_moved))
            // The bar never shows while you type.
            .capture_key_down(cx.listener(|this, _: &KeyDownEvent, _, cx| this.hide_bar(cx)))
            // Entering or leaving focus mode starts from a quiet page, from
            // the keys, the menu or the bar's own button.
            .capture_action(cx.listener(|this, _: &ToggleFocusMode, _, cx| this.hide_bar(cx)))
            .on_action(cx.listener(Self::show_linked_from))
            .on_action(cx.listener(Self::show_notes))
            // Esc in the note card, which the workspace draws.
            .on_action(
                cx.listener(|this, action: &crate::editor::CancelNote, window, cx| {
                    this.editor
                        .update(cx, |editor, cx| editor.cancel_note(action, window, cx));
                }),
            )
            .on_action(cx.listener(Self::open_notes_file))
            .on_action(cx.listener(|this, _: &ToggleInfo, _, cx| {
                this.toggle_panel(PanelTab::Info, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleOutline, _, cx| {
                this.toggle_panel(PanelTab::Outline, cx);
            }))
            .on_action(cx.listener(|this, action: &crate::goals::SetGoal, _, cx| {
                if let Some(path) = this.editor.read(cx).path().map(PathBuf::from) {
                    let goal = action.0;
                    crate::goals::set(&path, goal, cx);
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &ToggleRecent, _, cx| {
                this.toggle_panel(PanelTab::Recent, cx);
            }))
            .on_action(|_: &ToggleDarkMode, window, cx| Self::toggle_dark_mode(window, cx))
            .on_action(cx.listener(|this, _: &ShowEditingKeys, window, cx| {
                this.show_editing_keys(window, cx);
            }))
            .on_action(|_: &Minimize, window, _| window.minimize_window())
            .on_action(|_: &Zoom, window, _| window.zoom_window())
            .on_action(cx.listener(Self::toggle_sidebar))
            .on_action(cx.listener(Self::go_back))
            .on_action(cx.listener(Self::quick_open))
            .on_action(cx.listener(Self::go_to_heading))
            .on_action(cx.listener(Self::choose_font))
            .on_action(cx.listener(Self::find))
            .on_action(cx.listener(Self::find_and_replace))
            .on_action(cx.listener(|this, _: &FindNext, _, cx| this.find_step(true, cx)))
            .on_action(cx.listener(|this, _: &FindPrevious, _, cx| this.find_step(false, cx)))
            .children(sidebar)
            .child(main.child(corner))
            .children(panel)
            // The note being written, under its passage: outside the editor,
            // so its keys stay the note's.
            .children(self.editor.read(cx).render_note_draft(&theme))
            .when_some(self.find_bar.as_ref(), |d, (bar, _)| {
                d.child(
                    div()
                        .absolute()
                        .top(px(40.))
                        .right(px(16.))
                        .max_w(px(380.))
                        .child(bar.clone()),
                )
            })
            .when_some(self.switcher.as_ref(), |d, (switcher, _)| {
                d.child(
                    div()
                        .absolute()
                        .top(px(72.))
                        .left_0()
                        .right_0()
                        .flex()
                        .justify_center()
                        .child(switcher.clone()),
                )
            })
            .children(self.render_key_reference(&theme, cx))
            .when_some(self.viewer.as_ref(), |d, (viewer, _)| {
                d.child(viewer.clone())
            })
    }
}
