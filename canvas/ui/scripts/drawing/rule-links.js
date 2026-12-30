// Linked observes its source. Activate sends a timed event to its destination.
function links(items=stacks){
 const ids=new Map(items.filter(idOf).map(o=>[idOf(o),o])),result=[];
 for(const o of ids.values())for(const b of o.a){
  if(!referral(b))continue;
  const other=ids.get(b.fields.RULE);if(!other)continue;
  const follows=b.type==='leko_linked';
  result.push({from:follows?other:o,to:follows?o:other,b,follows})
 }
 return result
}
function hasCycle(items){
 const next=new Map(),degree=new Map();
 for(const o of items)if(idOf(o)){next.set(o,[]);degree.set(o,0)}
 for(const {from,to} of links(items)){next.get(from).push(to);degree.set(to,degree.get(to)+1)}
 const queue=Array.from(degree.keys()).filter(o=>!degree.get(o));
 for(const o of queue)for(const n of next.get(o)){degree.set(n,degree.get(n)-1);if(!degree.get(n))queue.push(n)}
 return queue.length!==next.size
}
function duplicateLinks(items){
 const seen=new Set();
 for(const edge of links(items)){
  const pair=JSON.stringify([idOf(edge.from),idOf(edge.to),edge.follows]);
  if(seen.has(pair))return true;seen.add(pair)
 }
 return false
}
function linkPicker(button){
 const i=+button.closest('.stack').dataset.idx,j=+button.closest('.piece').dataset.row;
 const o=stacks[i],b=o.a[j],f=b.fields,original=f.RULE,follow=b.type==='leko_linked';
 const items=[];
 const targets=rules().filter(s=>s!==o).sort((s,t)=>Number(modeOf(t.a)==='triggered')-Number(modeOf(s.a)==='triggered'));
 for(const s of targets){
  const id=idOf(s);
  f.RULE=id;const loop=hasCycle(stacks),duplicate=duplicateLinks(stacks);f.RULE=original;
  items.push([id===original?'Check':modRules(s.a)?'SlidersHorizontal':follow?'LinkRule':'ArrowRight',nameOf(s.a)+(loop?' · Loop':duplicate?' · Already linked':''),()=>{
   commit(()=>{f.RULE=id;s.hidden=false;focus=i});
   if(!tiny()&&rules().length<=3)center()
  },'',loop||duplicate])
 }
 if(items.length)items.push(null);
 items.push(['Plus',follow?'New source target rule':'New triggered target rule',()=>{
  const loc=positionForNew(),a=starterParts();
  a.push(make(follow?'leko_manual':'leko_triggered'));
  commit(()=>{f.RULE=insertRule(a,loc)});
  groupsOpen.add('target');library();
  if(tiny()||rules().length>3)center(active);else center()
 }]);
 items.push(['SlidersHorizontal',follow?'New source mod rule':'New triggered mod rule',()=>{
  const loc=positionForNew(),a=starterParts(undefined,true);
  a.push(make(follow?'leko_manual':'leko_triggered'));
  commit(()=>{f.RULE=insertRule(a,loc)});
  groupsOpen.add('modifications');library();
  if(tiny()||rules().length>3)center(active);else center()
 }]);
 if(original)items.push(['UnlinkRule','Disconnect',()=>commit(()=>{f.RULE='';focus=i})]);
 pop(button,items)
}
function linkChoice(b){
 const ref=findRule(b.fields.RULE),name=ref?nameOf(ref.a):'Choose rule';
 return '<button class="linkChoice" aria-label="Choose rule · '+E(name)+'" aria-haspopup="menu" title="'+E(name)+'"><span>'+E(name)+'</span>'+ico('ChevronDown',12)+'</button>'
}
function connectionBody(b){
 const f=b.fields,d=spec(b),icon=ico(glyph(b.type,kind(b)),16);
 if(kind(b)==='activation'){
  const phrase=b.type==='leko_linked'
   ?'While '+linkChoice(b)+' is <button type="button" class="choice" data-choice="STATE" aria-haspopup="menu" title="Source rule state" aria-label="Source rule is '+f.STATE.toLowerCase()+'">'+f.STATE.toLowerCase()+ico('ChevronDown',12)+'</button>'
   :'<span class="label">'+d.label+'</span>';
  return '<div class="ruleWords">'+icon+phrase+'</div>'
 }
 const prefix=b.type==='leko_activate'?'Activate '+linkChoice(b)+' for':b.type==='leko_extend'?'Extend by':'Disable passes for';
 const val=chip('number',f.DELAY,'data-key="DELAY"',b.holes?.includes('DELAY'));
 const unit='<button class="choice" data-choice="UNIT" title="Duration unit">'+(unitShort[f.UNIT])+ico('ChevronDown',12)+'</button>';
 return '<div class="ruleWords">'+icon+prefix+' '+val+unit+'</div>'
}
function drawLinks(){
 world.querySelector('.wires')?.remove();
 const parts=[];
 const at=(o,b)=>{
  const root=world.children[stacks.indexOf(o)];
  if(!root||o.hidden)return null;
  const el=root.querySelector('[data-row="'+Math.max(0,o.a.indexOf(b))+'"]');
  if(!el)return null;
  let x=0,y=0;
  for(let n=el;n&&n!==world;n=n.offsetParent){x+=n.offsetLeft;y+=n.offsetTop}
  const moving=drag?.go&&stacks[drag.i]===o&&isRule(drag.items);
  const dx=moving?drag.shiftX||0:0,dy=moving?drag.shiftY||0:0;
  return {left:o.x+dx,right:x+el.offsetWidth+dx,y:y+el.offsetHeight/2+(b===o.a[0]?5:0)+dy}
 };
 for(const {from,to,b,follows} of links()){
  const left=at(from,follows?activation(from.a):b),right=at(to,activation(to.a));if(!left||!right)continue;
  const forward=left.left<=right.left,dir=forward?1:-1;
  let x=forward?left.right:left.left,y=left.y,u=forward?right.left:right.right,v=right.y;
  let gap=Math.max(36,Math.abs(u-x)*.52);
  let path='M'+x+' '+y+' C'+(x+dir*gap)+' '+y+' '+(u-dir*gap)+' '+v+' '+u+' '+v;
  if(Math.abs(right.left-left.left)<100){
   x=left.right;u=right.right;
   const outer=Math.max(x,u)+74;
   path='M'+x+' '+y+' C'+outer+' '+y+' '+outer+' '+v+' '+u+' '+v
  }
  // Route long connections over any intervening rule instead of across its fields.
  const block=stacks.filter((o,i)=>o!==from&&o!==to&&!o.hidden&&idOf(o)&&o.x>Math.min(x,u)+24&&o.x+world.children[i].offsetWidth<Math.max(x,u)-22&&o.y<Math.max(y,v)&&o.y+world.children[i].offsetHeight>Math.min(y,v));
  if(block.length&&Math.abs(u-x)>350){
   const top=Math.min(...block.map(s=>s.y),from.y,to.y)-28,a=x+dir*36,c=u-dir*36;
   path='M'+x+' '+y+' Q'+a+' '+y+' '+a+' '+(y-30)+' V'+(top+22)+' Q'+a+' '+top+' '+(a+dir*22)+' '+top+' H'+(c-dir*22)+' Q'+c+' '+top+' '+c+' '+(top+22)+' V'+(v-30)+' Q'+c+' '+v+' '+u+' '+v
  }
  const arrow=Math.abs(right.left-left.left)<100?-1:dir;
  parts.push('<g data-from="'+stacks.indexOf(from)+'" data-to="'+stacks.indexOf(to)+'" class="wire '+(follows?'follow':'trigger')+'"><path class="under" d="'+path+'"/><path class="strand" d="'+path+'"/><circle cx="'+x+'" cy="'+y+'" r="4"/><path class="arrowhead" d="M'+u+' '+v+' l'+(-10*arrow)+' -5 v10 Z"/></g>')
 }
 if(parts.length)world.insertAdjacentHTML('beforeend','<svg class="wires" aria-hidden="true" width="1" height="1">'+parts.join('')+'</svg>');
 highlightLinks()
}
function highlightLinks(){
 const near=new Set();
 for(const edge of all('.wire',world)){
  const a=+edge.dataset.from,b=+edge.dataset.to,lit=a===active||b===active;
  edge.classList.toggle('lit',lit);
  if(lit){near.add(a);near.add(b)}
 }
 for(const n of all('.contains',world)){
  const i=+n.dataset.idx;n.classList.toggle('selectedRule',i===active);
  n.classList.toggle('neighbor',i!==active&&near.has(i))
 }
}
