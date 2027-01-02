const $=id=>document.getElementById(id),all=(s,e=document)=>[...e.querySelectorAll(s)],E=s=>String(s??'').replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
const ico=(n,s=18)=>'<svg aria-hidden="true" class="i" style="--sz:'+s+'px" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="'+(s<16?2.15:1.75)+'" stroke-linecap="round" stroke-linejoin="round">'+(icons[n]||icons.Box)+'</svg>';
all('[data-i]').forEach(e=>{e.innerHTML=ico(e.dataset.i,+e.dataset.s||18);if(e.title)e.setAttribute('aria-label',e.title)});
const L={modification:'Mod',modifications:'Mods',activation:'Activation',guard:'If',rule:'Rule',target:'Target',schedule:'Schedule',penalty:'Penalty',pass:'Pass',seal:'Seal',requirement:'Requirement',length:'Length',cap:'Cap',time:'Schedule',usage:'Limit'};
const I={rule:'SquareStack',target:'Target',schedule:'CalendarDays',penalty:'ShieldBan',pass:'Ticket',seal:'LockKeyhole',requirement:'Hourglass',length:'Clock',cap:'Layers3',time:'CalendarDays',usage:'Timer'};
const fieldLabels={SCOPE:'Where to apply',ACCESS_AMOUNT:'Access duration',TASK_AMOUNT:'Task duration',WAIT_AMOUNT:'Duration',WAIT_UNIT:'Duration unit',TASK_UNIT:'Task duration unit',LIMIT_AMOUNT:'Time allowance',LIMIT_UNIT:'Allowance unit',WORK_UNIT:'Focus duration unit',BREAK_UNIT:'Break duration unit',BUFFER_UNIT:'Buffer duration unit',RESET_AMOUNT:'Reset interval',RESET_UNIT:'Reset interval unit',INTERVAL:'Use limit interval',STATE:'Source rule state',DELAY:'Penalty duration',UNIT:'Duration unit',REPS:'Repetitions',EXERCISE:'Exercise',ACTIVITY:'Activity',CARDS:'Flashcards to review',RESTARTS:'Number of restarts',READ_UNIT:'Reading goal',PAGES:'Pages to read',TASK_MINUTES:'Activity time in minutes',CHARACTERS:'Characters to type',DURATION:'Access duration',FREQUENCY:'Use limit',NAME:'Rule name',ENABLED:'Status',APPS:'Apps, separated by commas',SITES:'Websites, separated by commas',TOPICS:'Topics',DESCRIPTION:'Description',START:'Start',END:'End',DAYS:'Days',WORK:'Work minutes',BREAK:'Break minutes',CYCLES:'Cycles',MINUTES:'Minutes',PERIOD:'Reset',SHARING:'Sharing',MAX:'Sessions',SECONDS:'Seconds',VERIFIER:'Add-on name',TARGETS:'Targets',COUNT:'Passes per day',MODE:'Mode',LENGTH:'Characters',TASK:'Task',BUFFER:'Buffer in minutes'};
const K='leko.spaces.1',P='leko.preferences.2',W=408,stage=$('stage'),world=$('world'),dialog=$('modal'),menu=$('menu');
// The window keeps the canvas and the settings. The page asks for them through the bridge.
const get=k=>lekoBridge.read(k),put=(k,v)=>lekoBridge.keep(k,v);
let prefs={style:'Same as my Mac',...get(P)};
let stacks=[],focus=0,scale=1,px=0,py=0,groupsOpen=new Set(['rule']),past=[],future=[],drag=null,tipTimer,activeMenu=null;
let tiny=()=>innerWidth<=759;
let density;
function sizeFrame(){
 density=tiny()?1:Math.min(1.15,Math.max(.92,Math.min(innerWidth/1503,innerHeight/914)));
 $('frame').style.setProperty('--ui',density);
 $('frame').classList.toggle('snug',$('frame').clientHeight<909);
 $('frame').classList.toggle('short',$('frame').clientHeight<860)
}
sizeFrame();
if(tiny())document.body.classList.add('closed');
function toast(v){$('toast').textContent=v;$('toast').hidden=false;clearTimeout(tipTimer);tipTimer=setTimeout(()=>$('toast').hidden=true,3500)}
function pref(){document.body.dataset.palette='soft';put(P,prefs)}
function fieldAliases(type){
 const m={};
 if(specs[type]?.passPart){m.MINUTES='ACCESS_AMOUNT';if(type==='leko_mental')m.TASK_MINUTES='TASK_AMOUNT'}
 if(['leko_countdown_pass','leko_engagement','leko_countdown_seal','leko_queued'].includes(type))m.SECONDS='WAIT_AMOUNT';
 if(type==='leko_time_limit')m.MINUTES='LIMIT_AMOUNT';
 return m
}
function migrateFields(type,fields){
 const out={...fields},aliases=fieldAliases(type);
 for(const [old,key] of Object.entries(aliases))if(out[key]==null&&out[old]!=null)out[key]=out[old];
 // A wait saved without a unit was always in seconds, whatever the default unit is today.
 if(aliases.SECONDS&&out.WAIT_AMOUNT!=null&&out.WAIT_UNIT==null)out.WAIT_UNIT='Seconds';
 return out
}
function migrateHoles(type,holes){const aliases=fieldAliases(type);return [...new Set((holes||[]).map(k=>aliases[k]||k))]}
function make(type,fields={}){
 fields=migrateFields(type,fields);
 if(communityById[type]){const p=communityById[type],k=communityKey(p);const custom=fields[k]!=null&&fields[k]!==p.value;fields={...fields,LIBRARY_ID:p.id,VERSION:custom?'local-snapshot':p.version,CONFIG:custom?p.config.replace('.json','-local.json'):p.config};}
 if(type==='leko_mental'&&fields){
  const renamed={'Listen to audio':'Listen','Watch a video':'Watch',Study:'Flashcards','Custom activity':'Choose activity'};
  if(Object.hasOwn(renamed,fields.ACTIVITY))fields={...fields,ACTIVITY:renamed[fields.ACTIVITY]}
 }
 if(type==='leko_physical'&&fields?.EXERCISE==='Custom exercise')fields={...fields,EXERCISE:'Push-ups'};
 let d=Object.hasOwn(specs,type)&&specs[type];if(!d)throw Error('Unknown block');let b={type,fields:{}};for(let f of d.fields.filter(x=>x.name)){let v=fields?.[f.name]??f.value??f.values?.[0];if(f.kind==='number'){v=Math.round(Number(v));if(!Number.isFinite(v)||v<f.min||v>f.max)throw Error('Invalid number')}else if(f.kind==='dropdown'){if(!f.values.includes(v)&&!(type==='leko_mental'&&f.name==='ACTIVITY'&&v==='Choose activity'))throw Error('Unsupported choice')}else if(typeof v!=='string'||v.length>400)throw Error('Invalid field');b.fields[f.name]=v}
 if(type==='leko_rule'&&fields.RULE_TYPE!=null){
  if(!['Mod','Modification','Restriction'].includes(fields.RULE_TYPE))throw Error('Unknown rule type');
  if(fields.RULE_TYPE!=='Restriction'){
   b.fields.RULE_TYPE=fields.RULE_TYPE;
   normalizeModTitle(b.fields);
  }
 }
 if(d.mod)return prepareMod(b,fields);
 if(needsActivity(b)&&typeof fields.PRACTICE==='string')b.fields.PRACTICE=fields.PRACTICE.slice(0,400);
 return b
}
const spec=b=>specs[b.type],kind=b=>spec(b).prev||'rule',sub=b=>['requirement','length','cap'].includes(kind(b)),isRule=a=>a?.[0]?.type==='leko_rule',nameOf=a=>isRule(a)?a[0].fields.NAME:'Loose blocks';
function decode(root){let a=[];function walk(b,depth){while(b){if(a.length>120||depth>3)throw Error('Rule too large');if(removedParts.includes(b.type)){b=b.next?.block;continue}let item=make(b.type,b.fields);if(b.type==='leko_device'&&b.fields?.ACTION)item.fields.ACTION=b.fields.ACTION;if(item.type==='leko_rule'&&typeof b.uid==='string'&&/^[a-z0-9_-]{1,100}$/i.test(b.uid))item.uid=b.uid;if(item.type==='leko_rule'&&['auto','manual'].includes(b.start))item.start=b.start;if(['leko_rule','leko_if'].includes(item.type)&&typeof b.test==='string'&&b.test.length<=400&&b.test.trim())item.test=b.test;
if(Array.isArray(b.holes)){let keys=spec(item).fields.filter(f=>f.name&&f.kind!=='dropdown').map(f=>f.name),holes=keys.filter(k=>migrateHoles(b.type,b.holes).includes(k));if(holes.length)item.holes=holes}
a.push(item);if(b.inputs?.BODY?.block)walk(b.inputs.BODY.block,depth+1);b=b.next?.block}}walk(root,0);upgrade(a);if(a[0]?.uid||activation(a)||!isRule(a))normalizeActivation(a);return a}
function encode(a){
 // Alternative passes share a bay and are represented by consecutive pass parts.
 // Each retains its own condition, duration and limit.
 let first,last;
 for(const b of a){
  const u=node(b.type,{...b.fields});
  if(b.uid)u.uid=b.uid;if(b.start)u.start=b.start;if(b.test)u.test=b.test;if(b.holes?.length)u.holes=b.holes.slice();
  if(!first)first=u;
  else if(last.type==='leko_rule')last.inputs={BODY:{block:u}};
  else last.next={block:u};
  last=u
 }
 return first
}
