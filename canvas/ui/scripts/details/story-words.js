// Describe the selected stack locally. Names and free text are always escaped.
// It reads like a rule book: say what happens or what is still open, never give an order, and never
// name Leko. Bold is only for names: websites, apps, topics and other rules.
const storyMark=v=>'<strong>'+E(v)+'</strong>';
function inWords(parts,join='and'){
 const words=parts.filter(Boolean);
 return words.length<2?words.join(''):words.slice(0,-1).join(', ')+(words.length>2?',':'')+' '+join+' '+words.at(-1)
}
const storyNames=(v,join='or')=>inWords(namesIn(v).map(storyMark),join);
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
const wholeLength=f=>'<span class="timeWords">'+E(penaltyLength(f))+'</span>';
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
  return ({apps:'open an app in ',sites:'visit a site in ',topics:'visit a website matching '})[p.scope]+storyMark(p.label)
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
 return task+(mod?' to pause this mod for ':' to get access for ')+accessWords(f)+', '+(f.FREQUENCY==='Unlimited'?'as often as you like':(f.COUNT===1?'once':'up to '+counted(f.COUNT,'time'))+' per '+intervalWords(f))+'.'
}
function sealWords(b){
 const f=b.fields;
 switch(b.type){
  case 'leko_countdown_seal':return 'To change this rule, wait '+durationWords(f.WAIT_AMOUNT,f.WAIT_UNIT)+'.';
  case 'leko_queued':return 'Changes take effect after '+durationWords(f.WAIT_AMOUNT,f.WAIT_UNIT)+'.';
  case 'leko_typing_seal':return 'To change this rule, type '+counted(f.LENGTH,'character')+' of '+(f.MODE==='Random text'?'random text':'the specified text')+'.';
  case 'leko_window_seal':return 'You can only edit it '+dayPhrase(f.DAYS)+' from '+clockWords(f.START)+' to '+clockWords(f.END)+'.';
  case 'leko_active_seal':return 'You can’t edit it during its scheduled hours'+(f.BUFFER?' or within '+durationWords(f.BUFFER,f.BUFFER_UNIT)+' of them':'')+'.';
  case 'leko_partner':return f.PREVIEW==='Set'?'Changing it needs your partner’s password.':'This rule isn’t protected until a partner password is set.';
  case 'leko_restart_seal':return 'To change this rule, restart your computer '+(f.RESTARTS===1?'once':f.RESTARTS===2?'twice':E(f.RESTARTS)+' times')+'.';
 }
}
// Show the configured start and connections without simulating runtime activity.
function incomingTriggers(o){
 return links().filter(edge=>!edge.follows&&edge.to===o)
}
// A rule is on or off, nothing in between. It is on once Leko has it and its switch, if it has one, is on; a later
// edit doesn't turn it off, because Leko keeps running what it has. What is missing or awaited is in the steps.
function isOn(o){
 return !switchedOff(o.a)&&(lekoBridge.inWindow?enforcement.holds(idOf(o)):!issues(o.a).length)
}
function writeRuleState(status,o){
 const on=isOn(o),label=on?enforcement.timeLeft(idOf(o),'On'):'Off';
 status.hidden=false;
 status.dataset.state=on?'on':'off';
 if(status.title===label&&status.childElementCount)return;
 status.title=label;
 const text=document.createElement('span');text.className='stateText';text.textContent=label;
 status.replaceChildren(text)
}
