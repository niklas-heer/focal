<p align="center">
  <img src="docs/images/icon.png" alt="Focal's icon" width="128" height="128">
</p>

<h1 align="center">Focal</h1>

<p align="center">
  <b>A calm, native Markdown editor for macOS and Linux that you open from the terminal.</b><br>
  Your <code>.md</code> files, beautifully rendered as you write, and saved exactly as you wrote them.
</p>

<p align="center">
  <a href="https://focal.nheer.io/#demo">Try the demo</a> ·
  <a href="https://github.com/niklas-heer/focal/releases/latest">Download</a> ·
  <a href="#install">Install</a> ·
  <a href="#features">Features</a> ·
  <a href="#keyboard-shortcuts">Shortcuts</a> ·
  <a href="docs/design.md">Design</a>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/hero-dark.png">
    <img src="docs/images/hero-light.png" alt="Focal showing a document with a heading, a tip, a task list, a table and typeset math. The caret sits in the word “bold”, so its asterisks are visible." width="880">
  </picture>
</p>

Focal brings together the calm of [iA Writer](https://ia.net/writer) and the live rendering of [Bear](https://bear.app). Markdown looks the way it will read: headings are headings, tables are tables, math is typeset. Put the caret into a word and its syntax appears so you can edit it; move away and it hides again.

It works on plain Markdown files wherever they live: your notes folder, a Git repository, or the file an agent just wrote. Nothing is imported into a library, and Focal never reformats your text.

**[Try a review in your browser](https://focal.nheer.io/#demo)** and step through a sample edit word by word. Add notes and copy them as a prompt for your agent.

**[Watch the 54-second film](https://youtu.be/RAGhqeU2rJ0)** on YouTube: one file opened from the terminal, its Markdown appearing under the caret, focus mode, an agent's edit marked word by word, and a note copied back to the agent.

[![A thumbnail for the film on YouTube: "Same Markdown file" over the raw file in a terminal on the left and the same file rendered in Focal on the right, with a "Watch the film, 0:54" button.](docs/images/video.webp)](https://youtu.be/RAGhqeU2rJ0)

- **Native.** Written in Rust and drawn on the GPU with [GPUI](https://gpui.rs), using OS services (macOS spelling, grammar and Writing Tools; Wayland/X11 and XDG portals on Linux). No web view, no Electron.
- **Your files, untouched, and safe.** The file on disk is the document, saved byte for byte as you wrote it, and never written half or over someone else's changes.
- **At home with agents.** Live reload, word-by-word change marks and review notes make Focal a calm place to read, and steer, what an agent writes.

## Install

### macOS

Focal runs on Macs with Apple Silicon and macOS 14 Sonoma or later.

**With Homebrew**, which also puts the `focal` command on your PATH:

```sh
brew install --cask niklas-heer/tap/focal
```

**Or download** the `.zip` from the [latest release](https://github.com/niklas-heer/focal/releases/latest), move `Focal.app` to Applications, and choose **Focal ▸ Install Command Line Tool…** to get the `focal` command.

Focal keeps itself up to date on macOS: when a new version is out, it asks before downloading it. You can turn the check off in Settings.

### Linux (Wayland and X11)

Download `focal-<version>-linux-x86_64.tar.xz` from the [latest release](https://github.com/niklas-heer/focal/releases/latest), extract it, and run the installer:

```sh
tar -xf focal-*-linux-x86_64.tar.xz
./focal/install.sh
```

The download runs on 64-bit Intel and AMD systems with glibc 2.28 or later, such as Debian 12, Ubuntu 22.04 and newer. It needs a Vulkan driver, `libxcb`, `libxkbcommon` and `libxkbcommon-x11`, which most desktops already have (on Debian and Ubuntu: `libxcb1`, `libxkbcommon0` and `libxkbcommon-x11-0`). To update, download the new version and run its installer again.

This installs the `focal` binary, desktop entry (`focal.desktop`), and icon into `~/.local` (pass `--prefix /usr` with `sudo` for a system-wide install).

On Linux, Focal uses `Ctrl` in place of `⌘` for shortcuts (`Ctrl+Alt+S` toggles the sidebar), follows your desktop's light or dark preference through the XDG portal, and stores config in `~/.config/focal`. Optional system tools add extra features: `hunspell` (or `enchant-2`) with dictionaries for spell checking, `wl-clipboard` (or `xclip`) for HTML copy and paste, `zenity` for confirmation dialogs, and Chrome, Chromium, or WeasyPrint for PDF export.

## Use it from the terminal

```sh
focal notes.md          # open a file (it is created when you first save)
focal ~/Notes           # open a folder, with a sidebar of its Markdown files
cat draft.md | focal    # open piped text as a new document
focal --wait msg.md     # wait until the window closes, so it works as $EDITOR
```

Focal runs as one app: every `focal` call opens a window in it, and an open file comes to the front instead of opening twice. In Finder, Focal is offered under **Open With** for Markdown files.

The first launch opens a short Welcome document that shows Focal at work; **Help ▸ Focal Help** opens it again, offline. Windows remember their size and place.

## Features

### Writing

- **Live rendering.** Bold, italics, links, code, highlights, lists, checkboxes, quotes and headings look finished while you type. Syntax shows only where the caret is.
- **Your file stays yours.** What is on disk is the document. Focal styles it on screen and saves your bytes untouched, in their encoding and line endings. Edits save automatically.
- **Nothing lost.** Saves are written beside your file and then take its place in one step, keeping its permissions and Finder tags, so a crash or a full disk never leaves half a file. Untitled text is kept as a draft until you save or discard it, and a save that fails keeps the window open and says why.
- **Live reload.** When Git, an agent or another editor changes the file, Focal reloads it. If you both changed it, Focal never writes over theirs: it asks which version to keep.
- **See what changed.** After an agent rewrites the file, Focal marks what is new, word by word, with a bar beside each changed line; a pill at the bottom right counts the changes and steps through them (⌥⌘↓, ⌥⌘↑). **View ▸ Changes ▸ Compare with Last Commit** shows the changes since `git`'s last commit instead.
- **Review notes for agents.** Select a passage and choose **Add Note…** (⌥⌘M, or right-click): the note goes into `NAME.review.md` beside the file, never into the file itself. The **Notes** tab lists them, and **Copy for Agent** hands them to your agent as a prompt.
- **Paste that knows Markdown.** Pasting a URL over selected text makes a link, rich text from a browser becomes Markdown (⌥⇧⌘V pastes plain text), and pasted or dropped images are saved in `assets/` beside the file.
- **Tables you edit as tables.** Every table is a grid. Tab and Return move between cells, rows and columns can be added, moved, deleted and aligned, and the Markdown is rewritten neatly aligned.
- **Spelling, grammar and Apple's Writing Tools.** macOS's own checker underlines misspelled words in red and grammar issues in green, and corrects typos as you finish a word. **Edit ▸ Writing Tools** proofreads, rewrites or summarizes the selection, or the whole document.
- **Style tools, after iA Writer.** **View ▸ Syntax Highlight** colors adjectives, nouns, adverbs, verbs or conjunctions, and **View ▸ Style Check** underlines filler words, clichés and redundancies, in English and German.
- **A bar that stays out of the way.** Move the pointer to the bottom edge for the formatting bar; its buttons light up for what is in effect at the caret, and it folds into a menu in a narrow window. Typing hides it again.
- **Find and replace**, **Go to Heading** (⇧⌘O), undo that understands lists and tables, and ⌘←, ⌘→ and ⌘⌫ that work on the line you see, even in a long wrapped paragraph.
- **Vim and Helix keys**, if your fingers want them: Vim's normal, insert and visual modes with counts, operators, motions, text objects, `.` and `:w`, or Helix's select-then-act editing (`w`, `x`, `mi`, `d`, `c`, `y`). Choose in **Settings ▸ Writing** or **Edit ▸ Editing Keys**; ⌘ shortcuts keep working. A card shows what each waiting key can do, `space` (Helix) or `\` (Vim) opens a menu of Focal's commands, `:` lists commands as you type, and **Help ▸ Editing Keys** shows them all.

### Focus

<img src="docs/images/focus-mode.png" alt="Focus mode: only the paragraph with the caret is dark, the rest of the page is faded" width="880">

**The info panel** (ⓘ in the corner, or ⌥⌘I) counts words, characters, sentences and reading time, tells you about the file, and puts light or dark, the typeface, text size, focus mode and your editing keys one click away. Its **Outline** tab (⌥⌘O) lists the headings; click one to go there. Its **Recent** tab lists what you opened lately. Set a **word goal** there too, and the bar shows how far along you are.

**Focus mode** (⌘D) fades everything but the sentence or paragraph you are writing, and keeps your line in the middle of the window. The page is a single quiet column in the iA Writer typefaces, in light or dark mode as your Mac is set.

### Diagrams, math and more

<img src="docs/images/diagrams.png" alt="A Mermaid flowchart and a Vega-Lite bar chart drawn in place, in dark mode" width="880">

Code blocks with a diagram language draw in place, in Focal's colors, light or dark. Put the caret in one to edit its source with a live preview.

- **Diagrams:** Mermaid (all 22 diagram types), Graphviz, Svgbob, Pikchr, WaveDrom, Vega and Vega-Lite, GeoJSON and TopoJSON maps, and STL models, all drawn by Focal itself. D2 and PlantUML work when their tools are installed (see [below](#optional-diagram-tools)).
- **Math:** `$…$`, `$$…$$` and the other common notations, typeset with MathJax.
- Front matter, footnotes with previews, callouts and alerts, foldable sections, `[[wiki links]]`, tags, emoji shortcodes and tables of contents.

### Images

<img src="docs/images/image-viewer.png" alt="The image viewer: a bar chart fills the window, zoomed in, with controls for the previous and next image, zoom, fit, Open in Preview and close" width="880">

Images show in place, sized to the column; Retina screenshots appear at their true size, as in Preview. To look closer, press **⌘Y** or click the button that appears over an image: it fills the window, a pinch, ⌘-scroll or ⌘+ zooms in where you point, dragging pans, and a double click goes back to fit. ← and → step through the document's images, and **Open in Preview** hands the file on. Images from the web are downloaded once and kept, with their space held while they load.

### Folders

<img src="docs/images/folder-mode.png" alt="Folder mode: a sidebar lists the folder's Markdown files, and a wiki link points to another note" width="880">

Open a folder to get a sidebar of its Markdown files (⌃⌘S), a quick switcher (⌘P), and `[[wiki links]]` between notes. The info panel lists the files **linking here** (View ▸ Linked From…). ⌘-click a link to follow it and ⌘[ to come back; a link to a heading, such as `[[Design#Goals]]` or `[Goals](design.md#goals)`, lands on it. A single file gets the sidebar and switcher too, listing the Markdown files beside it. Like Bear, the sidebar lists your `#tags` (and front matter `tags:`), nested ones under their parents; click one to see only its notes.

### Every Markdown dialect

Whatever wrote the file, it should look right. Focal reads GitHub-flavored Markdown, plus what GitLab, Obsidian, Pandoc, MkDocs, Docusaurus, VitePress and Markdown Extra add, the math notations language models use, and README-style HTML. Open [`examples/dialects.md`](examples/dialects.md) to see them side by side.

### Sharing

- **Export as HTML** (⇧⌘E): one standalone page in Focal's typography, with math and diagrams included.
- **Export as PDF** and **Print** (⌥⌘P): the same page laid out for paper.
- **Copy as HTML** (⌥⇧⌘C): paste formatted text, math and diagrams into mail or a word processor.

## Keyboard shortcuts

**Files and windows**

| Shortcut | Does |
| --- | --- |
| ⌘N, ⌘O | New window, open a file or folder (File ▸ Open Recent lists recent ones) |
| ⌘P | Quick switcher |
| ⌃⌘S | Sidebar |
| ⌥⌘R | Show the file in Finder |
| ⇧⌘E, ⌥⇧⌘C | Export as HTML, copy as HTML |
| ⌥⌘P | Print (File ▸ Export as PDF… writes a PDF) |
| ⌘, | Settings |

**Writing**

| Shortcut | Does |
| --- | --- |
| ⌘B, ⌘I, ⇧⌘X, ⇧⌘H, ⌘E | Bold, italic, strikethrough, highlight, inline code |
| ⌘K | Insert a link |
| ⌘1 to ⌘6, ⌘0 | Heading level, back to a paragraph |
| ⌥⇧⌘V | Paste as plain text |
| ⌘F, ⌥⌘F | Find, find and replace |
| ⌘G, ⇧⌘G | Next match, previous match |
| ⌥⌘M | Add a review note |

**Moving around**

| Shortcut | Does |
| --- | --- |
| ⇧⌘O | Go to a heading |
| ⌘-click, ⌘↩ | Follow a link, wiki link or footnote |
| ⌘[ | Go back |
| ⌥⌘↓, ⌥⌘↑ | Next change, previous change |
| ⌘←, ⌘→ | Start or end of the line you see |

**Looking**

| Shortcut | Does |
| --- | --- |
| ⌘D | Focus mode |
| ⌘=, ⌘− | Bigger or smaller text |
| ⇧⌘L | Switch between light and dark |
| ⌥⌘I, ⌥⌘O | Info panel, outline |
| ⌘Y | View the image at the caret; in the viewer, + and − zoom, 0 fits, 1 is actual size, ← and → step, Esc closes |

Lists, tasks, quotes, tables, code and math blocks are in the **Format** menu and in the bar at the bottom of the window.

## Settings

Focal keeps its settings few (⌘,): light, dark or the system's appearance, the typeface for prose (iA Writer Quattro, Duo or Mono, Charter, Libron, Georgia, Palatino, Avenir Next, Helvetica Neue, SF Pro, Menlo, Commit Mono, JetBrains Mono, or any font you have) and for code (iA Writer Mono, Commit Mono, JetBrains Mono, Menlo, Monaco, PT Mono, or any monospaced font you have) with a live preview, text size, line length, what focus mode keeps bright, typewriter scrolling, grammar checking, automatic spelling correction, syntax highlight and the style check, the folder pasted images go to, Vim or Helix keys, update checks and the `focal` command.

### Optional diagram tools

Two diagram languages need a tool on your Mac. Without it, their blocks stay code:

| Language | Install |
| --- | --- |
| D2 | `brew install d2` |
| PlantUML | `brew install plantuml` |

With `brew install graphviz`, Graphviz blocks use the real `dot`, which reads every DOT feature. **Settings ▸ Diagrams** shows what your Mac has.

## Privacy

Focal has no accounts and sends no analytics. It goes online only to check for updates on macOS (which you can turn off) and to download images a document links to on the web. Diagrams and math are drawn on your computer. On macOS, spelling, grammar and Writing Tools use the system's own services, which follow your Apple Intelligence and privacy settings. On Linux, spelling uses `hunspell` or `enchant-2` on your machine.

The [website](https://focal.nheer.io/) is separate from the app. It keeps anonymous daily totals of a few fixed actions, and [its guide](site/README.md#daily-totals) lists them all.

## Status

Focal is young and used daily by its author; the [releases](https://github.com/niklas-heer/focal/releases) say what each version brought. Expect rough edges, and please [open an issue](https://github.com/niklas-heer/focal/issues) when you find one. The [design document](docs/design.md) describes where it is going.

## Building from source

You need [mise](https://mise.jdx.dev) and rustup on macOS (Apple Silicon) or Linux (with Wayland/X11, Vulkan, `fontconfig`, `xkbcommon`, and ALSA development headers). The Rust toolchain is pinned in `rust-toolchain.toml`.

```sh
mise run install-app                   # macOS: build Focal.app and copy it to /Applications
mise run install-linux                 # Linux: build release binary and install into ~/.local
mise run run -- examples/showcase.md   # run a development build on a file
mise run check                         # formatting, Clippy and tests
mise run stress                        # timings on a 5,000-line document
mise run clean                         # remove debug builds (they are large)
```

Set `FOCAL_TRACE=1` to print parse and restyle times for every change, and `FOCAL_APPEARANCE=light` or `dark` to check one palette regardless of the system.

Focal is written in Rust with [GPUI](https://gpui.rs), the GPU-accelerated UI framework from the [Zed](https://zed.dev) editor, through [GPUI Kit](https://crates.io/crates/gpui-kit). Further reading:

- [Design](docs/design.md): goals, architecture and milestones.
- [Decision records](decisions/): lasting choices and why they were made (managed with [vrdx](https://github.com/niklas-heer/vrdx)).
- [GPUI spike findings](docs/gpui-spike.md) and [TextKit findings](docs/spikes/2026-09-29-m0-textkit.md): how the stack was chosen.
- [Website guide](site/README.md): how focal.nheer.io is built, tested and published.
- [RELEASE.md](RELEASE.md): how releases are made. [AGENTS.md](AGENTS.md): guidance for coding agents.

An earlier Focal was an Electron, React and CodeMirror prototype. It stalled on rendering that broke while scrolling and survives in Git history at commit `a72a464`.

## License

[MIT](LICENSE). The bundled iA Writer typefaces are licensed under the [SIL Open Font License 1.1](assets/fonts/LICENSE.md), as are [Commit Mono](assets/fonts/CommitMono-LICENSE.txt), [JetBrains Mono](assets/fonts/JetBrainsMono-OFL.txt) and [Libron](assets/fonts/Libron-OFL.txt). The icons are [Lucide](https://lucide.dev)'s, under the [ISC license](assets/icons/LICENSE).
