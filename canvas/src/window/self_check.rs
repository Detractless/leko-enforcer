//! `--check`: opens the page, uses every top button once with the mouse and the keyboard, collects
//! page errors, prints the result and ends. It works in a throwaway folder, never on real rules.

use std::time::{Duration, Instant};

use serde::Deserialize;

/// The page must be done by then, or the check fails instead of hanging.
const LONGEST: Duration = Duration::from_secs(20);
/// Errors that come a moment after the last click still count.
const SETTLE: Duration = Duration::from_millis(800);

/// Runs in the page. It leaves its findings in `window.lekoCheck` as text.
pub const SCRIPT: &str = r#"(async()=>{
 const wrong=[],pause=ms=>new Promise(done=>setTimeout(done,ms)),el=id=>document.getElementById(id);
 const expect=(ok,text)=>{if(!ok)wrong.push(text)};
 try{
  await pause(300);
  expect(window.lekoBridge?.inWindow,'The page has no link to Leko.');
  expect(document.querySelectorAll('.stack').length>0,'No rule is drawn.');
  const ids=['undoButton','redoButton','newButton','fileButton','settingsButton','detailsButton'];
  for(const id of ids){
   const button=el(id);
   expect(button?.tagName==='BUTTON',id+' is not a button.');
   expect(button?.title||button?.getAttribute('aria-label'),id+' has no name.');
   expect(button?.querySelector('svg'),id+' has no icon.');
   expect(button?.tabIndex===0,id+' can not be reached with the keyboard.')
  }
  expect(el('undoButton').disabled,'Undo is on before any change.');
  expect(el('redoButton').disabled,'Redo is on before any change.');
  for(const [id,words] of [['newButton',['New rule']],['fileButton',['Import JSON','Export JSON']],['settingsButton',['Time style']]]){
   el(id).focus();
   expect(document.activeElement===el(id),id+' does not take the keyboard.');
   el(id).click();await pause(60);
   const menu=el('menu');
   expect(!menu.hidden,id+' opened no menu.');
   for(const word of words)expect(menu.textContent.includes(word),id+' does not offer '+word+'.');
   document.activeElement.dispatchEvent(new KeyboardEvent('keydown',{key:'Escape',bubbles:true}));await pause(60);
   expect(menu.hidden,id+' stayed open after Escape.')
  }
  const panel=el('ruleDetails'),open=!panel.hidden;
  el('detailsButton').click();await pause(400);
  expect(panel.hidden===open,'The details button did not switch the panel.');
  el('detailsButton').click();await pause(400);
  expect(panel.hidden===!open,'The details button did not switch the panel back.');
  const count=()=>document.querySelectorAll('.stack').length,before=count();
  el('newButton').click();await pause(60);
  [...el('menu').querySelectorAll('button')].find(b=>b.textContent.includes('New rule')).click();await pause(100);
  expect(el('modal').open,'New rule asked for no name.');
  [...el('modal').querySelectorAll('button')].find(b=>b.textContent.includes('Create rule')).click();await pause(200);
  expect(!el('modal').open,'The New rule window stayed open.');
  expect(count()===before+1,'New rule drew nothing.');
  expect(!el('undoButton').disabled,'Undo stayed off after a change.');
  el('undoButton').click();await pause(150);
  expect(count()===before,'Undo did not take the rule back.');
  expect(!el('redoButton').disabled,'Redo stayed off after an undo.');
  el('redoButton').click();await pause(150);
  expect(count()===before+1,'Redo did not bring the rule back.');
  const apps=await window.lekoBridge.request('list-apps');
  expect(apps.length>0,'No installed app was listed.')
 }catch(error){wrong.push('The check stopped: '+(error?.message||error))}
 window.lekoCheck=JSON.stringify({wrong})
})();"#;

/// Asks for the findings. The web view answers with the value as JSON.
pub const LOOK: &str = "window.lekoCheck||''";

#[derive(Deserialize)]
struct Findings {
    wrong: Vec<String>,
}

pub struct SelfCheck {
    started: Instant,
    errors: Vec<String>,
    wrong: Option<(Instant, Vec<String>)>,
}

impl SelfCheck {
    pub fn begin(now: Instant) -> SelfCheck {
        SelfCheck { started: now, errors: Vec::new(), wrong: None }
    }

    pub fn page_error(&mut self, text: String) {
        self.errors.push(text);
    }

    /// Takes what `LOOK` gave back: a JSON text that holds the findings, or an empty one.
    pub fn found(&mut self, answer: &str, now: Instant) {
        let text = serde_json::from_str::<String>(answer).unwrap_or_default();
        if let Ok(findings) = serde_json::from_str::<Findings>(&text) {
            self.wrong.get_or_insert((now, findings.wrong));
        }
    }

    /// The end of the check, once there is one: every problem found, none when all is well.
    pub fn result(&self, now: Instant) -> Option<Vec<String>> {
        let page_errors = || self.errors.iter().map(|text| format!("Page error: {text}"));
        match &self.wrong {
            Some((since, wrong)) if now.duration_since(*since) >= SETTLE => Some(wrong.iter().cloned().chain(page_errors()).collect()),
            None if now.duration_since(self.started) >= LONGEST => {
                Some(std::iter::once("The page did not finish the check in time.".to_string()).chain(page_errors()).collect())
            }
            _ => None,
        }
    }
}
