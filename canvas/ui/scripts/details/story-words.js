// Describe the selected stack locally. Names and free text are always escaped.
const storyMark=v=>'<strong>'+E(v)+'</strong>';
function inWords(parts,join='and'){
 const words=parts.filter(Boolean);
 return words.length<2?words.join(''):words.slice(0,-1).join(', ')+(words.length>2?',':'')+' '+join+' '+words.at(-1)
}
const storyNames=(v,join='or')=>inWords(v.split(',').map(x=>x.trim()).filter(Boolean).map(storyMark),join);
const counted=(n,word)=>E(n)+' '+word+(n===1?'':'s');
const waitWords=s=>s>0&&s%3600===0?counted(s/3600,'hour'):s>0&&s%60===0?counted(s/60,'minute'):counted(s,'second');
const unitWord=u=>u.toLowerCase().replace(/s$/,'');
const durationWords=(n,u)=>counted(n,unitWord(u));
const unitShort={Seconds:'sec',Minutes:'min',Hours:'hr',Days:'d'};
const intervalUnit=f=>f.FREQUENCY.slice(4);
const intervalWords=f=>f.INTERVAL===1?intervalUnit(f):counted(f.INTERVAL,intervalUnit(f));
const useWords=f=>f.FREQUENCY==='Unlimited'?'as often as you like':'up to '+counted(f.COUNT,'use')+' per '+intervalWords(f);
const accessWords=f=>f.DURATION==='Rest of day'?'the rest of the day':durationWords(f.ACCESS_AMOUNT,f.DURATION);
const periodWords=f=>f.PERIOD==='Custom interval'?durationWords(f.RESET_AMOUNT,f.RESET_UNIT):({Hourly:'hour',Daily:'day',Weekly:'week',Monthly:'month'})[f.PERIOD];
const penaltyLength=f=>durationWords(f.DELAY,f.UNIT);
const markedLength=f=>'<strong class="timeWords">'+E(penaltyLength(f))+'</strong>';
function dayPhrase(value){
 const d=value.trim();
 return ({__proto__:null,'mon\u{2013}fri':'on weekdays','mon-fri':'on weekdays','weekdays':'on weekdays','weekends':'on weekends','every day':'every day','daily':'every day'})[d.toLowerCase()]||(/^(on |every )/i.test(d)?E(d):'on '+E(d))
}
function clockWords(value){
 const text=fmt(value);
 return /^\d{1,2}(:\d\d)?\s*(am|pm)$/i.test(text)?'<span class="timeWords">'+E(text)+'</span>':E(text)
}
function storyWindow(f){
 const time=v=>v.match(/^(today|tomorrow) +(.+)$/i);
 const first=time(f.START),last=time(f.END);
 const asTime=(v,parts)=>parts?clockWords(parts[2])+' '+parts[1].toLowerCase():clockWords(v);
 if(first&&last&&first[1].toLowerCase()===last[1].toLowerCase())return first[1].toLowerCase()+' from '+clockWords(first[2])+' to '+clockWords(last[2]);
 return 'from '+asTime(f.START,first)+' to '+asTime(f.END,last)
}
function targetWords(b){
 const f=b.fields,p=spec(b).communityPack;
 if(p){
  const values=E(f.CONFIG),name=storyMark(p.label);
  if(p.scope==='apps')return 'open an app in '+name+' ('+values+')';
  if(p.scope==='sites')return 'visit a site in '+name+' ('+values+')';
  return 'visit a website matching '+name+' ('+values+')'
 }
 switch(b.type){
  case 'leko_specific_apps':return 'open '+storyNames(f.APPS);
  case 'leko_allow_apps':return 'open any app other than '+storyNames(f.APPS);
  case 'leko_specific_sites':return 'visit '+storyNames(f.SITES);
  case 'leko_topic_sites':return 'visit a website about '+storyNames(f.TOPICS);
  case 'leko_allow_sites':return 'visit a site outside '+storyNames(f.SITES,'and')+' that isn’t about '+storyNames(f.TOPICS);
  case 'leko_custom_site':return 'visit a page matching “'+E(f.DESCRIPTION)+'”';
 }
}
function passWords(b,mod=false){
 const f=b.fields;
 const task=b.type==='leko_countdown_pass'?'Wait '+durationWords(f.WAIT_AMOUNT,f.WAIT_UNIT):
  b.type==='leko_engagement'?'Use '+E(f.TARGETS)+' for '+durationWords(f.WAIT_AMOUNT,f.WAIT_UNIT):
  b.type==='leko_mental'&&['Watch','Listen'].includes(f.ACTIVITY)?
   (f.ACTIVITY==='Watch'?'Watch a video':'Listen to audio')+' for '+durationWords(f.TASK_AMOUNT,f.TASK_UNIT):E(passTask(b));
 return task+(mod?' to pause this mod for ':' to get access for ')+accessWords(f)+'. You can earn this pass '+(f.FREQUENCY==='Unlimited'?'as often as you like':'up to '+counted(f.COUNT,'time')+' per '+intervalWords(f))+'.'
}
function sealWords(b){
 const f=b.fields;
 switch(b.type){
  case 'leko_countdown_seal':return 'To change this rule, you’ll need to wait '+durationWords(f.WAIT_AMOUNT,f.WAIT_UNIT)+'.';
  case 'leko_queued':return 'Changes to this rule take effect after '+durationWords(f.WAIT_AMOUNT,f.WAIT_UNIT)+'.';
  case 'leko_typing_seal':return 'To change this rule, you’ll need to type '+counted(f.LENGTH,'character')+' of '+(f.MODE==='Random text'?'random text':'the specified text')+'.';
  case 'leko_window_seal':return 'You can only edit this rule '+dayPhrase(f.DAYS)+' from '+clockWords(f.START)+' to '+clockWords(f.END)+'.';
  case 'leko_active_seal':return 'You can’t edit the rule during its scheduled hours'+(f.BUFFER?' or within '+durationWords(f.BUFFER,f.BUFFER_UNIT)+' of them':'')+'.';
  case 'leko_partner':return f.PREVIEW==='Set'?'You’ll need your partner’s password to change this rule.':'Set a partner password to protect this rule from changes.';
  case 'leko_restart_seal':return 'To change this rule, you’ll need to restart your computer '+(f.RESTARTS===1?'once':f.RESTARTS===2?'twice':E(f.RESTARTS)+' times')+'.';
 }
}
// Show the configured start and connections without simulating runtime activity.
function incomingTriggers(o){
 return links().filter(edge=>!edge.follows&&edge.to===o)
}
function ruleState(o,sources){
 const a=o.a,mode=modeOf(a);
 if(a[0].fields.ENABLED==='Off')return ['off','Off'];
 const follows=mode==='linked'&&findRule(activation(a).fields.RULE);
 if(mode==='triggered'&&!sources.length)return ['setup','No trigger configured'];
 if(mode==='linked'&&!follows)return ['setup','No source rule selected'];
 if(mode==='none')return ['setup','Choose how to start'];
 if(issues(a).length)return ['setup','Needs setup'];
 if(mode==='linked'){
  const name=nameOf(follows.a),wantOn=activation(a).fields.STATE==='Active';
  if(issues(follows.a).length)return ['setup',name+' needs setup'];
  // A schedule or conditional rule has no live runtime in the editor.
  if(modeOf(follows.a)!=='manual'||follows.a[0].test||follows.a.some(b=>['time','usage'].includes(kind(b))))
   return ['waiting','Linked to '+name];
  const on=follows.a[0].fields.ENABLED==='On';
  return on===wantOn?['ready',name+' is '+(on?'active':'inactive')]:['waiting','Waiting for '+name+' to turn '+(wantOn?'on':'off')]
 }
 if(mode==='triggered'){
  const allSources=[...new Set(sources.map(e=>e.from))];
  const enabled=allSources.filter(r=>r.a[0].fields.ENABLED!=='Off');
  const ready=enabled.filter(r=>!issues(r.a).length);
  if(!enabled.length)return ['off',allSources.length===1?nameOf(allSources[0].a)+' is off':'All source rules are off'];
  if(!ready.length)return ['setup',enabled.length===1?nameOf(enabled[0].a)+' needs setup':'Source rules need setup'];
  return ['waiting',ready.length===1?'Waiting for '+nameOf(ready[0].a):'Waiting for one of '+ready.length+' rules']
 }
 if(mode==='scheduled')return ['ready',a.some(b=>kind(b)==='usage')?'Waiting for the limit':a.some(b=>b.type==='leko_always')?'Always on':'Scheduled'];
 return ['ready','On']
}
function writeRuleState(status,o,sources){
 const [state,label]=ruleState(o,sources);
 status.hidden=false;
 status.dataset.state=state;
 if(status.title===label)return;
 status.title=label;
 const text=document.createElement('span');text.className='stateText';text.textContent=label;
 status.replaceChildren(text)
}
