// A miniature of the whole canvas: every rule is a scaled copy of its real blocks, with the links
// between rules and the part in view. Click a rule to jump to it, or click or drag elsewhere to move.
const minimap=(()=>{
 const box=$('minimap'),board=$('mapBoard'),spots=$('mapRules'),wires=$('mapWires'),lens=$('mapView');
 const calm=matchMedia('(prefers-reduced-motion:reduce)');
 const EDGE=10,SLACK=7,GLIDE=340;
 let shapes=[],fit=null,pull=null,glide=0,drawn='';

 const inView=()=>({x:-px/scale,y:-py/scale,w:openWidth()/scale,h:stage.clientHeight/scale});
 function measure(){
  return all('.stack,[data-free]',world).filter(el=>!el.hidden).map(el=>{
   const index=el.dataset.idx==null?-1:+el.dataset.idx,o=stacks[index],id=idOf(o);
   const note=el.querySelector(':scope > .note');
   return {index,x:el.offsetLeft,y:el.offsetTop,w:el.offsetWidth,h:el.offsetHeight,below:note?14+note.offsetHeight:0,look:el.className+el.innerHTML,
    name:id?nameOf(o.a):'Loose part',type:id?(modRules(o.a)?'mod':'target'):'loose',
    picked:!!id&&index===active,el}
  })
 }
 // The same blocks, shapes, colors and words as on the canvas, only small and out of reach.
 function miniature(el){
  const copy=el.cloneNode(true);
  copy.inert=true;copy.style.left=copy.style.top='0';copy.classList.remove('dragging');
  for(const part of [copy,...copy.querySelectorAll('[title],[aria-label],.traced')]){part.removeAttribute('title');part.removeAttribute('aria-label');part.classList.remove('traced')}
  const frame=document.createElement('span');
  frame.className='mapMini';frame.setAttribute('aria-hidden','true');frame.append(copy);
  return frame
 }
 // Called after every change to the rules or the selection.
 function refresh(){
  shapes=measure();
  box.hidden=!shapes.length;
  const links=world.querySelector('.wires');
  const key=JSON.stringify([shapes.map(({el,...s})=>s),links?.innerHTML]);
  if(key!==drawn){
   drawn=key;
   const kept=document.activeElement?.closest('#mapRules')&&document.activeElement.dataset.jump;
   // One green dot in the whole map: the rule that is selected.
   const state=s=>' data-type="'+s.type+'"'+(s.picked?' aria-current="true"':'');
   spots.innerHTML=shapes.map(s=>s.type==='loose'?'<span class="mapRule" data-type="loose"></span>':
    '<button type="button" class="mapRule" data-jump="'+s.index+'"'+state(s)+' title="'+E(s.name)+'" aria-label="Go to '+E(s.name)+'"></button>').join('');
   shapes.forEach((s,i)=>spots.children[i].prepend(miniature(s.el)));
   wires.replaceChildren(...(links?[links.cloneNode(true)]:[]));
   if(kept!=null)spots.querySelector('[data-jump="'+kept+'"]')?.focus({preventScroll:true})
  }
  place()
 }
 function bounds(list){
  const l=Math.min(...list.map(s=>s.x)),t=Math.min(...list.map(s=>s.y));
  return {l,t,w:Math.max(...list.map(s=>s.x+s.w))-l,h:Math.max(...list.map(s=>s.y+s.h+(s.below||0)))-t}
 }
 // The rules fill the map. It only reaches further when the middle of the view is beyond them.
 function frameAll(tall){
  const v=inView(),wide=board.clientWidth-2*EDGE,high=tall-2*EDGE;
  const area=bounds([...shapes,{x:v.x+v.w/2,y:v.y+v.h/2,w:0,h:0}]),z=Math.min(.42,wide/area.w,high/area.h);
  return {z,x:EDGE+(wide-area.w*z)/2-area.l*z,y:EDGE+(high-area.h*z)/2-area.t*z}
 }
 // As tall as the rules need at this width, within what the canvas can spare.
 function height(){
  const need=bounds(shapes),wide=board.clientWidth-2*EDGE,spare=stage.clientHeight-160;
  return Math.round(Math.max(84,Math.min(150,spare,need.h*Math.min(.42,wide/need.w)+2*EDGE)))
 }
 function put(el,s){
  el.style.left=fit.x+s.x*fit.z+'px';el.style.top=fit.y+s.y*fit.z+'px';
  el.style.width=Math.max(3,s.w*fit.z)+'px';el.style.height=Math.max(3,s.h*fit.z)+'px'
 }
 // Called on every pan and zoom. The map holds still while it is being dragged.
 function place(){
  if(box.hidden||!shapes.length)return;
  if(!pull?.moved){
   const tall=height();fit=frameAll(tall);
   board.style.height=tall+'px';board.style.setProperty('--mapScale',fit.z);
   wires.style.left=fit.x+'px';wires.style.top=fit.y+'px'
  }
  shapes.forEach((s,i)=>{if(spots.children[i])put(spots.children[i],s)});
  // The frame stays whole inside the map even when the view reaches past it.
  const v=inView(),in1=2,left=Math.max(in1,fit.x+v.x*fit.z),top=Math.max(in1,fit.y+v.y*fit.z);
  const right=Math.min(board.clientWidth-in1,fit.x+(v.x+v.w)*fit.z),low=Math.min(board.offsetHeight-in1,fit.y+(v.y+v.h)*fit.z);
  lens.style.cssText='left:'+left+'px;top:'+top+'px;width:'+Math.max(6,right-left)+'px;height:'+Math.max(6,low-top)+'px'
 }

 function stop(){cancelAnimationFrame(glide);glide=0}
 function glideTo(to){
  stop();
  if(calm.matches){({px,py,scale}=to);view();save();return}
  const from={px,py,scale},since=performance.now();
  const step=()=>{
   const t=Math.min(1,(performance.now()-since)/GLIDE),k=1-(1-t)**3;
   px=from.px+(to.px-from.px)*k;py=from.py+(to.py-from.py)*k;scale=from.scale+(to.scale-from.scale)*k;
   view();
   if(t<1)glide=requestAnimationFrame(step);else{glide=0;save()}
  };
  glide=requestAnimationFrame(step)
 }
 const centerOn=spot=>({px:openWidth()/2-spot.x*scale,py:stage.clientHeight/2-spot.y*scale,scale});
 function jump(index){selectRule(index);glideTo(fitView(index))}

 function spotOf(e){
  const r=board.getBoundingClientRect(),x=(e.clientX-r.left)/density,y=(e.clientY-r.top)/density;
  return {x:(x-fit.x)/fit.z,y:(y-fit.y)/fit.z}
 }
 // Rules can be tiny here, so a near miss still counts.
 function ruleAt(spot){
  const slack=SLACK/fit.z;
  const away=s=>Math.hypot(Math.max(s.x-spot.x,0,spot.x-s.x-s.w),Math.max(s.y-spot.y,0,spot.y-s.y-s.h));
  return shapes.filter(s=>s.type!=='loose'&&away(s)<=slack).sort((a,b)=>away(a)-away(b))[0]
 }
 board.addEventListener('pointerdown',e=>{
  if(e.button!==0||!e.isPrimary)return;
  stop();board.setPointerCapture(e.pointerId);
  const spot=spotOf(e),v=inView(),inside=spot.x>v.x&&spot.x<v.x+v.w&&spot.y>v.y&&spot.y<v.y+v.h;
  // Taking hold of the frame keeps the spot under the pointer; elsewhere it centers there.
  pull={id:e.pointerId,sx:e.clientX,sy:e.clientY,dx:inside?spot.x-v.x-v.w/2:0,dy:inside?spot.y-v.y-v.h/2:0,moved:false}
 });
 board.addEventListener('pointermove',e=>{
  if(pull?.id!==e.pointerId)return;
  if(!pull.moved&&Math.hypot(e.clientX-pull.sx,e.clientY-pull.sy)<4)return;
  pull.moved=true;board.classList.add('pulling');
  const spot=spotOf(e);
  ({px,py}=centerOn({x:spot.x-pull.dx,y:spot.y-pull.dy}));view()
 });
 function drop(e,cancelled){
  if(pull?.id!==e.pointerId)return;
  const {moved}=pull;pull=null;board.classList.remove('pulling');
  if(moved){place();save();return}
  if(cancelled)return;
  const spot=spotOf(e),rule=ruleAt(spot);
  if(rule)jump(rule.index);else glideTo(centerOn(spot))
 }
 board.addEventListener('pointerup',e=>drop(e,false));
 board.addEventListener('pointercancel',e=>drop(e,true));
 // The pointer is handled above, so a click here comes from the keyboard.
 box.addEventListener('click',e=>{
  const button=e.target.closest('[data-jump]');
  if(button&&e.detail===0)jump(+button.dataset.jump)
 });
 box.addEventListener('wheel',e=>{e.stopPropagation();e.preventDefault()},{passive:false});
 // Any move by hand takes over from a glide.
 for(const type of ['pointerdown','wheel'])document.querySelector('#frame main').addEventListener(type,stop,{capture:true,passive:true});

 // The space the map takes up, so rules can be placed beside or below it.
 const corner=()=>box.hidden?null:{left:box.offsetLeft,bottom:box.offsetTop+box.offsetHeight};
 return {refresh,place,corner}
})();
