//! Printing and PDF export. On macOS, the document's page for paper
//! (`export::write_print_page`) is laid out by WebKit and handed to AppKit's
//! print system. On Linux, PDF export renders the same page through a headless
//! Chromium-family browser (or `WeasyPrint`), and Print opens it in the browser's
//! print dialog.
//!
//! On macOS, WebKit's API is reached through `objc2`, which marks its methods
//! `unsafe`; this module is one of the few that allow `unsafe` (see the
//! decision "Allow unsafe code only in named macOS bridges").
#![cfg_attr(target_os = "macos", allow(unsafe_code))]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Where a printed document goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Output {
    /// A printer chosen in the print dialog (which can also save a PDF).
    Printer,
    /// A PDF file, without asking.
    Pdf(PathBuf),
}

static JOBS: AtomicU64 = AtomicU64::new(0);

#[cfg(target_os = "macos")]
mod imp {
    use super::{JOBS, Ordering, Output, Path};

    use anyhow::Context as _;
    use objc2::MainThreadMarker;
    use objc2::rc::Retained;
    use objc2_app_kit::{
        NSApplication, NSPrintInfo, NSPrintJobSavingURL, NSPrintPanelOptions, NSPrintSaveJob,
        NSWindow,
    };
    use objc2_foundation::{NSCopying as _, NSPoint, NSRect, NSSize, NSString, NSURL};
    use objc2_web_kit::{WKWebView, WKWebViewConfiguration};

    /// A page loading in a web view that is never shown, to be printed once
    /// it has loaded. Keep it until printing has finished.
    pub struct Job {
        web: Retained<WKWebView>,
        output: Output,
        title: String,
        /// The window the print operation runs on, once it does.
        window: Option<Retained<NSWindow>>,
        /// Tells this job from a later one.
        pub id: u64,
    }

    impl Job {
        /// Starts loading `page`. Images may come from anywhere on disk, as
        /// they do in the editor.
        pub fn load(page: &Path, output: Output, title: &str) -> anyhow::Result<Self> {
            let mtm = MainThreadMarker::new().context("printing runs on the main thread")?;
            let frame = NSRect::new(NSPoint::new(0., 0.), NSSize::new(800., 600.));
            let url = NSURL::fileURLWithPath(&NSString::from_str(&page.to_string_lossy()));
            let disk = NSURL::fileURLWithPath(&NSString::from_str("/"));
            // SAFETY: a default configuration, a web view made from it on the main
            // thread (checked above), and file URLs that live through the call.
            let web = unsafe {
                let configuration = WKWebViewConfiguration::new(mtm);
                let web =
                    WKWebView::initWithFrame_configuration(mtm.alloc(), frame, &configuration);
                web.loadFileURL_allowingReadAccessToURL(&url, &disk);
                web
            };
            Ok(Self {
                web,
                output,
                title: title.to_owned(),
                window: None,
                id: JOBS.fetch_add(1, Ordering::Relaxed),
            })
        }

        /// Whether the page, with its images, is still loading.
        pub fn is_loading(&self) -> bool {
            // SAFETY: a property read on the web view this job owns.
            unsafe { self.web.isLoading() }
        }

        /// Prints the loaded page from the frontmost window: a PDF is written
        /// without asking, a printer is chosen in the print panel.
        pub fn print(&mut self) -> anyhow::Result<()> {
            let mtm = MainThreadMarker::new().context("printing runs on the main thread")?;
            let window = NSApplication::sharedApplication(mtm)
                .mainWindow()
                .context("there is no window to print from")?;
            let info = NSPrintInfo::sharedPrintInfo().copy();
            // The page's own `@page` margins apply.
            info.setTopMargin(0.);
            info.setBottomMargin(0.);
            info.setLeftMargin(0.);
            info.setRightMargin(0.);
            if let Output::Pdf(path) = &self.output {
                let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
                // SAFETY: AppKit's constant strings, which live for the program;
                // the saving URL key takes an NSURL, in the print info's own
                // mutable dictionary.
                unsafe {
                    info.setJobDisposition(NSPrintSaveJob);
                    info.dictionary().setObject_forKey(
                        &url,
                        objc2::runtime::ProtocolObject::from_ref(NSPrintJobSavingURL),
                    );
                }
            }
            let paper = info.paperSize();
            // SAFETY: the web view has loaded; the operation is run as a sheet on
            // a window of this app, without a delegate or callback.
            unsafe {
                let operation = self.web.printOperationWithPrintInfo(&info);
                operation.setJobTitle(Some(&NSString::from_str(&self.title)));
                let to_printer = self.output == Output::Printer;
                operation.setShowsPrintPanel(to_printer);
                operation.setShowsProgressPanel(to_printer);
                operation.printPanel().setOptions(
                    NSPrintPanelOptions::ShowsCopies
                        | NSPrintPanelOptions::ShowsPageRange
                        | NSPrintPanelOptions::ShowsPaperSize
                        | NSPrintPanelOptions::ShowsOrientation
                        | NSPrintPanelOptions::ShowsScaling
                        | NSPrintPanelOptions::ShowsPreview,
                );
                // WebKit lays the page out for the view's size; without one it
                // prints blank pages.
                if let Some(view) = operation.view() {
                    view.setFrame(NSRect::new(NSPoint::new(0., 0.), paper));
                }
                operation.runOperationModalForWindow_delegate_didRunSelector_contextInfo(
                    &window,
                    None,
                    None,
                    std::ptr::null_mut(),
                );
            }
            self.window = Some(window);
            Ok(())
        }

        /// Whether the print panel or progress sheet is still open.
        pub fn sheet_open(&self) -> bool {
            self.window
                .as_ref()
                .is_some_and(|window| window.attachedSheet().is_some())
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    use std::process::{Command, Stdio};
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;

    use anyhow::{Context as _, bail};

    use super::{JOBS, Ordering, Output, Path, PathBuf};

    const CHROMIUM_BROWSERS: &[&str] = &[
        "google-chrome-stable",
        "chromium",
        "google-chrome",
        "chromium-browser",
        "brave",
        "brave-browser",
        "microsoft-edge",
        "ardia",
    ];

    pub struct Job {
        page: PathBuf,
        output: Output,
        running: Arc<AtomicBool>,
        pub id: u64,
    }

    impl Job {
        #[allow(clippy::unnecessary_wraps)]
        pub fn load(page: &Path, output: Output, _title: &str) -> anyhow::Result<Self> {
            Ok(Self {
                page: page.to_path_buf(),
                output,
                running: Arc::new(AtomicBool::new(false)),
                id: JOBS.fetch_add(1, Ordering::Relaxed),
            })
        }

        #[allow(clippy::unused_self)]
        pub const fn is_loading(&self) -> bool {
            false
        }

        pub fn print(&mut self) -> anyhow::Result<()> {
            match &self.output {
                Output::Pdf(dest) => self.export_pdf(dest.clone()),
                Output::Printer => self.open_for_print(),
            }
        }

        pub fn sheet_open(&self) -> bool {
            self.running.load(Ordering::Relaxed)
        }

        fn export_pdf(&self, dest: PathBuf) -> anyhow::Result<()> {
            let page = self.page.clone();
            if let Some(browser) = CHROMIUM_BROWSERS
                .iter()
                .find_map(|name| crate::tools::find(name))
            {
                let running = Arc::clone(&self.running);
                running.store(true, Ordering::Relaxed);
                let url = file_url(&page);
                std::thread::spawn(move || {
                    let status = Command::new(browser)
                        .arg("--headless=new")
                        .arg("--disable-gpu")
                        .arg("--no-pdf-header-footer")
                        .arg(format!("--print-to-pdf={}", dest.display()))
                        .arg(&url)
                        .stdin(Stdio::null())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .status();
                    if let Err(error) = status {
                        eprintln!("focal: PDF export failed: {error}");
                    }
                    running.store(false, Ordering::Relaxed);
                });
                return Ok(());
            }
            if let Some(weasyprint) = crate::tools::find("weasyprint") {
                let running = Arc::clone(&self.running);
                running.store(true, Ordering::Relaxed);
                std::thread::spawn(move || {
                    let status = Command::new(weasyprint)
                        .arg(&page)
                        .arg(&dest)
                        .stdin(Stdio::null())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .status();
                    if let Err(error) = status {
                        eprintln!("focal: PDF export failed: {error}");
                    }
                    running.store(false, Ordering::Relaxed);
                });
                return Ok(());
            }
            bail!("install Chrome, Chromium, or WeasyPrint to export PDF on Linux")
        }

        fn open_for_print(&self) -> anyhow::Result<()> {
            // Write a copy that opens the browser's print dialog on load.
            let html = std::fs::read_to_string(&self.page).context("reading print page")?;
            let script = "<script>window.addEventListener('load',()=>window.print());</script>";
            let with_print = if let Some(idx) = html.rfind("</body>") {
                format!("{}{script}{}", &html[..idx], &html[idx..])
            } else {
                format!("{html}{script}")
            };
            let target = self.page.with_file_name("print-dialog.html");
            std::fs::write(&target, with_print).context("writing print page")?;
            Command::new("xdg-open")
                .arg(&target)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .context("opening the print page with xdg-open")?;
            Ok(())
        }
    }

    fn file_url(path: &Path) -> String {
        let mut out = String::from("file://");
        for byte in path.as_os_str().as_encoded_bytes() {
            match byte {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                    out.push(char::from(*byte));
                }
                other => {
                    use std::fmt::Write as _;
                    let _ = write!(out, "%{other:02X}");
                }
            }
        }
        out
    }
}

pub use imp::Job;
