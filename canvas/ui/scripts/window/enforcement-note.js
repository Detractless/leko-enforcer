// The bottom of Rule Details: the hold bar. It goes away once there is nothing left to hold for; from
// then on the switch and the status line say it all. What stops a rule is a gold step in its story.
// The window decides which parts are supported, whether a seal allows a change, and the time left.
const enforcement=(()=>{
 const box=$('enforcement'),said=$('enforcementReply'),bar=$('enforcementButtons');
 const answers=new Map(),replies=new Map();
 let live=new Set(lekoBridge.enforced),asking=false,again=false,busy=false,timer=0,drawnBar='',lastNews='';
 const content=o=>JSON.stringify(o.a);
 const partsOf=o=>o.a.map(b=>({...b,label:spec(b).label}));

 async function ask(){
  clearTimeout(timer);timer=0;
  if(!lekoBridge.inWindow)return;
  if(asking){again=true;return}
  asking=true;again=false;
  const sent=rules().map(o=>({uid:idOf(o),drawn:content(o),parts:partsOf(o)}));
  try{
   const reply=await lekoBridge.request('rule-status',{rules:sent.map(({uid,parts})=>({uid,parts}))});
   live=new Set(reply.enforced);answers.clear();
   for(const {uid,drawn} of sent)if(reply.rules[uid])answers.set(uid,{...reply.rules[uid],drawn});
   // The same answer again draws nothing. Seconds only count once the words on screen change with them.
   const news=JSON.stringify([reply,sent.map(o=>o.drawn)],(key,value)=>key==='seconds'?value>0&&left(value):value);
   if(news!==lastNews){lastNews=news;matchSwitches();drawNotes();updateDetails()}
  }catch(err){toast(err.message)}
  asking=false;
  if(again)ask();
  // Only an enforced rule has time running, so a canvas of drawings never asks again by itself.
  else if(live.size&&!timer)timer=setTimeout(ask,document.hidden?15000:2000)
 }
 // The page calls this after every change it draws.
 function changed(){
  draw();
  if(!lekoBridge.inWindow||rules().every(o=>answers.get(idOf(o))?.drawn===content(o)))return;
  clearTimeout(timer);timer=setTimeout(ask,150)
 }

 // A switch belongs to Leko: off for a drawing, and for an activated rule whatever Leko last said.
 function switchOf(uid,drawn){
  const on=answers.get(uid)?.on;
  if(typeof on==='boolean')return on?'On':'Off';
  return !lekoBridge.inWindow||live.has(uid)&&on===undefined?drawn||'Off':'Off'
 }
 // Leko can turn a rule off by itself, as when a focus session ends. The drawing follows, without an undo step.
 function matchSwitches(){
  let moved=false;
  for(const o of rules()){
   const answer=answers.get(idOf(o)),before=content(o);
   normalizeActivation(o.a);
   const after=content(o);if(after===before)continue;
   moved=true;if(answer?.drawn===before)answer.drawn=after
  }
  if(moved)save()
 }
 const unlocked=uid=>!lekoBridge.inWindow||live.has(uid)&&answers.get(uid)?.on!==null;
 function timeLeft(uid,label){
  const [timer]=answers.get(uid)?.timers||[];
  if(!timer)return label;
  return label+' · '+(timer.seconds>0?(timer.text??left(timer.seconds))+' left':'limit used up')
 }

 function noteFor(a){
  const answer=answers.get(a[0].uid);
  if(!answer?.missing.length||answer.drawn!==JSON.stringify(a))return '';
  const names=[...new Set(answer.missing.map(m=>m.name))];
  return '<div class="note unwired" title="'+E(names.join(', '))+'">'+ico('ShieldOff',14)+'<span>Can’t be enforced yet<span class="noteParts">: '+E(names[0])+(names.length>1?' +'+(names.length-1):'')+'</span></span></div>'
 }
 function drawNotes(){
  for(const root of all('.stack.contains',world)){
   const o=stacks[+root.dataset.idx],old=root.querySelector(':scope > .note'),html=o?stackNotice(o.a):'';
   if((old?.textContent||'')===html.replace(/<[^>]*>/g,''))continue;
   old?.remove();root.insertAdjacentHTML('beforeend',html)
  }
 }

 function left(seconds){
  if(seconds<60)return 'under 1 min';
  const minutes=Math.ceil(seconds/60),hours=Math.floor(minutes/60);
  if(hours>=48)return Math.round(hours/24)+' days';
  return hours?hours+' hr'+(minutes%60?' '+minutes%60+' min':''):minutes+' min'
 }
 // The parts of this rule that Leko can't carry out. A part that was just removed drops out at once,
 // before the window has answered again.
 const missingParts=o=>(answers.get(idOf(o))?.missing||[]).filter(m=>m.part==='condition'?o.a[0].test:o.a.some(b=>b.type===m.part));
 // What stands between this drawing and Leko: unfinished setup, or parts it can't do.
 const stopped=(o,answer)=>(!answer.enforced||answer.changed)&&!!(issues(o.a).length||answer.missing.length);
 // The rule goes to Leko only from here, after a full hold. A manual rule arrives switched off.
 function activate(uid){
  const o=findRule(uid);if(!o)return;
  return act(uid,'publish',{parts:partsOf(o)})
 }
 function offerFor(o,uid,answer){
  if(answer.enforced&&!answer.changed)return null;
  const change=answer.enforced;
  return {key:uid+content(o),label:change?'Hold to apply changes':'Hold to activate',run:stopped(o,answer)||busy?null:()=>activate(uid)}
 }
 function draw(){
  const o=chosen(),uid=idOf(o),answer=uid&&answers.get(uid);
  if(!answer){box.hidden=true;holdBar.show(null);return}
  // The switch itself shows a change that went through, so only a refusal, a wait or an unlock needs words.
  const reply=replies.get(uid),text=reply?.drawn===content(o)&&(reply.outcome!=='saved'||reply.unlock)?reply.text:'';
  if(said.textContent!==text)said.textContent=text;
  said.hidden=!text;
  // Right after an edit the answer is a moment old. A hold outlasts that, and a new answer that
  // finds a problem ends it.
  const offer=offerFor(o,uid,answer);
  const html=answer.enforced&&reply?.unlock?'<button type="button" class="primary" data-ask="start-unlock"'+(busy?' disabled':'')+'>Start unlock</button>':'';
  // Redraw the button only when it changes, so the keyboard focus stays put.
  if(html!==drawnBar){bar.innerHTML=html;drawnBar=html}
  bar.hidden=!html;
  box.hidden=!offer&&!text&&!html;
  holdBar.show(offer)
 }

 // Asks the window for one change to one rule. The answer is always words to show.
 async function act(uid,request,extra={}){
  busy=true;draw();
  let reply;
  try{reply=await lekoBridge.request(request,{uid,...extra})}
  catch(err){reply={outcome:'failed',text:err.message}}
  busy=false;
  const o=findRule(uid);
  if(o)replies.set(uid,{...reply,drawn:content(o)});
  await ask();draw();
  return reply
 }
 bar.addEventListener('click',e=>{
  const button=e.target.closest('[data-ask]'),o=chosen(),uid=idOf(o);
  if(!button||!uid||busy)return;
  act(uid,button.dataset.ask)
 });

 // Runs `go` once Leko has let go of the rule; a seal can refuse, and then nothing changes.
 async function release(uid,go=()=>{}){
  if(live.has(uid)){
   const reply=await act(uid,'remove-rule');
   if(reply.outcome!=='saved'){toast(reply.text);return}
  }
  go()
 }
 // Leko answers, and the switch then shows what Leko says. A refusal is written under the rule.
 function switchRule(uid,on){if(live.has(uid)&&!busy)return act(uid,'switch-rule',{on})}
 // A rule without a switch is stopped from its menu.
 const canStop=o=>live.has(idOf(o))&&modeOf(o.a)!=='manual';
 // True, with a message, when a rule that is running would leave the canvas without a seal check.
 function wouldLose(before,after){
  const kept=new Set(after.map(idOf)),lost=before.find(o=>live.has(idOf(o))&&!kept.has(idOf(o))&&!switchedOff(o.a));
  if(lost)toast('“'+nameOf(lost.a)+'” is still running. '+(canStop(lost)?'Choose “Stop rule” in its ⋯ menu first.':'Turn it off first.'));
  return !!lost
 }
 if(lekoBridge.notice)setTimeout(()=>toast(lekoBridge.notice),400);
 return {changed,noteFor,missingParts,release,switchRule,switchOf,unlocked,timeLeft,canStop,wouldLose,holds:uid=>live.has(uid)}
})();
