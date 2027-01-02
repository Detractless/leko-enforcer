//! `--check`: opens the page unseen and runs a list of small scripts in it, one after the other.
//! Each script looks at one thing and says what is wrong. It works in a throwaway folder, never on
//! real rules. Every result is one line: a name, then "ok" or the problem.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde::Deserialize;

use super::mac_glass::SEE_THROUGH;

/// One script must be done by then, or the check fails instead of hanging. The holds take the longest.
const LONGEST: Duration = Duration::from_secs(70);
/// Errors that come a moment after the last click still count.
const SETTLE: Duration = Duration::from_millis(500);

/// The window size for a script.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Size {
    Usual,
    Smallest,
    /// As large as the screen, which is what full screen gives the page.
    Screen,
}

/// What has to happen before a script runs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum First {
    Nothing,
    Reload,
    /// The folder takes no new files, so every save fails.
    RefuseSaves,
}

#[derive(Clone, Copy)]
pub struct Step {
    script: &'static str,
    pub size: Size,
    pub first: First,
}

const fn step(script: &'static str, size: Size, first: First) -> Step {
    Step { script, size, first }
}

const EARLIER: &str = include_str!("window-checks/earlier-canvas.js");
const SIZES: &str = include_str!("window-checks/window-sizes.js");
const STEPS: [Step; 10] = [
    step(include_str!("window-checks/all-pages.js"), Size::Usual, First::Nothing),
    step(include_str!("window-checks/approved-look.js"), Size::Usual, First::Nothing),
    step(include_str!("window-checks/readable-text.js"), Size::Usual, First::Nothing),
    step(include_str!("window-checks/full-hold.js"), Size::Usual, First::Nothing),
    step(include_str!("window-checks/window-rest.js"), Size::Usual, First::Nothing),
    // Saves a canvas as the earlier page did. After the reload the same script looks for it.
    step(EARLIER, Size::Usual, First::Nothing),
    step(EARLIER, Size::Usual, First::Reload),
    step(SIZES, Size::Smallest, First::Nothing),
    step(SIZES, Size::Screen, First::Nothing),
    step(include_str!("window-checks/plain-words.js"), Size::Usual, First::RefuseSaves),
];

/// What every script can use. `expect` needs a name for the line, and keeps only what is wrong.
const START: &str = r#"
 const found={},el=id=>document.getElementById(id),pause=ms=>new Promise(done=>setTimeout(done,ms));
 const expect=(name,ok,text)=>{found[name]??=[];if(!ok&&!found[name].includes(text))found[name].push(text)};
 // An unseen window may hold its fades still, so they are ended by hand.
 const settle=async()=>{await pause(30);for(const a of document.getAnimations())if(a.effect?.getTiming().iterations!==Infinity)a.finish();await pause(30)};
 const PAGES={homeNav:'homeView',canvasNav:'stage',communityNav:'communityCatalog',helpNav:'helpView'};
 const go=async name=>{document.querySelector('.sidefoot [data-action="'+name+'"]').click();await settle()};
 const seen=e=>e.checkVisibility({visibilityProperty:true,opacityProperty:true});
"#;

/// Asks for the findings. The web view answers with the value as JSON.
pub const LOOK: &str = "window.lekoCheck||''";

#[derive(Deserialize)]
struct Findings {
    step: usize,
    found: BTreeMap<String, Vec<String>>,
}

/// What the window does next for the check.
pub enum Turn {
    /// Prepare the window for this step, then call `begin_step`.
    Prepare(Step),
    Run(String),
    Look,
    Done,
}

#[derive(PartialEq)]
enum Now {
    Opening,
    Ready,
    Preparing,
    Loading,
    Running,
    Settling(Instant),
}

pub struct SelfCheck {
    step: usize,
    now: Now,
    since: Instant,
    lines: Vec<(String, Option<String>)>,
}

impl SelfCheck {
    pub fn begin(now: Instant) -> SelfCheck {
        SelfCheck { step: 0, now: Now::Opening, since: now, lines: Vec::new() }
    }

    /// Adds a result: no problem, or the problem in words.
    pub fn note(&mut self, name: &str, problem: Option<String>) {
        self.lines.push((name.to_string(), problem));
    }

    /// The page is there. True for the first time, false after a reload.
    pub fn page_loaded(&mut self, now: Instant) -> bool {
        let first = self.now == Now::Opening;
        self.now = match self.now {
            Now::Opening => Now::Ready,
            Now::Loading => Now::Preparing,
            _ => return false,
        };
        self.since = now;
        first
    }

    /// The window is prepared for this step. With a reload, the script waits for the new page.
    pub fn begin_step(&mut self, step: Step, now: Instant) {
        self.now = if step.first == First::Reload { Now::Loading } else { Now::Preparing };
        self.since = now;
    }

    /// Takes what `LOOK` gave back: a JSON text that holds the findings, or an empty one.
    pub fn found(&mut self, answer: &str, now: Instant) {
        let text = serde_json::from_str::<String>(answer).unwrap_or_default();
        let Ok(findings) = serde_json::from_str::<Findings>(&text) else { return };
        if findings.step != self.step || self.now != Now::Running {
            return;
        }
        for (name, wrong) in findings.found {
            if wrong.is_empty() {
                self.note(&name, None);
            }
            wrong.into_iter().for_each(|problem| self.note(&name, Some(problem)));
        }
        self.now = Now::Settling(now);
    }

    pub fn turn(&mut self, now: Instant) -> Turn {
        if self.step < STEPS.len() && now.duration_since(self.since) >= LONGEST {
            self.note("time", Some(format!("Step {} did not finish in time.", self.step + 1)));
            self.step = STEPS.len();
        }
        match self.now {
            _ if self.step >= STEPS.len() => Turn::Done,
            Now::Ready => Turn::Prepare(STEPS[self.step]),
            Now::Preparing => {
                self.now = Now::Running;
                Turn::Run(self.script())
            }
            Now::Settling(since) if now.duration_since(since) >= SETTLE => {
                (self.step, self.now, self.since) = (self.step + 1, Now::Ready, now);
                Turn::Look
            }
            _ => Turn::Look,
        }
    }

    fn script(&self) -> String {
        let (step, script) = (self.step, STEPS[self.step].script);
        format!(
            "window.lekoCheck='';(async()=>{{const SEE_THROUGH={SEE_THROUGH};{START}try{{await pause(300);\n{script}\n}}catch(error){{expect('script',false,'Step {} stopped: '+(error?.message||error))}}\nwindow.lekoCheck=JSON.stringify({{step:{step},found}})}})();",
            step + 1
        )
    }

    /// Every result, one line each.
    pub fn lines(&self) -> impl Iterator<Item = String> + '_ {
        self.lines.iter().map(|(name, problem)| format!("{name}: {}", problem.as_deref().unwrap_or("ok")))
    }

    pub fn all_well(&self) -> bool {
        self.lines.iter().all(|(_, problem)| problem.is_none())
    }
}
