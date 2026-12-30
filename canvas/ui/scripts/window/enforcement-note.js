// What Leko really enforces, shown beside the drawing. The window decides everything here: which
// parts are supported, whether a seal allows a change, and how much time is left.
const enforcement=(()=>{
 const box=$('enforcement'),words=$('enforcementWords'),details=$('enforcementDetails'),said=$('enforcementReply'),bar=$('enforcementButtons');
 const answers=new Map(),replies=new Map();
 let live=new Set(lekoBridge.enforced),asking=false,again=false,busy=false,timer=0,drawnBar='';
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
   drawNotes();draw()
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

 function noteFor(a){
  const answer=answers.get(a[0].uid);
  if(!answer?.missing.length||answer.drawn!==JSON.stringify(a))return '';
  const names=[...new Set(answer.missing.map(m=>m.name))];
  return '<div class="note unwired" title="'+E(names.join(', '))+'">'+ico('ShieldOff',14)+'Not enforced yet: '+E(names[0])+(names.length>1?' +'+(names.length-1):'')+'</div>'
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
 function sentence(o,answer){
  const {enforced,missing,line}=answer,mode=lekoBridge.practice?'Practice mode, nothing is blocked. ':'';
  if(enforced){
   const next=missing.length?' Leko can’t use the newer drawing yet because of:':answer.changed?' The drawing has changes Leko isn’t using yet.':'';
   return mode+line+next
  }
  if(missing.length)return 'Leko can’t enforce this rule yet because of:';
  return issues(o.a).length?'Finish this rule before you enforce it.':'This is only a drawing. Your Mac isn’t affected yet.'
 }
 function buttonsFor(o,answer){
  const {enforced,missing}=answer,ready=!missing.length&&!issues(o.a).length,row=[];
  if(ready&&!enforced)row.push(['publish','Enforce this rule','primary']);
  if(ready&&enforced&&answer.changed)row.push(['publish','Save changes to Leko','primary']);
  if(enforced&&answer.session)row.push(['start-session','Start session','primary']);
  if(enforced&&replies.get(idOf(o))?.unlock)row.push(['start-unlock','Start unlock','primary']);
  if(enforced)row.push(['remove-rule','Stop enforcing','']);
  return row
 }
 function draw(){
  const o=chosen(),uid=idOf(o),answer=uid&&answers.get(uid);
  box.hidden=!answer;if(!answer)return;
  words.textContent=sentence(o,answer);
  details.innerHTML=answer.missing.map(m=>'<li>'+ico('CircleAlert',14)+'<span><b>'+E(m.name)+'</b> '+E(m.why)+'</span></li>').join('')+
   answer.timers.map(t=>'<li>'+ico('Clock3',14)+'<span>'+E(t.what)+' <b>'+E(t.text??left(t.seconds))+'</b></span></li>').join('');
  details.hidden=!details.children.length;
  const reply=replies.get(uid),text=reply?.drawn===content(o)?reply.text:'';
  if(said.textContent!==text)said.textContent=text;
  said.hidden=!text;
  const html=buttonsFor(o,answer).map(([request,label,cls])=>'<button type="button" class="'+cls+'" data-ask="'+request+'"'+(busy?' disabled':'')+'>'+label+'</button>').join('');
  // Redraw the buttons only when they change, so the keyboard focus stays put.
  if(html!==drawnBar){bar.innerHTML=html;drawnBar=html}
  bar.hidden=!html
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
  act(uid,button.dataset.ask,button.dataset.ask==='publish'?{parts:partsOf(o)}:{})
 });

 // Runs `go` once Leko has let go of the rule; a seal can refuse, and then nothing changes.
 async function release(uid,go){
  if(live.has(uid)){
   const reply=await act(uid,'remove-rule');
   if(reply.outcome!=='saved'){toast(reply.text);return}
  }
  go()
 }
 async function switchRule(uid,on,go){
  if(live.has(uid)){
   const reply=await act(uid,'switch-rule',{on});
   if(!['saved','queued'].includes(reply.outcome)){toast(reply.text);return}
   if(reply.outcome==='queued')toast(reply.text)
  }
  go()
 }
 // True, with a message, when an enforced rule would leave the canvas without a seal check.
 function wouldLose(before,after){
  const kept=new Set(after.map(idOf)),lost=before.find(o=>live.has(idOf(o))&&!kept.has(idOf(o)));
  if(lost)toast('Leko still enforces “'+nameOf(lost.a)+'”. Select it and press Stop enforcing first.');
  return !!lost
 }
 if(lekoBridge.notice)setTimeout(()=>toast(lekoBridge.notice),400);
 return {changed,noteFor,release,switchRule,wouldLose}
})();
