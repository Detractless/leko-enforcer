function drawPage(){
 normalizeSelection();updateSpaceTitle();
 const name=active>=0?nameOf(chosen().a):'Rule canvas';
 stage.setAttribute('aria-label',name);document.title=name+' · Leko';
 $('empty').innerHTML='<h2>Rule canvas</h2><button class="primary" data-action="new">New rule</button>'+(rules().length?'<button class="primary" data-action="rules">All rules</button>':'')
}
function selectRule(i){
 const o=stacks[i];if(!idOf(o))return;
 active=i;focus=i;drawPage();updateDetails();highlightLinks();save()
}
function markNavigation(action){
 for(const button of all('.sidefoot [data-action]')){
  if(button.dataset.action===action)button.setAttribute('aria-current','page');
  else button.removeAttribute('aria-current')
 }
}
dialog.addEventListener('close',()=>{if(!dialog.open&&catalog.hidden)markNavigation('canvasNav')});
function chooseRule(){
 markNavigation('rules');
 hideMobile();closePop();
 dialogBox('All rules','<input id="findRule" type="search" placeholder="Search rules" aria-label="Search rules"><div id="ruleList"></div><div class="buttons"><button type="button" id="newFromList" class="primary">New rule</button></div>');
 const find=$('findRule'),list=$('ruleList');
 const fill=()=>{list.innerHTML=stacks.map((o,i)=>!idOf(o)||!nameOf(o.a).toLowerCase().includes(find.value.toLowerCase())?'':'<button class="ruleRow '+(i===active?'current':'')+'" data-page="'+i+'">'+ico(modRules(o.a)?'SlidersHorizontal':glyph(activation(o.a)?.type||'leko_rule','rule'),16)+'<span class="grow">'+E(nameOf(o.a))+'</span>'+(o.hidden?'<small>Reopen</small>':ico(active===i?'Check':'ChevronRight',14))+'</button>').join('')||'<div class="empty">No matching rules</div>'};
 find.oninput=fill;fill();
 list.onclick=e=>{const btn=e.target.closest('[data-page]');if(!btn)return;dialog.close();const i=+btn.dataset.page;stacks[i].hidden=false;active=focus=i;render();center(i)};
 find.onkeydown=e=>{if(e.key==='Enter'){e.preventDefault();list.querySelector('button')?.click()}};
 $('newFromList').onclick=()=>{dialog.close();makeRule()}
}
function deletePage(i=active){
 const o=stacks[i],id=idOf(o);if(!id)return;
 const count=stacks.flatMap(s=>s.a).filter(b=>referral(b)&&b.fields.RULE===id).length;
 dialogBox('Delete '+E(nameOf(o.a))+'?', '<p>'+(count?'Connected parts will need a new rule. ':'')+'You can undo this change.</p>',()=>{
  enforcement.release(id,()=>commit(()=>{
   const at=stacks.indexOf(findRule(id));if(at<0)return;
   for(const s of stacks)for(const b of s.a)if(referral(b)&&b.fields.RULE===id)b.fields.RULE='';
   stacks.splice(at,1);active=-1;focus=0
  }))
 },'Delete')
}
function positionForNew(){
 const items=stacks.filter(s=>!s.hidden);
 if(!items.length)return {x:0,y:0};
 return {x:Math.max(...items.map(s=>s.x+(world.children[stacks.indexOf(s)]?.offsetWidth||350)))+130,y:chosen()?.y||0}
}
function insertRule(a,pos){
 upgrade(a);const h=a[0];h.uid=uid();h.fields.NAME=freshName(h.fields.NAME?.trim()?h.fields.NAME:defaultRuleName(modRules(a)));
 if(!activation(a)&&h.start!=='blank'){
  const mode=h.start==='manual'||a.some(b=>b.type==='leko_pomodoro')?'manual':'scheduled';
  a.splice(1,0,make('leko_'+mode))
 }
 delete h.start;stacks.push({...pos,a});focus=active=stacks.length-1;return h.uid
}
// A fresh frame needs room for the parts that will grow out of its right side.
function clearSpot(pos,ignore=-1,w=365,h=520){
 const boxes=stacks.flatMap((s,i)=>{
  const el=world.children[i];
  if(!idOf(s)||s.hidden||i===ignore||!el||s.y+el.offsetHeight+24<pos.y||pos.y+h+24<s.y)return [];
  return [{left:s.x-w-64,right:s.x+Math.max(305,el.offsetWidth)+64}]
 });
 const clear=x=>boxes.every(b=>x<=b.left||x>=b.right);
 if(clear(pos.x))return pos;
 const choices=boxes.flatMap(b=>[b.left,b.right]).filter(clear);
 choices.sort((x,y)=>Math.abs(x-pos.x)-Math.abs(y-pos.x));
 return {...pos,x:choices[0]??pos.x}
}
function openRule(a,pos){
 const loc=pos?clearSpot(pos):positionForNew();
 commit(()=>insertRule(a,loc));
 if(pos&&loc===pos)revealStack(active);else if(tiny()||rules().length>3)center(active);else center()
}
function duplicatePage(i){
 let a=structuredClone(stacks[i].a);
 a[0].fields.NAME=numericTitle.test(nameOf(a))?defaultRuleName(modRules(a)):nameOf(a)+' copy';
 a[0].start='blank';openRule(a)
}
function makeRule(){
 let suggested=defaultRuleName(false);
 hideMobile();dialogBox('New rule','<label>Rule name<input name="name" required maxlength="100" value="'+E(suggested)+'"></label><label>Rule type<select name="kind"><option value="target">Target rule</option><option value="modification">Mod rule</option></select></label>',data=>{
 const n=data.get('name').trim();if(!n)return false;
 openRule(starterParts(n,data.get('kind')==='modification'));resetSearch()
 },'Create rule')
 const form=dialog.querySelector('form'),input=form.elements.namedItem('name');
 form.elements.namedItem('kind').onchange=e=>{
  if(input.value.trim()!==suggested)return;
  suggested=defaultRuleName(e.target.value==='modification');
  input.value=suggested
 }
}
function state(){return JSON.stringify({stacks,focus,loose,active,ruleNumbers})}
function restoreState(s){({stacks,focus,loose,active,ruleNumbers}=JSON.parse(s));normalizeSelection()}
function commit(fn,redraw=render){
 const prev=state(),selected=idOf(chosen()),before=active;
 fn();
 if(before===active&&selected&&idOf(chosen())!==selected)active=stacks.findIndex(o=>idOf(o)===selected);
 if(idOf(stacks[focus])&&!stacks[focus].hidden)active=focus;
 normalizeSelection();
 if(hasCycle(stacks)||duplicateLinks(stacks)){
  const loop=hasCycle(stacks);restoreState(prev);render();toast(loop?'That connection would create a loop.':'This rule already has that connection.');return false
 }
 for(const {a} of rules())noteNumber(nameOf(a));
 if(prev!==state()){past.push(prev);if(past.length>90)past.shift();future=[]}
 redraw();if(redraw!==render){drawLinks();updateDetails()}save();return true
}
function historyMove(from,to){
 if(!from.length||enforcement.wouldLose(stacks,JSON.parse(from.at(-1)).stacks))return;
 to.push(state());restoreState(from.pop());
 render();revealStack(active);save()
}

function fmt(s){let m=String(s).match(/^(\d{1,2})(?::(\d{2}))?\s*(am|pm)?$/i);if(!m||prefs.style==='Same as my Mac')return s;let h=+m[1];if(m[3])h=h%12+(/pm/i.test(m[3])?12:0);return prefs.style==='24-hour'?String(h).padStart(2,'0')+':'+(m[2]||'00'):(h%12||12)+':'+(m[2]||'00')+(h>=12?' PM':' AM')}
function summary(b){
 if(b.type==='leko_linked')return 'While '+titleOf(b.fields.RULE)+' is '+b.fields.STATE.toLowerCase();
 if(b.fields.DELAY)return (b.type==='leko_activate'?'Activate '+titleOf(b.fields.RULE):spec(b).label)+' · '+b.fields.DELAY+' '+b.fields.UNIT.toLowerCase();
 if(isPass(b))return passLabel(b);let f=b.fields,d=spec(b),v=f.SITES||f.APPS||f.TOPICS||f.DESCRIPTION;
 if(d.communityPack)return d.label+' · '+f.CONFIG;
switch(b.type){case 'leko_specific_apps':case 'leko_specific_sites':return v;case 'leko_allow_apps':case 'leko_allow_sites':return 'All except '+[v,f.SITES&&f.TOPICS].filter(Boolean).join(' · ');case 'leko_topic_sites':return 'Topic · '+v;case 'leko_custom_site':return 'Custom · '+v;case 'leko_if':return b.test||'Choose a condition';case 'leko_device':return 'Whole device';case 'leko_routine':return (f.DAYS==='Mon\u{2013}Fri'?'Weekdays':f.DAYS)+' · '+fmt(f.START)+' \u{2013} '+fmt(f.END);case 'leko_once':return fmt(f.START)+' \u{2013} '+fmt(f.END);case 'leko_pomodoro':return 'Pomodoro · '+durationWords(f.WORK,f.WORK_UNIT)+' / '+durationWords(f.BREAK,f.BREAK_UNIT)+' × '+f.CYCLES;case 'leko_time_limit':return durationWords(f.LIMIT_AMOUNT,f.LIMIT_UNIT)+' per '+periodWords(f)+' · '+f.SHARING.toLowerCase();case 'leko_session_limit':return f.MAX+' sessions per '+periodWords(f);case 'leko_countdown_seal':case 'leko_countdown_pass':case 'leko_queued':return (b.type==='leko_queued'?'Queued delay':'Countdown')+' · '+durationWords(f.WAIT_AMOUNT,f.WAIT_UNIT);case 'leko_timed':return f.MINUTES+' minutes';case 'leko_limited':return f.COUNT+' per day';case 'leko_partner':return f.PREVIEW==='Set'?'Partner password · Sample set':'Partner password · Unset';
case 'leko_restart_seal':return 'Restart computer '+f.RESTARTS+' '+(f.RESTARTS===1?'time':'times');
case 'leko_window_seal':return f.DAYS+' · '+fmt(f.START)+' \u{2013} '+fmt(f.END);default:return [d.label,...Object.values(f)].join(' · ')}}
const order=['rule','guard','activation','target','modification','time','usage','penalty','pass','requirement','length','cap','seal'];
function valid(a,legacyMods=false){if(!a.length)return false;let kinds=a.map(kind);
 const hasMods=kinds.includes('modification');
 if(hasMods&&isRule(a)&&!modRules(a))return false;
 if((hasMods||modRules(a))&&kinds.some(k=>['target','penalty','usage','guard'].includes(k)))return false;
 if(!kinds.every((k,i)=>i===0||(['penalty','pass'].includes(k)||legacyMods&&k==='modification')&&kinds[i-1]===k||order.indexOf(k)>order.indexOf(kinds[i-1])))return false;if(kinds.includes('guard')&&kinds.indexOf('guard')!==(isRule(a)?1:0))return false;
if(a.filter(immediate).length>1||['leko_mute','leko_extend'].some(t=>a.filter(b=>b.type===t).length>1))return false;
let whole=a.some(b=>b.type==='leko_device');if(whole&&(kinds.includes('penalty')||kinds.includes('usage')||kinds.includes('pass')))return false;
if(a.some(sub)&&!sub(a[0])&&!a.some(b=>b.type==='leko_earn'))return false;if(sub(a[0])&&a.some(b=>!sub(b)))return false;
return true}
function issues(a){let k=a.map(kind),whole=a.some(b=>b.type==='leko_device'),q=[];if(!isRule(a))return ['Attach to a rule'];if(a.some(b=>b.holes?.length))q.push('Fill the empty inputs');if(!activation(a))q.push('Add an activation');
if(a.some(b=>referral(b)&&!findRule(b.fields.RULE)))q.push('Choose a rule to connect');
if(a.filter(isPass).length>3)q.push('Use at most three passes.');if(a.filter(b=>kind(b)==='penalty').length>3)q.push('Use at most three penalties.');if(modRules(a)){if(!k.includes('modification'))q.push('Add a mod');else if(k.indexOf('modification')!==k.lastIndexOf('modification'))q.push('Use one mod per rule.')}else if(!k.includes('target'))q.push('Add a target');if(modeOf(a)==='scheduled'&&!k.includes('time')&&!k.includes('usage'))q.push('Add a schedule');if(!modRules(a)&&!whole&&!k.includes('penalty'))q.push('Choose a penalty');if(a.some(b=>b.type==='leko_mute')&&!a.some(isPass))q.push('Add a pass to disable');if(a.some(needsActivity))q.push('Choose a new mental activity.');
if(a.some(b=>spec(b).group==='legacy'&&kind(b)==='pass'))q.push('Remove or replace the retired pass.');
if(a.some(b=>spec(b).group==='legacy'&&kind(b)==='seal'))q.push('Remove or replace the retired seal.');
if(k.includes('target')&&a.some(b=>b.type==='leko_minimize')&&!a.some(b=>b.fields.APPS))q.push('Minimize applies to apps');if(a.some(b=>b.fields.SHARING==='Separate')&&!a.some(b=>(b.type==='leko_specific_sites'||spec(b).communityPack?.scope==='sites')&&b.fields.SITES?.includes(',')))q.push('Separate limits need multiple websites');return q}
