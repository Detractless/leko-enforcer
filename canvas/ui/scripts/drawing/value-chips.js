let loose=[],carry=null,typing=null;
const bank=[
 ['number',15],['number',30],['number',60],['number',90],
 ['clock','8 AM'],['clock','6 PM'],['clock','Now'],
 ['sites','youtube.com'],['sites','reddit.com'],['sites','Active site'],
 ['apps','Active app'],['apps','Safari'],
 ['days','Weekdays'],['days','Weekends'],['condition','Focus is on'],['condition','Limit reached'],['condition','Pass is active'],['condition','After 9 PM']
].map(([type,value])=>({type,value}));
const isHex=t=>['condition','days'].includes(t),ft=f=>f.kind==='number'?'number':({SITES:'sites',APPS:'apps',DAYS:'days',START:'clock',END:'clock'})[f.name]||'text';
const hint={number:'number',sites:'website',apps:'app',days:'days',clock:'time',text:'text',condition:'condition'};
const printable=(type,val)=>(type==='days'||type==='condition')?({'Mon\u{2013}Fri':'Weekdays','Sat\u{2013}Sun':'Weekends'}[val]||val):type==='clock'?fmt(val):val;
// Websites, apps and topics are kept as names with commas between them.
const namesIn=v=>v.split(',').map(x=>x.trim()).filter(Boolean);
const holdsNames=(t,attrs)=>t==='sites'||t==='apps'||/data-key="(TOPICS|TARGETS)"/.test(attrs);
function shownNames(v){
 const [first='',...more]=namesIn(v);
 return '<span>'+E(first)+'</span>'+(more.length?'<span class="moreNames">+'+more.length+'</span>':'')
}
function chip(t,v,attrs='',empty=false){
 let label=empty?hint[t]:printable(t,v);
 const names=holdsNames(t,attrs);
 if(names)attrs+=' data-names';
 return '<button type="button" class="chip '+(isHex(t)?'hex':'round')+(empty?' vacant':'')+'" data-token="'+t+'" '+attrs+' aria-label="'+E(hint[t]+' '+label)+'" title="'+E(attrs.includes('data-bank')?(t==='condition'?'Drag onto Start to set a condition':t==='days'?'Drag onto Start or into a day field':'Drag into a matching input'):empty?'Drag a '+hint[t]+' here or type a value':label+' · Click to edit or drag to move')+'">'+(names&&!empty?shownNames(v):'<span>'+(empty&&t==='condition'?'':(empty?'+ ':'')+E(label))+'</span>')+'</button>'
}
function palette(q){
 let html='';
 for(let hex of [false,true]){
  let title=hex?'Conditions':'Values',group=title.toLowerCase(),list=bank.map((t,i)=>isHex(t.type)===hex&&(group+' '+t.value+' '+hint[t.type]).toLowerCase().includes(q)?chip(t.type,t.value,'data-bank="'+i+'"'):'').join('');
  if(!list)continue;
  let open=q||groupsOpen.has(group);
  html+='<section class="group"><button class="groupbtn" data-group="'+group+'" aria-expanded="'+!!open+'"><span class="symbol '+(hex?'hex':'round')+'"></span><span class="grow">'+title+'</span>'+ico(open?'ChevronUp':'ChevronDown',15)+'</button>'+(open?'<div class="tray">'+list+'</div>':'')+'</section>'
 }
 return html
}
function locationOf(el){
 if(el.hasAttribute('data-bank'))return {source:'bank',...bank[+el.dataset.bank]};
 if(el.hasAttribute('data-free'))return {source:'free',index:+el.dataset.free,...loose[+el.dataset.free]};
 let i=+el.closest('.stack').dataset.idx,j=+el.closest('.piece').dataset.row,b=stacks[i].a[j],key=el.dataset.key,f=spec(b).fields.find(x=>x.name===key),value=key==='test'?b.test:b.fields[key];
 return {source:'slot',i,j,b,key,f,value,type:el.dataset.token,empty:key==='test'?!value:!!b.holes?.includes(key)}
}
function durationChoice(b,key,body){
 return '<button class="choice" data-choice="'+key+'" title="'+E(fieldLabels[key]||key)+'">'+E(body??b.fields[key])+ico('ChevronDown',12)+'</button>'
}
function timeInputs(b){
 const f=b.fields,inp=k=>chip('number',f[k],'data-key="'+k+'"',b.holes?.includes(k));
 const dt=(key,u)=>inp(key)+durationChoice(b,u,unitShort[f[u]]);
 const row=x=>'<div class="inputs">'+x+'</div>';
 if(b.type==='leko_pomodoro')return row(dt('WORK','WORK_UNIT')+' work '+dt('BREAK','BREAK_UNIT')+' break × '+inp('CYCLES'));
 if(['leko_countdown_seal','leko_queued'].includes(b.type))return row((b.type==='leko_queued'?'Delay ':'Wait ')+dt('WAIT_AMOUNT','WAIT_UNIT'));
 if(b.type==='leko_active_seal')return row('Buffer '+dt('BUFFER','BUFFER_UNIT'));
 if(kind(b)==='usage'){
  const limit=b.type==='leko_time_limit'?dt('LIMIT_AMOUNT','LIMIT_UNIT'):inp('MAX')+' sessions';
  const reset=f.PERIOD==='Custom interval'?durationChoice(b,'PERIOD','Every')+' '+dt('RESET_AMOUNT','RESET_UNIT'):durationChoice(b,'PERIOD');
  return row(limit+' '+reset+(b.type==='leko_time_limit'?' '+durationChoice(b,'SHARING'):''))
 }
 return null
}
function fieldsHTML(b){
 const customTime=timeInputs(b);if(customTime!==null)return customTime;
 if(b.type==='leko_partner'){
  const set=b.fields.PREVIEW==='Set';
  return '<div class="inputs"><span>Partner password</span><button type="button" class="passwordPreview" aria-label="'+(set?'Change':'Set')+' sample partner password" title="Use a sample password. The text is discarded.">'+(set?'••••••••':ico('KeyRound',14)+'Set')+'</button></div>'
 }
 if(b.type==='leko_restart_seal'){
  const missing=b.holes?.includes('RESTARTS'),count=b.fields.RESTARTS;
  return '<div class="inputs"><span>Restart computer</span>'+chip('number',count,'data-key="RESTARTS"',missing)+'<span data-unit="RESTARTS">'+(count===1&&!missing?'time':'times')+'</span></div>'
 }
 const fs=spec(b).fields.filter(f=>f.name);
 if(!fs.length)return '<span class="partName">'+E(summary(b))+'</span>';
 let fragments=fs.map(f=>{
  let k=f.name,v=b.fields[k];
  if(f.kind==='dropdown')return '<button class="choice" data-choice="'+k+'" title="'+E(fieldLabels[k]||k)+'">'+E(v)+ico('ChevronDown',12)+'</button>';
  let unit=({WORK:'min work',BREAK:'min break',CYCLES:'',MINUTES:'min',MAX:'sessions',SECONDS:'sec',COUNT:'per day',LENGTH:'chars',BUFFER:'min buffer'})[k];
  return (k==='CYCLES'?'<span title="Cycles">×</span>':k==='END'?'<span>to</span>':k==='START'&&b.fields.DAYS?'<span>from</span>':'')+chip(ft(f),v,'data-key="'+k+'"',b.holes?.includes(k))+(unit?'<span>'+unit+'</span>':'')
 });
 let prefix=({leko_allow_apps:'All apps except',leko_allow_sites:'All websites except',leko_topic_sites:'Topic',leko_custom_site:'Custom',leko_timed:'For',leko_countdown_pass:'Wait',leko_countdown_seal:'Wait',leko_queued:'Delay',leko_typing_seal:'Type',leko_active_seal:'Buffer',leko_verifier_pass:'Verify',leko_engagement:'Engage',leko_pomodoro:''})[b.type];
 return '<div class="inputs">'+(prefix?'<span>'+prefix+'</span>':'')+fragments.join('')+'</div>'
}
function validToken(t){
 return !!t&&Object.hasOwn(hint,t.type)&&(t.type==='number'?Number.isInteger(t.value)&&t.value>=0&&t.value<=100000:typeof t.value==='string'&&!!t.value.trim()&&t.value.length<=400)
}
function fits(t,d){
 if(!d||!validToken(t))return false;
 if(d.key==='test')return isHex(t.type);
 if(d.type==='text')return !isHex(t.type);
 if(d.type==='days'&&d.key==='DAYS'&&t.type==='condition'&&['Weekdays','Weekends','Mon\u{2013}Fri','Sat\u{2013}Sun','Every day'].includes(t.value))return true;
 if(t.type!==d.type)return false;
 return t.type!=='number'||t.value>=d.f.min&&t.value<=d.f.max
}
function putInput(d,value){
 if(d.source==='free'){loose[d.index].value=value;return}
 if(d.key==='test')d.b.test=String(value);
 else{
 d.b.fields[d.key]=d.f.kind==='number'?Number(value):String(value);
 if(d.b.holes){d.b.holes=d.b.holes.filter(k=>k!==d.key);if(!d.b.holes.length)delete d.b.holes}
 }
 focus=d.i
}
function unplug(d){
 if(d.source==='free')loose.splice(d.index,1);
 if(d.source!=='slot')return;
 if(d.key==='test')delete d.b.test;
 else{d.b.holes=[...new Set([...(d.b.holes||[]),d.key])];d.b.fields[d.key]=d.f.value}
}
// Keep other inputs mounted so clicking the next field also finishes this edit.
function refreshInput(el,d){
 const {value,type,empty}=locationOf(el),label=empty?hint[type]:printable(type,value);
 el.classList.toggle('vacant',empty===true);
 el.title=empty?'Drag a '+label+' here or type a value':label+' · Click to edit or drag to move';
 el.setAttribute('aria-label',hint[type]+' '+label);
 if(el.hasAttribute('data-names')&&!empty)el.innerHTML=shownNames(value);
 else{
  el.querySelector('.moreNames')?.remove();
  el.querySelector('span').textContent=(empty?'+ ':'')+label
 }
 if(d.key==='RESTARTS')el.closest('.piece').querySelector('[data-unit="RESTARTS"]').textContent=value===1?'time':'times';
 if(d.source==='slot'&&isPass(d.b)){
  el.closest('.piece').title=passTask(d.b)+' · Drag to move or detach';
  const unit=el.closest('.piece').querySelector('[data-unit="'+d.key+'"]');
  if(unit)unit.textContent=passUnit(d.b,d.key)
 }
 if(d.source==='free')return;
 const root=el.closest('.stack');
 root.querySelector('.note')?.remove();
 root.insertAdjacentHTML('beforeend',stackNotice(stacks[d.i].a));
 drawShapes(root)
}
// This is a UI preview. Only the state of the mock seal enters history or saved files.
function previewPassword(button){
 if(typing)return;
 const block=stacks[+button.closest('.stack').dataset.idx].a[+button.closest('.piece').dataset.row];
 const input=document.createElement('input');
 input.type='password';input.className='literal previewEntry';input.autocomplete='new-password';
 input.placeholder='Demo only';input.setAttribute('aria-label','Sample password only');
 input.title='Use a sample password. The text is discarded.';
 button.replaceWith(input);typing=input;input.focus({preventScroll:true});
 function finish(cancel){
  if(typing!==input)return;
  const filled=input.value.length>0;
  input.value='';typing=null;input.replaceWith(button);
  if(!cancel&&filled){
   commit(()=>{block.fields.PREVIEW='Set'},()=>{
    button.textContent='••••••••';button.setAttribute('aria-label','Change sample partner password')
   });
   toast('Sample set. Password text discarded.')
  }
 }
 input.onkeydown=e=>{
  e.stopPropagation();
  if(e.key==='Enter'||e.key==='Escape'){e.preventDefault();finish(e.key==='Escape');button.focus({preventScroll:true})}
 };
 input.onblur=()=>finish(false)
}
function fieldEdit(el,d){
 if(typing)return;
 const inp=document.createElement('input');
 inp.className='literal';inp.type=d.type==='number'?'number':'text';inp.value=d.empty?'':d.value;
 inp.placeholder=hint[d.type];inp.maxLength=400;inp.setAttribute('aria-label',hint[d.type]);
 if(inp.type==='number'){inp.min=d.f?.min??0;inp.max=d.f?.max??100000;inp.step=1}
 const w=el.offsetWidth,h=el.offsetHeight;
 if(d.source==='free'){inp.style.left=el.style.left;inp.style.top=el.style.top}
 inp.style.width=w+'px';inp.style.height=h+'px';
 inp.style.borderRadius=isHex(d.type)?'6px':'20px';
 inp.setAttribute('aria-label',fieldLabels[d.key]||hint[d.type]);
 el.replaceWith(inp);typing=inp;inp.focus({preventScroll:true});inp.select();
 function finish(cancel){
  if(typing!==inp)return;
  let raw=inp.value.trim(),v=d.type==='number'?Number(raw):raw;
  if(!cancel&&raw&&(!inp.checkValidity()||!validToken({type:d.type,value:v}))){
   toast('Enter a value between '+inp.min+' and '+inp.max+'.');if(document.activeElement===inp)return;cancel=true
  }
  typing=null;inp.replaceWith(el);
  if(!cancel&&raw&&(v!==d.value||d.empty))commit(()=>putInput(d,v),()=>refreshInput(el,d))
 }
 inp.onkeydown=e=>{e.stopPropagation();if(e.key==='Enter'||e.key==='Escape'){e.preventDefault();finish(e.key==='Escape');if(!typing)el.focus({preventScroll:true})}};
 inp.onblur=()=>finish(false)
}
function clickChip(el){
 let d=locationOf(el);
 if(d.source==='bank'){
  hideMobile();
  let slots=all('.chip[data-key],.starterName[data-key]',world.children[focus]||world).map(locationOf).filter(x=>fits(d,x));
  let dest=slots.find(x=>x.empty&&x.type===d.type)||slots.find(x=>x.type===d.type)||slots.find(x=>x.empty);
  if(dest){commit(()=>putInput(dest,d.value));if(dest.key==='test')revealStack(dest.i);return}
  let x=(openWidth()*.5-px)/scale-55,y=(stage.clientHeight*.22-py)/scale;
  let stack=world.children[focus];if(stack)y=stack.offsetTop-48;
  if(py+y*scale<62)y=(110-py)/scale;
  commit(()=>loose.push({type:d.type,value:d.value,...boardLimits.hold({x,y},{w:160,h:35})}));toast('Drag this piece into a matching input.');return
 }
 if(el.hasAttribute('data-names')){nameList.open(el);return}
 fieldEdit(el,d)
}
function looseHTML(){
 return loose.map((t,i)=>chip(t.type,t.value,'data-free="'+i+'" style="left:'+t.x+'px;top:'+t.y+'px"')).join('')
}
function cleanCarry(){
 if(!carry)return;
 carry.ghost?.remove();carry.el.classList.remove('lifting');
 all('.compatible,.hoverSlot',world).forEach(el=>el.classList.remove('compatible','hoverSlot'));
 $('bin').classList.remove('show','hot');carry=null
}
function startCarry(e,el){
 if(carry||drag)return;
 let from=locationOf(el);if(from.type==='condition'&&['Weekdays','Weekends','Mon\u{2013}Fri','Sat\u{2013}Sun','Every day'].includes(from.value))from.type='days';
 if(from.empty)return;
 let r=el.getBoundingClientRect();
 carry={from,el,sx:e.clientX,sy:e.clientY,id:e.pointerId,ox:(e.clientX-r.left)/(from.source==='bank'?density:density*scale),oy:(e.clientY-r.top)/(from.source==='bank'?density:density*scale)};
}
function moveCarry(e){
 let d=carry;if(!d||e.pointerId!==d.id)return;
 let x=e.clientX,y=e.clientY;
 if(!d.ghost){
  if(Math.hypot(x-d.sx,y-d.sy)<5)return;
  closePop();
  if(d.from.source==='bank')hideMobile();else{$('bin').classList.add('show');d.el.classList.add('lifting')}
  let ghost=d.el.cloneNode(true);ghost.className='chip tokenGhost '+(isHex(d.from.type)?'hex':'round');ghost.removeAttribute('style');document.body.append(ghost);d.ghost=ghost;
  d.targets=all('.chip[data-key],.starterName[data-key]',world).filter(el=>fits(d.from,locationOf(el)));d.targets.forEach(el=>el.classList.add('compatible'))
 }
 d.ghost.style.transform='translate('+(x-d.ox*density*scale)+'px,'+(y-d.oy*density*scale)+'px) scale('+(scale*density)+')';
 d.dest?.classList.remove('hoverSlot');
 let el=document.elementFromPoint(x,y);
 d.bin=!!el?.closest('#bin');$('bin').classList.toggle('hot',d.bin);
 d.dest=d.targets.find(item=>{let r=item.getBoundingClientRect();return x>=r.left-5&&x<=r.right+5&&y>=r.top-6&&y<=r.bottom+6});
 d.bad=!d.dest&&el?.closest('.piece,.chip,.end,.opening,.innerGap');
 if(d.dest)d.dest.classList.add('hoverSlot')
}
function endCarry(e){
 let d=carry;if(!d||e.pointerId!==d.id)return;
 if(!d.ghost){cleanCarry();return}
 moveCarry(e);cleanCarry();preventClick=true;setTimeout(()=>preventClick=false,0);
 if(d.bin){commit(()=>unplug(d.from));return}
 if(d.dest===d.el)return;
 let r=stage.getBoundingClientRect();
 if(e.clientX<r.left||e.clientX>r.right||e.clientY<r.top||e.clientY>r.bottom)return;
 if(d.bad){toast('Drop onto a highlighted input or an open area of the canvas.');return}
 let dest=d.dest?locationOf(d.dest):null;
 if(!dest&&document.elementFromPoint(e.clientX,e.clientY)?.closest('.toolbar,.menu,#minimap,#ruleDetails'))return;
 commit(()=>{
  unplug(d.from);
  if(dest)putInput(dest,d.from.value);
  else loose.push({type:d.from.type,value:d.from.value,...boardLimits.hold({x:((e.clientX-r.left)/density-px)/scale-d.ox,y:((e.clientY-r.top)/density-py)/scale-d.oy},{w:160,h:35})})
 })
 if(dest?.key==='test')revealStack(dest.i)
}
document.addEventListener('pointermove',moveCarry);
document.addEventListener('pointerup',endCarry);
document.addEventListener('pointercancel',cleanCarry);
window.addEventListener('blur',cleanCarry);
