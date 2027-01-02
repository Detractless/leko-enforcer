// Goes through every page at this window size. No word may be cut off, no button may be covered or out
// of reach, and the keyboard has to get to all of them.
const size=innerWidth+' x '+innerHeight,ok=(right,text)=>expect('fits',right,text+' ('+size+')');
const named=e=>'"'+(e.getAttribute('aria-label')||e.title||e.textContent.trim().slice(0,40)||e.placeholder||e.id||e.className)+'"';
const inner=e=>{for(let up=e.parentElement;up;up=up.parentElement){const {overflowY}=getComputedStyle(up);if(/auto|scroll/.test(overflowY)&&up.scrollHeight>up.clientHeight+1)return up}return null};
// The page must be able to bring the button into view, and nothing may lie on top of it.
function reach(button,where){
 inner(button)?.scrollTo({top:0});
 button.scrollIntoView({block:'center',inline:'nearest'});
 const r=button.getBoundingClientRect(),x=r.left+r.width/2,y=r.top+r.height/2;
 const inside=r.left>=-1&&r.top>=-1&&r.right<=innerWidth+1&&r.bottom<=innerHeight+1;
 ok(inside,where+': '+named(button)+' is outside the window.');
 if(!inside)return;
 const hit=document.elementFromPoint(x,y);
 ok(hit&&(button.contains(hit)||hit.contains(button)&&hit.closest('label')),where+': '+named(button)+' is covered by '+(hit?named(hit):'nothing')+'.')
}
function cut(where,root){
 for(const e of root.querySelectorAll('h1,h2,h3,p,strong,button,summary,label,span,b,li,a')){
  if(!seen(e)||!e.textContent.trim()||e.closest('[aria-hidden=true],#world,#mapBoard'))continue;
  const look=getComputedStyle(e);
  // Words that are shortened on purpose end in dots and keep the full text as a title.
  const shortened=look.textOverflow==='ellipsis'&&(e.title||e.closest('[title]'));
  if(look.overflowX!=='visible'&&look.display!=='inline'&&!shortened)ok(e.scrollWidth<=e.clientWidth+1,where+': '+named(e)+' is cut off.');
  const r=e.getBoundingClientRect();
  if(r.width)ok(r.left>=-1&&r.right<=innerWidth+1,where+': '+named(e)+' runs out of the window.')
 }
 for(const input of root.querySelectorAll('input[placeholder]'))if(seen(input)){
  const pen=Object.assign(document.createElement('canvas').getContext('2d'),{font:getComputedStyle(input).font});
  ok(input.clientWidth+1>=pen.measureText(input.placeholder).width,where+': the hint '+named(input)+' is cut off.')
 }
}
async function look(where,root){
 cut(where,root);
 for(const button of root.querySelectorAll('button,summary,input:not([hidden])')){
  if(!seen(button)||button.disabled||button.closest('#world,[inert]'))continue;
  reach(button,where);
  button.focus({preventScroll:true});
  // Two kinds of button only answer a drag or a point, and their neighbour does the same by keyboard.
  ok(document.activeElement===button||button.tabIndex<0,where+': '+named(button)+' can not be reached with the keyboard.')
 }
}
await pause(500);await settle();
// On a small window the parts list is a drawer over the canvas.
const drawer=async open=>{if(tiny()&&document.body.classList.contains('closed')===open){setSide(open);await settle()}};
for(const [name,id] of Object.entries(PAGES)){
 await drawer(true);await go(name);
 if(name==='canvasNav'){
  await drawer(false);detailsLayout(false);await settle();
  await look('Canvas',document.querySelector('#frame main'));
  if(el('ruleDetails').hidden){selectRule(stacks.findIndex(idOf));el('detailsButton').click();await settle()}
  await look('Rule Details',el('ruleDetails'));
  detailsLayout(false);await settle();
  await drawer(true);await look('Parts',document.querySelector('#frame aside'));await drawer(false)
 }else await look(name,el(id))
}
await go('communityNav');
el('communityList').querySelector('[data-view-pack]').click();await settle();
await look('A pack',el('packPage'));
await go('helpNav');
el('helpBody').querySelector('summary').click();await settle();
await look('An answer',el('helpBody'));
await go('homeNav');
el('homeView').querySelector('[data-kind-of-note]').click();await settle();
await look('The note form',el('modal'));el('modal').close();
ok(document.documentElement.scrollWidth<=innerWidth&&document.documentElement.scrollHeight<=innerHeight,'The whole page scrolls.')
