//! The native Mac window with the page in it, and the messages between the two. A worker thread
//! owns the files, so a slow scan or a busy lock never freezes the window.

use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

use serde_json::Value;
use tao::dpi::LogicalSize;
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::platform::macos::{ActivationPolicy, EventLoopExtMacOS, WindowBuilderExtMacOS};
use tao::window::{Window, WindowBuilder};
use wry::http::Response;
use wry::{BackgroundThrottlingPolicy, NewWindowResponse, PageLoadEvent, RequestAsyncResponder, WebViewBuilder, WebViewExtMacOS};

use super::live_reload::Watch;
use super::page_files::{answer, name_in, PageSource, CONTENT_POLICY, PAGE_ADDRESS};
use super::self_check::{First, SelfCheck, Size, Turn, LOOK};
use super::window_requests::{read, Answers, Request};
use super::{mac_glass, mac_menu};

/// How long a reload or a close waits for the page's last save.
const FLUSH_WAIT: Duration = Duration::from_millis(1500);
const CHECK_LOOK: Duration = Duration::from_millis(150);

pub struct Options {
    /// Leko's folder, a practice folder or a throwaway one.
    pub folder: PathBuf,
    pub practice: bool,
    pub downloads: PathBuf,
    pub page: PageSource,
    /// Run the self check without showing the window, print the result and end.
    pub check: bool,
}

/// What the window reacts to, besides the Mac's own events.
enum Happening {
    Shown,
    Script(String),
    PageError(String),
    Saved,
    PageChanged,
    Quit,
    Found(String),
}

/// Work for the thread that owns the files, done in order.
enum Job {
    Page(String, RequestAsyncResponder),
    Message(String),
}

/// Why the page was asked to save what it still holds.
#[derive(Clone, Copy, PartialEq)]
enum Then {
    Reload,
    Close,
}

fn work(jobs: Receiver<Job>, options: (PathBuf, bool, PathBuf, PageSource), window: EventLoopProxy<Happening>) {
    let (folder, practice, downloads, page) = options;
    let mut answers = Answers::new(&folder, practice, downloads);
    for job in jobs {
        match job {
            Job::Page(address, responder) => {
                let found = answer(&page, &address, || answers.start_state());
                let response = Response::builder()
                    .status(found.status)
                    .header("Content-Type", found.kind)
                    .header("Content-Security-Policy", CONTENT_POLICY)
                    .header("X-Content-Type-Options", "nosniff")
                    .header("Cache-Control", "no-store")
                    .body(found.body)
                    .unwrap_or_else(|_| Response::new(Cow::Borrowed(&b""[..])));
                responder.respond(response);
            }
            Job::Message(message) => {
                let (id, result) = match read(&message) {
                    Ok((id, request)) => {
                        let _ = match &request {
                            Request::PageError { text } => window.send_event(Happening::PageError(text.clone())),
                            Request::FlushDone { .. } => window.send_event(Happening::Saved),
                            _ => Ok(()),
                        };
                        (Some(id), answers.answer(request))
                    }
                    Err((id, why)) => (id, Err(why)),
                };
                if let Some(id) = id {
                    let (ok, value) = result.map_or_else(|why| (false, Value::String(why)), |value| (true, value));
                    let _ = window.send_event(Happening::Script(format!("window.lekoBridge?.answer({id},{ok},{value})")));
                }
            }
        }
    }
}

const USUAL: LogicalSize<f64> = LogicalSize::new(1320.0, 860.0);
/// The page itself keeps 720 by 520 below the strip with the Mac buttons.
const SMALLEST: LogicalSize<f64> = LogicalSize::new(720.0, 520.0 + mac_glass::STRIP);

fn check_size(window: &Window, size: Size) -> LogicalSize<f64> {
    match size {
        Size::Usual => USUAL,
        Size::Smallest => SMALLEST,
        Size::Screen => window.primary_monitor().map_or(LogicalSize::new(1920.0, 1080.0), |screen| screen.size().to_logical(screen.scale_factor())),
    }
}

/// For the self check in its throwaway folder: a closed folder takes no new file, so a save fails.
fn close_folder(folder: &Path, closed: bool) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(folder, std::fs::Permissions::from_mode(if closed { 0o555 } else { 0o755 }));
}

/// Opens the window and stays until it is closed. The program ends with this call.
pub fn open(options: Options) -> Result<(), String> {
    let Options { folder, practice, downloads, page, check } = options;
    let event_loop = {
        let mut builder = EventLoopBuilder::<Happening>::with_user_event();
        let mut event_loop = builder.build();
        if check {
            // The check never takes the keyboard from the app in front, and shows nothing in the Dock.
            event_loop.set_activation_policy(ActivationPolicy::Accessory);
            event_loop.set_activate_ignoring_other_apps(false);
        }
        event_loop
    };
    let title = if practice { "Leko (practice)" } else { "Leko" };
    let window = WindowBuilder::new()
        .with_title(title)
        .with_inner_size(USUAL)
        .with_min_inner_size(SMALLEST)
        .with_titlebar_transparent(true)
        .with_title_hidden(true)
        .with_fullsize_content_view(true)
        // Shown once the page is there, so no white window flashes up first.
        .with_visible(false)
        .build(&event_loop)
        .map_err(|error| error.to_string())?;
    let glass = mac_glass::Glass::install(&window)?;
    let mut page_area = glass.page_area();

    let (jobs, queue) = channel();
    let live = match &page {
        PageSource::Folder(root) if !check => Some(Watch::new(root.clone())),
        _ => None,
    };
    let dev = matches!(page, PageSource::Folder(_));
    let proxy = event_loop.create_proxy();
    std::thread::spawn({
        let (proxy, owned) = (proxy.clone(), (folder.clone(), practice, downloads, page));
        move || work(queue, owned, proxy)
    });
    if let Some(watch) = live {
        let proxy = proxy.clone();
        watch.run(move || proxy.send_event(Happening::PageChanged).is_ok());
    }

    let (page_jobs, message_jobs): (Sender<Job>, Sender<Job>) = (jobs.clone(), jobs);
    let shown = proxy.clone();
    let view = WebViewBuilder::new()
        .with_asynchronous_custom_protocol("leko".to_string(), move |_, request, responder| {
            let _ = page_jobs.send(Job::Page(request.uri().to_string(), responder));
        })
        .with_ipc_handler(move |request| {
            // Only the page itself may ask for anything.
            if name_in(&request.uri().to_string()).is_some() {
                let _ = message_jobs.send(Job::Message(request.into_body()));
            }
        })
        .with_navigation_handler(|address| name_in(&address) == Some("index.html"))
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_download_started_handler(|_, _| false)
        .with_on_page_load_handler(move |event, _| {
            if matches!(event, PageLoadEvent::Finished) {
                let _ = shown.send_event(Happening::Shown);
            }
        })
        .with_background_throttling(if check { BackgroundThrottlingPolicy::Disabled } else { BackgroundThrottlingPolicy::Suspend })
        .with_devtools(dev)
        .with_transparent(true)
        .with_bounds(page_area)
        .with_url(PAGE_ADDRESS)
        .build_as_child(&window)
        .map_err(|error| error.to_string())?;

    let mut checking = check.then(|| SelfCheck::begin(Instant::now()));
    let mut next_look = Instant::now();
    let mut waiting: Option<(Then, Instant)> = None;
    event_loop.run(move |event, _, flow| {
        let mut save_first = |then: Then| {
            // A close wins over a reload that is still waiting.
            if !matches!(waiting, Some((Then::Close, _))) {
                waiting = Some((then, Instant::now() + FLUSH_WAIT));
                let _ = view.evaluate_script("window.lekoBridge?.flush('save')");
            }
        };
        let mut saved = false;
        match event {
            Event::NewEvents(StartCause::Init) => {
                let proxy = proxy.clone();
                mac_menu::install(move || {
                    let _ = proxy.send_event(Happening::Quit);
                });
            }
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } | Event::UserEvent(Happening::Quit) => save_first(Then::Close),
            Event::UserEvent(Happening::PageChanged) => save_first(Then::Reload),
            Event::UserEvent(Happening::Saved) => saved = true,
            Event::UserEvent(Happening::Shown) => {
                if let Some(check) = &mut checking {
                    if check.page_loaded(Instant::now()) {
                        check.note("appears", window.is_visible().then(|| "The window was there before its page.".to_string()));
                        glass.show_unseen(&view.webview());
                    }
                } else if !window.is_visible() {
                    window.set_visible(true);
                    window.set_focus();
                    let _ = view.focus();
                }
            }
            Event::UserEvent(Happening::Script(script)) => {
                let _ = view.evaluate_script(&script);
            }
            Event::UserEvent(Happening::PageError(text)) => {
                eprintln!("Page error: {text}");
                if let Some(check) = &mut checking {
                    check.note("page errors", Some(text));
                }
            }
            Event::UserEvent(Happening::Found(answer)) => {
                if let Some(check) = &mut checking {
                    check.found(&answer, Instant::now());
                }
            }
            // A new size, or full screen, where the strip goes away.
            Event::WindowEvent { event: WindowEvent::Resized(_) | WindowEvent::Focused(_), .. } | Event::MainEventsCleared => {
                let area = glass.page_area();
                if area != page_area && view.set_bounds(area).is_ok() {
                    page_area = area;
                }
            }
            _ => {}
        }

        let now = Instant::now();
        *flow = ControlFlow::Wait;
        if let Some((then, until)) = waiting {
            if saved || now >= until {
                waiting = None;
                match then {
                    Then::Close => {
                        *flow = ControlFlow::Exit;
                        return;
                    }
                    Then::Reload => {
                        let _ = view.load_url(PAGE_ADDRESS);
                    }
                }
            } else {
                *flow = ControlFlow::WaitUntil(until);
            }
        }
        if let Some(check) = &mut checking {
            if now >= next_look {
                next_look = now + CHECK_LOOK;
                match check.turn(now) {
                    Turn::Prepare(step) => {
                        window.set_inner_size(check_size(&window, step.size));
                        close_folder(&folder, step.first == First::RefuseSaves);
                        if step.first == First::Reload {
                            let _ = view.load_url(PAGE_ADDRESS);
                        }
                        check.begin_step(step, now);
                    }
                    Turn::Run(script) => {
                        let _ = view.evaluate_script(&script);
                    }
                    Turn::Look => {
                        let proxy = proxy.clone();
                        let _ = view.evaluate_script_with_callback(LOOK, move |answer| {
                            let _ = proxy.send_event(Happening::Found(answer));
                        });
                    }
                    Turn::Done => {
                        check.lines().for_each(|line| println!("{line}"));
                        for (name, reduced) in [("glass", false), ("glass reduced", true), ("glass again", false)] {
                            glass.pretend_reduced(Some(reduced));
                            println!("{name}: {}", glass.facts());
                        }
                        println!("{}", if check.all_well() { "The window passed every check." } else { "The check failed." });
                        *flow = ControlFlow::ExitWithCode(i32::from(!check.all_well()));
                        close_folder(&folder, false);
                        let _ = std::fs::remove_dir_all(&folder);
                        checking = None;
                        return;
                    }
                }
            }
            *flow = ControlFlow::WaitUntil(next_look);
        }
    })
}
