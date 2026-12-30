function pieceClick(e,p){
 if(p.classList.contains('missing'))return;
 let i=+p.closest('.stack').dataset.idx;
 focus=i;if(idOf(stacks[i]))selectRule(i);
 if(e.target.closest('.more'))pop(e.target.closest('button'),[
  ['Pencil','Rename rule',()=>renameRule(i)],...(detailPanel.hidden?[['PanelRight','Rule details',()=>detailsLayout(true)]]:[]),['Copy','Duplicate',()=>duplicatePage(active)]
 ])
}
let preventClick=false;
document.addEventListener('click',e=>{if(preventClick){e.preventDefault();e.stopImmediatePropagation();preventClick=false}},true);
document.addEventListener('pointerdown',e=>{
if(!catalog.hidden)return;
if(!menu.contains(e.target)&&activeMenu&&!activeMenu.contains(e.target))closePop();
if(!e.target.closest('#dock,dialog,[data-action=settings]')&&tool)showTool('');
if(e.button!==0||dialog.open||e.target.closest('.choice,.literal,.passwordPreview,.linkChoice'))return;
let token=e.target.closest('.chip');if(token){startCarry(e,token);return}
let part=e.target.closest('.part'),p=e.target.closest('.piece');if(!part&&!p&&e.target!==stage&&!e.target.matches('.opening,.innerGap'))return;
if(e.target.closest('.toggle,.more,.missing,.deviceAction'))return;
let i=p?+p.closest('.stack').dataset.idx:-1,j=p?+p.dataset.row:-1;
let source=part||p||stage,r=source.getBoundingClientRect();
let [items,rest]=p?splitAt(stacks[i].a,j):[part?(part.dataset.start?trayStarter(part):[make(part.dataset.type)]):[],[]];
drag={source,i,j,items,rest,part,p,sx:e.clientX,sy:e.clientY,ox:part?65*density*scale:e.clientX-r.left,oy:part?25*density*scale:e.clientY-r.top,px,py,go:false,id:e.pointerId};
});
function dragMove(e){
 const d=drag;
 if(!d||e.pointerId!==d.id)return;
 const x=e.clientX,y=e.clientY,dx=x-d.sx,dy=y-d.sy;
 if(!d.go&&Math.hypot(dx,dy)<5)return;
 if(!d.go){
  d.go=true;
  if(d.items.length){
   $('toast').hidden=true;
   if(d.part)hideMobile();
   d.ghost=renderStack({a:d.items,x:0,y:0},-1);
   d.ghost.classList.add('dragging');
   document.body.append(d.ghost);drawShapes(d.ghost);
   if(tiny())d.size={w:d.ghost.offsetWidth,h:d.ghost.offsetHeight};
   if(d.p){
    d.dim=isRule(d.items)?d.p.closest('.stack'):d.p;
    d.dim.classList.add('dim');$('bin').classList.add('show')
   }
   const k=kind(d.items[0]);
   for(const n of all('.stack',world)){
    const i=+n.dataset.idx;
    if(i===d.i)continue;
    const a=stacks[i].a;
    if(!d.part?.dataset.start&&!planDrop(a,d.items,!!d.part).reason){
     const at=destination(n,k);
     at?.classList.add('possible')
    }
   }
  }else stage.classList.add('panning')
 }
 if(!d.items.length){px=d.px+dx/density;py=d.py+dy/density;view();return}
 d.ghost.style.transform='translate('+(x-d.ox)+'px,'+(y-d.oy)+'px) scale('+(scale*density)+')';
 if(d.i>=0&&isRule(d.items)){
  d.shiftX=dx/(density*scale);d.shiftY=dy/(density*scale);drawLinks()
 }
 all('.hit',world).forEach(v=>v.classList.remove('hit'));
 const under=document.elementFromPoint(x,y);
 d.remove=!!under?.closest('#bin')&&d.i>=0;
 $('bin').classList.toggle('hot',d.remove);
 d.to=null;d.startDest=null;d.bad='';d.noop=false;
 let dest=under?.closest('.stack');
 if(!dest&&under===stage&&(!isRule(d.items)||d.part)){
  dest=all('.stack',world).find(n=>{if(+n.dataset.idx===d.i)return false;let r=n.getBoundingClientRect();return x>r.left-12&&x<r.right+12&&y>=r.top-16&&y<=r.bottom+20})
 }
 if(!dest)return;
 const index=+dest.dataset.idx,target=stacks[index].a;
 if(index===d.i){
  if(!isRule(d.items)&&d.rest.length)d.noop=true;
  return
 }
 if(d.part?.dataset.start){d.bad='Drop the rule onto an empty area.';return}
 if(isRule(d.items))return;
 const plan=planDrop(target,d.items,!!d.part);
 if(plan.reason){d.bad=plan.reason;return}
 const k=kind(d.items[0]);
 const at=destination(dest,k);
 const pointed=under?.closest('.opening')?.dataset.bay;
 if(pointed&&pointed!==bayFor(k)){
  const name=startLabels[bayFor(k)]||'the matching opening';
  d.bad='Drop this part into '+name+'.';return
 }
 at?.classList.add('hit');
 d.to={index,plan}
}
document.addEventListener('pointermove',dragMove);
function cleanup(){
 const d=drag;drag=null;d?.ghost?.remove();d?.dim?.classList.remove('dim');
 if(d?.go&&isRule(d.items)&&d.i>=0)drawLinks();
 all('.possible,.hit',world).forEach(v=>v.classList.remove('hit','possible'));
 $('bin').classList.remove('show','hot');stage.classList.remove('panning')
}
document.addEventListener('pointercancel',cleanup);
window.addEventListener('blur',cleanup);
document.addEventListener('pointerup',e=>{
 const d=drag;if(!d||d.id!==e.pointerId)return;
 if(d.go)dragMove(e);
 cleanup();if(!d.go)return;
 preventClick=true;setTimeout(()=>preventClick=false,0);
 if(!d.items.length){save();return}
 if(d.remove){remove(d.i,d.j);return}
 const r=stage.getBoundingClientRect();
 if(e.clientX<r.left||e.clientX>r.right||e.clientY<r.top||e.clientY>r.bottom||d.noop)return;
 if(document.elementFromPoint(e.clientX,e.clientY)?.closest('#dock,.zoom,.toolbar,.menu'))return;

 if(d.bad){toast(d.bad);return}
 if(d.to){applyDrop(stacks[d.to.index],d.to.plan,stacks[d.i],d.rest);return}
 const pos={x:Math.round(((e.clientX-r.left-d.ox)/density-px)/scale),y:Math.round(((e.clientY-r.top-d.oy)/density-py)/scale)};
 if(d.part&&isRule(d.items)){openRule(d.items,pos);return}
 // On a narrow canvas, keep a newly detached piece in reach of the next touch.
 if(d.size&&!isRule(d.items)){
  const right=stage.clientWidth-10, bottom=Math.min(r.bottom,$('dock').getBoundingClientRect().top)-r.top-10;
  const clamp=(v,lo,hi)=>Math.round(Math.max(lo,Math.min(v,hi)));
  pos.x=clamp(pos.x,(10-px)/scale,(right-px)/scale-d.size.w);
  pos.y=clamp(pos.y,(50-py)/scale,(bottom-py)/scale-d.size.h)
 }
 commit(()=>{
  if(d.i>=0){
   if(!d.rest.length){
    if(isRule(d.items)){
     const el=world.children[d.i];Object.assign(pos,clearSpot(pos,d.i,el.offsetWidth,el.offsetHeight))
    }
    Object.assign(stacks[d.i],pos);focus=d.i;return
   }
   stacks[d.i].a=d.rest
  }
  stacks.push({...pos,a:d.items});focus=stacks.length-1
 })
 if(isRule(d.items))revealStack(d.i)
})
// Prevent a drag from becoming a browser fling that swallows the next tap.
document.addEventListener('touchmove',e=>{
 if((drag?.go||carry?.ghost)&&e.cancelable)e.preventDefault()
},{passive:false})

stage.addEventListener('wheel',e=>{e.preventDefault();if(e.ctrlKey||e.metaKey)zoom(scale*Math.exp(-e.deltaY*.008),(e.clientX-stage.getBoundingClientRect().left)/density,(e.clientY-stage.getBoundingClientRect().top)/density);else{px-=e.deltaX/density;py-=e.deltaY/density;view();save()}},{passive:false});
