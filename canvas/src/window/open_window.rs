//! The native Mac window with the page in it, and the messages between the two. A worker thread
//! owns the files, so a slow scan or a busy lock never freezes the window.

use std::borrow::Cow;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

use serde_json::Value;
use tao::dpi::LogicalSize;
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::WindowBuilder;
use wry::http::Response;
use wry::{BackgroundThrottlingPolicy, NewWindowResponse, PageLoadEvent, RequestAsyncResponder, WebViewBuilder};

use super::live_reload::Watch;
use super::page_files::{answer, name_in, PageSource, CONTENT_POLICY, PAGE_ADDRESS};
use super::self_check::{SelfCheck, LOOK, SCRIPT};
use super::window_requests::{read, Answers, Request};
use super::mac_menu;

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

/// Opens the window and stays until it is closed. The program ends with this call.
pub fn open(options: Options) -> Result<(), String> {
    let Options { folder, practice, downloads, page, check } = options;
    let event_loop = {
        let mut builder = EventLoopBuilder::<Happening>::with_user_event();
        builder.build()
    };
    let title = if practice { "Leko (practice)" } else { "Leko" };
    let window = WindowBuilder::new()
        .with_title(title)
        .with_inner_size(LogicalSize::new(1320.0, 860.0))
        .with_min_inner_size(LogicalSize::new(720.0, 520.0))
        // Shown once the page is there, so no white window flashes up first.
        .with_visible(false)
        .build(&event_loop)
        .map_err(|error| error.to_string())?;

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
        .with_url(PAGE_ADDRESS)
        .build(&window)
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
                if checking.is_some() {
                    let _ = view.evaluate_script(SCRIPT);
                } else if !window.is_visible() {
                    window.set_visible(true);
                    window.set_focus();
                }
            }
            Event::UserEvent(Happening::Script(script)) => {
                let _ = view.evaluate_script(&script);
            }
            Event::UserEvent(Happening::PageError(text)) => {
                eprintln!("Page error: {text}");
                if let Some(check) = &mut checking {
                    check.page_error(text);
                }
            }
            Event::UserEvent(Happening::Found(answer)) => {
                if let Some(check) = &mut checking {
                    check.found(&answer, Instant::now());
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
        if let Some(check) = &checking {
            if let Some(wrong) = check.result(now) {
                wrong.iter().for_each(|line| println!("{line}"));
                println!("{}", if wrong.is_empty() { "The window opened and every button works." } else { "The check failed." });
                *flow = ControlFlow::ExitWithCode(i32::from(!wrong.is_empty()));
                let _ = std::fs::remove_dir_all(&folder);
                checking = None;
                return;
            }
            if now >= next_look {
                next_look = now + CHECK_LOOK;
                let proxy = proxy.clone();
                let _ = view.evaluate_script_with_callback(LOOK, move |answer| {
                    let _ = proxy.send_event(Happening::Found(answer));
                });
            }
            *flow = ControlFlow::WaitUntil(next_look);
        }
    })
}
