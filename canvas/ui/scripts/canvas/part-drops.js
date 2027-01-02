function resetSearch(){$('search').value='';library();$('library').scrollTop=0}
function setSide(open){let w=stage.clientWidth;document.body.classList.toggle('closed',!open);px+=(stage.clientWidth-w)/2;library();view();save()}
function hideMobile(){if(tiny())document.body.classList.add('closed')}
function addStack(a,loc){if(isRule(a))return openRule(a);let x=loc?.x??(stacks.length?Math.max(...stacks.map(o=>o.x))+W+80:0),y=loc?.y??0;if(!loc&&!boardLimits.fits({x,y}))({x,y}=boardLimits.nearestRoom({x,y})||{x,y});commit(()=>{focus=stacks.length;stacks.push({x,y,a})});if(!loc)center(focus)}
function merge(a,items){let out=a.slice(),b=items[0];if(!out.length||!b||isRule(items))return null;for(let n of items){let k=kind(n);if(k==='guard'&&out.some(x=>kind(x)==='guard'))return null;if(k==='pass'&&n.type==='leko_no_pass')out=out.filter(v=>!sub(v));let j=isPass(n)?-1:k==='penalty'?out.findIndex(x=>immediate(n)?immediate(x):n.type!=='leko_activate'&&x.type===n.type):out.findIndex(x=>kind(x)===k);if(j!==-1)out[j]=n;else out.push(n)}out.sort((a,b)=>order.indexOf(kind(a))-order.indexOf(kind(b)));return valid(out)?out:null}
// A part has one place in a stack. Plan the whole change before mutating either
// stack so that a rejected drop leaves the original intact and Undo is atomic.
function planDrop(a,items,fromTray=false){
 const reject=reason=>({reason});
 if(!a.length||!items.length||isRule(items))return reject('Drop this starter on a rule or an empty area.');
 const first=items[0],k=kind(first),old=a.find(x=>kind(x)===k);
 if(isRule(a)&&!modRules(a)&&items.some(b=>kind(b)==='modification'))return reject('Drop this part into a Mod rule.');
 if(modRules(a)&&items.some(b=>['target','penalty','usage','guard'].includes(kind(b))))return reject('This part belongs in a Target rule.');
 if(items.filter(b=>kind(b)==='modification').length>1)return reject('Use one mod per rule.');
 if(fromTray&&!isPass(first)&&first.type!=='leko_activate'&&a.some(x=>x.type===first.type))return {unchanged:true};
 if(k==='penalty'&&first.type==='leko_activate'&&a.some(x=>x.type===first.type&&!x.fields.RULE)&&fromTray)return reject('Choose a rule for the first activation penalty.');
 const incomingTarget=items.find(b=>kind(b)==='target');
 const target=incomingTarget||a.find(b=>kind(b)==='target');
 const whole=target?.type==='leko_device';
 const app=target?.type.endsWith('_apps');
 const incompatible=b=>whole&&(kind(b)==='penalty'&&!onDevice(b)||['usage','pass'].includes(kind(b))||sub(b))
   ||target&&!app&&b.type==='leko_minimize';
 if(items.some(incompatible)){
  if(whole&&items.some(x=>kind(x)==='pass'||sub(x)))return reject('Whole device doesn’t support passes.');
  if(whole&&items.some(x=>kind(x)==='usage'))return reject('Usage limits apply to apps and websites.');
  return reject(whole?'Whole device works with Lock screen, Log out, Restart or Shut down.':'Force minimize works with apps only.')
 }
 if(items.some(x=>spec(x).group==='legacy'))return reject('Choose a current part from the sidebar.');
 const park=[],keep=[];
 for(const b of a){
  if(isPass(first)&&sub(b))continue;
  if(incomingTarget&&incompatible(b))park.push(b);
  else keep.push(b)
 }
 const out=merge(keep,items);
 if(!out)return reject('This part doesn’t fit here. Drop it on the open canvas to keep it separate.');
 if(out.filter(isPass).length>3&&out.filter(isPass).length>a.filter(isPass).length)return reject('A rule can have up to three alternative passes.');
 if(out.filter(v=>kind(v)==='penalty').length>3&&out.filter(v=>kind(v)==='penalty').length>a.filter(v=>kind(v)==='penalty').length)return reject('A rule can have up to three penalties.');
 return {out:upgrade(out),park}
}
function putAside(base,items){
 const compact=stage.clientWidth<820;
 const parts=[];
 for(const b of items){
  if(sub(b)&&parts.at(-1)?.[0].type==='leko_earn')parts.at(-1).push(b);
  else parts.push([b])
 }
 const occupied=stacks.map((s,i)=>({x:s.x,y:s.y,w:world.children[i]?.offsetWidth||390,h:world.children[i]?.offsetHeight||320}));
 for(const t of loose)occupied.push({x:t.x,y:t.y,w:160,h:35});
 const {x}=boardLimits.hold({x:base.x+(compact?0:459),y:base.y},{w:405,h:97});
 let y=base.y+(compact?Math.max(380,base.a.length*50+90):18);
 for(const a of parts){
  const h=52*a.length+45;
  for(let n of occupied.sort((p,q)=>p.y-q.y)){
   if(x+405>n.x && x<n.x+n.w+20 && y+h>n.y && y<n.y+n.h+15)y=n.y+n.h+26
  }
  stacks.push({x,y,a});y+=h
 }
}
function applyDrop(dest,plan,src=null,rest=[]){
 if(plan.unchanged)return;
 if(plan.reason){toast(plan.reason);return}
 commit(()=>{
  if(src&&src!==dest){
   if(rest.length)src.a=rest;
   else stacks.splice(stacks.indexOf(src),1)
  }
  dest.a=plan.out;focus=stacks.indexOf(dest);
  if(plan.park.length)putAside(dest,plan.park)
 });
 if(plan.park.length){
  center();
  toast('Incompatible parts were moved onto the canvas.')
 }else{
  revealStack(focus)
 }
}
// Keyboard activation is the non-pointer equivalent of dragging onto the active rule.
function keyDrop(part){
 const i=active,b=make(part.dataset.type);
 if(part.dataset.start)return openRule(trayStarter(part));
 if(i<0){addStack([b]);return}
 applyDrop(stacks[i],planDrop(stacks[i].a,[b],true))
}

$('search').oninput=()=>{library();$('library').scrollTop=0};
function clickLibrary(e){
 const g=e.target.closest('[data-group]');if(!g)return;
 const k=g.dataset.group,open=g.getAttribute('aria-expanded')==='true';
 if($('search').value.trim()){$('search').value='';groupsOpen.add(k)}
 else if(open)groupsOpen.delete(k);else groupsOpen.add(k);
 library();
 const btn=$('library').querySelector('[data-group="'+k+'"]');
 if(!btn)return;
 if(!e.detail)btn.focus({preventScroll:true});
 if(!open){
 const group=btn.closest('section'),list=$('library');
 const extra=group.getBoundingClientRect().bottom-list.getBoundingClientRect().bottom;
 if(extra>0)list.scrollTop+=Math.min(extra/density+6,group.offsetTop-list.offsetTop-list.scrollTop)
 }
}
$('library').onclick=clickLibrary;
function dialogBox(title,body,submit,cta='Done',extra=''){dialog.innerHTML='<form><header><h2>'+E(title)+'</h2><button type="button" class="ic cancel" title="Close">'+ico('X',18)+'</button></header><div class="body">'+body+(submit?'<div class="buttons">'+extra+'<button type="button" class="cancel">Cancel</button><button class="primary" type="submit">'+cta+'</button></div>':'')+'</div></form>';all('.cancel',dialog).forEach(x=>x.onclick=()=>dialog.close());dialog.querySelector('form').onsubmit=e=>{e.preventDefault();if(submit&&submit(new FormData(e.target))!==false)dialog.close()};if(!dialog.open)dialog.showModal();let f=dialog.querySelector('input');if(f){f.focus();f.select()}}
dialog.onclick=e=>{if(e.target===dialog&&e.clientX>0){let r=dialog.getBoundingClientRect();if(e.clientX<r.left||e.clientX>r.right||e.clientY<r.top||e.clientY>r.bottom)dialog.close()}};
function renameRule(i){
 const h=stacks[i].a[0];
 dialogBox('Rename rule','<label>Rule name<input name="name" required maxlength="100" value="'+E(h.fields.NAME)+'"></label>',data=>{
  const name=data.get('name').trim();if(!name)return false;
  commit(()=>h.fields.NAME=freshName(name,i))
 },'Rename')
}
function splitAt(a,j){let b=a[j],len=1;if(kind(b)==='rule')len=a.length;if(b.type==='leko_earn')while(a[j+len]&&sub(a[j+len]))len++;return [a.slice(j,j+len),a.slice(0,j).concat(a.slice(j+len))]}
function remove(i,j){if(j===0&&isRule(stacks[i].a))return deletePage(i);commit(()=>{let o=stacks[i],rest=splitAt(o.a,j)[1];if(rest.length&&valid(rest))o.a=rest;else if(rest.length){let m=rest[1]?.type==='leko_if'?2:1;o.a=rest.slice(0,m);stacks.push({x:o.x+40,y:o.y+180,a:rest.slice(m)})}else stacks.splice(i,1);focus=Math.max(0,Math.min(i,stacks.length-1))})}
function pop(anchor,items){if(!menu.hidden&&activeMenu===anchor){closePop();return}closePop();activeMenu=anchor;if(anchor.hasAttribute('aria-expanded'))anchor.setAttribute('aria-expanded','true');menu.setAttribute('role','menu');menu.hidden=false;menu.innerHTML=items.map((it,i)=>typeof it==='string'?'<div class="menuHeading" role="presentation">'+E(it)+'</div>':it?'<button role="menuitem" class="mrow '+(it[3]||'')+'" data-n="'+i+'" '+(it[4]?'disabled':'')+'>'+ico(it[0],16)+E(it[1])+'</button>':'<hr>').join('');let r=anchor.getBoundingClientRect(),edge=document.getElementById('frame').getBoundingClientRect().right;menu.style.left=Math.max(8,Math.min(edge-menu.offsetWidth-12,r.left))+'px';menu.onkeydown=e=>{
 if(!['ArrowDown','ArrowUp','Home','End'].includes(e.key))return;
 const a=all('button:enabled',menu),n=a.indexOf(document.activeElement);
 e.preventDefault();a[e.key==='Home'?0:e.key==='End'?a.length-1:(n+(e.key==='ArrowDown'?1:a.length-1))%a.length]?.focus()
};menu.scrollTop=0;menu.style.top=Math.max(8,Math.min(innerHeight-menu.offsetHeight-8,r.bottom+6))+'px';if(anchor.matches(':focus-visible'))menu.querySelector('button:enabled')?.focus({preventScroll:true});menu.onclick=e=>{let b=e.target.closest('[data-n]');if(b){closePop();items[b.dataset.n][2]()}}}
