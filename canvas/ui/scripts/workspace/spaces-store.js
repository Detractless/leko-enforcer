// Rules and loose parts share one coordinate system. The selected rule owns
// the toolbar. Every link refers to a persistent ID, never a name or position.
let active=-1,storageFailed=false,storageWarning=false;
const idOf=o=>isRule(o?.a)?o.a[0].uid:null;
const uid=()=>globalThis.crypto?.randomUUID?.()||'r'+Date.now().toString(36)+Math.random().toString(36).slice(2);
const rules=()=>stacks.filter(o=>isRule(o.a));
const findRule=id=>id&&stacks.find(o=>idOf(o)===id);
const chosen=()=>stacks[active];
const titleOf=id=>findRule(id)?.a[0].fields.NAME||'Choose rule';
const activation=a=>a.find(b=>kind(b)==='activation');
const modeOf=a=>activation(a)?.type.slice(5)||'none';
const immediate=b=>['leko_close','leko_minimize'].includes(b.type)||onDevice(b);
const referral=b=>['leko_linked','leko_activate'].includes(b.type);
function freshName(base,ignore=-1){
 let names=stacks.filter((o,i)=>isRule(o.a)&&i!==ignore).map(o=>nameOf(o.a)),n=2,name=base;
 while(names.includes(name))name=base+' '+n++;return name
}
// A rule that is still a drawing isn't switched off, only not activated yet.
const switchedOff=a=>a[0].fields.ENABLED==='Off'&&(!lekoBridge.inWindow||enforcement.holds(a[0].uid));
// A manual switch is part of a manual activation only. Older files could
// leave automatic rules permanently off, with no visible way to enable them.
// Leko knows whether an activated rule is on, so undo or an old file can't change it.
function normalizeActivation(a){
 for(const b of a)if(b.type==='leko_linked')b.fields.STATE??='Active';
 if(!isRule(a))return;
 if(modeOf(a)==='manual')a[0].fields.ENABLED=enforcement.switchOf(a[0].uid,a[0].fields.ENABLED);
 else delete a[0].fields.ENABLED;
 if(a.filter(isPass).length>1)a[0].fields.PASS_MODE='OR';else delete a[0].fields.PASS_MODE
}
function normalizeSelection(){
 for(const o of stacks)normalizeActivation(o.a);
 if(!idOf(chosen())||chosen().hidden)active=stacks.findIndex(o=>idOf(o)&&!o.hidden);
 if(!stacks[focus]||stacks[focus].hidden)focus=Math.max(0,active)
}
// Each space owns an independent board. Only the current board is mounted.
// Session-only history is deliberately kept out of autosave and export.
let spaces=[],currentSpace=0;
const sessions=new WeakMap();
function boardState(){
 return {shape:7,stacks,loose,focus,active,ruleNumbers:{...ruleNumbers},px,py,scale,w:stage.clientWidth,h:stage.clientHeight}
}
function save(){
 if(!spaces.length)return;
 spaces[currentSpace].board=boardState();
 storageFailed=!put(K,{shape:8,current:currentSpace,spaces});
 if(storageFailed&&!storageWarning&&(past.length||spaces.length>1)){
  storageWarning=true;toast('Autosave isn’t working. Export your spaces from the ⋯ menu.')
 }
 refreshTopButtons()
}
function mountSpace(index){
 cleanCarry();cleanup();clearTrace();closePop();
 currentSpace=index;
 const space=spaces[index],session=sessions.get(space);
 detailKey=null;
 setup(space.board);
 if(session){past=session.past;future=session.future}
 refreshTopButtons();
 spacePicker.focus({preventScroll:true})
}
function switchSpace(index){
 if(!spaces[index]||index===currentSpace)return;
 const prev=spaces[currentSpace];
 prev.board=boardState();
 sessions.set(prev,{past,future});
 mountSpace(index)
}
function newSpace(){
 let n=spaces.reduce((max,s)=>{const value=Number(/^Space (\d+)$/.exec(s.name)?.[1]);return Number.isSafeInteger(value)&&value<1000000000?Math.max(max,value):max},0)+1;
 const names=new Set(spaces.map(s=>s.name.toLowerCase()));
 while(names.has('space '+n))n++;
 spaces.push({name:'Space '+n,board:{stacks:[],loose:[],active:-1}});
 switchSpace(spaces.length-1)
}
function snapshot(board=boardState()){
 const {active,focus,px,py,scale,w,h,loose,stacks}=board;
 return {format:'leko-rule-workspace',version:1,board:{active,focus,px,py,scale,w,h,ruleNumbers:{...board.ruleNumbers}},loose:structuredClone(loose),
 workspace:{blocks:{languageVersion:0,blocks:stacks.map(o=>({...encode(o.a),x:o.x,y:o.y,hidden:!!o.hidden}))}}}
}
function read(data){
 let arr=data?.workspace?.blocks?.blocks??(data?.workspace&&Object.keys(data.workspace).length===0?[]:null);
 if(data?.format!=='leko-rule-workspace'||data.version!==1||!Array.isArray(arr)||arr.length>2000)throw Error('Choose a Leko workspace JSON file');
 return arr.filter(x=>x.next||!removedParts.includes(x.type)).map(x=>{let a=decode(x);if(!a.length||!valid(a,true))throw Error('Unexpected stack order');
 return {a,x:Number.isFinite(x.x)?x.x:0,y:Number.isFinite(x.y)?x.y:0,hidden:!!x.hidden}})
}
function importTabs(data,list,tokens){
 if(data.board)return {...data.board,stacks:list,loose:tokens};
 if(!data.ruleTabs)return {pages:list.map((o,i)=>({stacks:[o],loose:i?[]:tokens})),active:0};
 let i=0,j=0;
 const pages=data.ruleTabs.map(t=>{
  if(![t.count,t.tokens].every(n=>Number.isSafeInteger(n)&&n>=0))throw Error('Invalid rule data');
  return {stacks:list.slice(i,i+=t.count),loose:tokens.slice(j,j+=t.tokens),open:t.open}
 });
 if(i!==list.length||j!==tokens.length)throw Error('Incomplete workspace');
 return {pages,active:data.active}
}
// Older canvases allowed stacked mods. Keep the original ID and activation
// on the first rule. Additional mods follow it, preserving their own settings.
function separateSavedMods(board,ids){
 const extra=[];
 const names=new Set(board.stacks.filter(idOf).map(s=>nameOf(s.a)));
 let right=board.stacks.reduce((x,o)=>Math.max(x,o.x),-Infinity);
 for(const s of board.stacks){
  const mods=s.a.filter(b=>spec(b).mod);
  if(mods.length<2)continue;
  s.a=s.a.filter(b=>!spec(b).mod||b===mods[0]);
  for(const part of mods.slice(1)){
   let a=[part];
   if(modRules(s.a)){
    const base=spec(part).label;
    let title=base,i=2;
    while(names.has(title))title=base+' '+i++;
    names.add(title);
    const head={...make('leko_rule',{NAME:title,RULE_TYPE:'Mod'}),uid:uid()};
    ids.add(head.uid);
    const follow=make('leko_linked',{RULE:idOf(s),STATE:'Active'});
    const limits=s.a.filter(b=>isPass(b)||kind(b)==='seal');
    a=[head,follow,part,...structuredClone(limits)];
    normalizeActivation(a)
   }
   extra.push({x:right+=490,y:s.y,a,hidden:!!s.hidden})
  }
 }
 if(extra.length){
  board.stacks=board.stacks.concat(extra);
  delete board.scale;
  board.convertedMods=true
 }
}
function prepareBoard(data){
 let board=data;
 if(Array.isArray(data.pages)){
  board={stacks:[],loose:[],active:0};
  const ordered=[data.pages[data.active],...data.pages.filter((_,i)=>i!==data.active)].filter(Boolean);
  let x=0;
  for(const p of ordered){
   const all=[...p.stacks,...(p.loose||[])];if(!all.length)continue;
   const minX=Math.min(...all.map(s=>s.x)),minY=Math.min(...all.map(s=>s.y));
   for(const s of all){s.x+=x-minX;s.y-=minY}
   x=Math.max(...all.map(s=>s.x))+475;
   for(const s of p.stacks){
    if(isRule(s.a)&&p.open===false)s.hidden=true;
    board.stacks.push(s)
   }
   board.loose.push(...(p.loose||[]))
  }
  board.legacy=true
 }
 board.loose??=[];
 const ids=new Set();
 for(const s of board.stacks){
  let a=upgrade(s.a);
  if(a[0]?.type==='leko_if'){
   const condition=a.shift().test;if(condition)board.loose.push({type:'condition',value:condition,x:s.x,y:s.y-44})
  }
  if(!isRule(a)){normalizeActivation(a);continue}
  const h=a[0];
  if(!h.uid){
   h.uid=uid();
   if(!activation(a))a.splice(1,0,make('leko_'+(h.start==='manual'||(!h.start&&a.some(b=>b.type==='leko_pomodoro'))?'manual':'scheduled')))
  }
  delete h.start;normalizeActivation(a);
  if(ids.has(h.uid))throw Error('Duplicate rule ID');ids.add(h.uid)
 }
 board.stacks=board.stacks.filter(o=>o.a.length);
 // Older files could close a rule and reopen it from a list. Every rule now stays on the canvas.
 for(const o of board.stacks)delete o.hidden;
 separateSavedMods(board,ids);prepareNames(board);
 for(const o of board.stacks)for(const b of o.a)if(referral(b)&&!ids.has(b.fields.RULE))b.fields.RULE='';
 if(duplicateLinks(board.stacks))throw Error('Duplicate connection.');
 if(hasCycle(board.stacks))throw Error('These connections form a loop.');
 return board
}
function setup(data){
 const board=prepareBoard(data);ruleNumbers={...board.ruleNumbers};
 past=[];future=[];stacks=board.stacks;loose=board.loose;
 active=Number.isInteger(board.active)?board.active:0;focus=board.focus||0;normalizeSelection();
 px=py=0;scale=1;
 const same=[board.px,board.py,board.scale,board.w,board.h].every(Number.isFinite)&&board.scale>=.15&&board.scale<=2.5&&Math.abs(board.w-stage.clientWidth)<320&&Math.abs(board.h-stage.clientHeight)<300;
 if(same){px=board.px+(stage.clientWidth-board.w)/2;py=board.py+(stage.clientHeight-board.h)/2;scale=board.scale}
 render();if(!same)center((board.legacy||tiny())&&active>=0?active:null);save();
 if(board.convertedMods){delete board.convertedMods;toast('Extra mods now have separate slots on the canvas. Their rules are linked.')}
}
