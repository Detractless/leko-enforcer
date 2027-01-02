function profile(w,h,k,top,base,mini,span=0,tabEnd=false,variant='',cuts=null){
 const main=k==='rule',u=mini?.96:1.16,spine=mini?17:22,foot=mini?14:20;
 const r=6*u,depth=5*u,at=32*u;
 const joint=(x,reverse=false)=>{
  let s=reverse?-1:1;
  return ' H'+(x-s*14*u)+' c'+[3,0,3,5,6,5].map((n,i)=>n*u*(i%2?1:s)).join(' ')+' h'+16*s*u+' c'+[3,0,3,-5,6,-5].map((n,i)=>n*u*(i%2?1:s)).join(' ')
 };
 let hat=mini?8:14;
 let path=main?'M0 '+hat+' C'+24*u+' '+(-4*u)+' '+63*u+' '+(-4*u)+' '+87*u+' '+hat:'M'+r+' 0'+(top?joint(at):'');
 let corner=main?hat:0;
 let H=span?span+foot:h;
 let radius=k==='target'? Math.min(h*.5,16):k==='seal'||k==='cap'?8:r;
 path+=' H'+(w-radius)+' Q'+w+' '+corner+' '+w+' '+(corner+radius);
 // A continuous outside edge and spine, with a pair of puzzle joints at
 // each opening. Each lower lip follows the height of its actual contents.
 if(main&&cuts){
  const rad=mini?3:r;
  const notch=rev=>{
   if(!mini)return joint(at+spine,rev);
   const d=rev?-1:1;
   return ' H'+(40-11*d)+' l'+4*d+' 2.5 h'+14*d+' l'+4*d+' -2.5'
  };
  let lines='';
  for(const gap of cuts){
   const y=gap.y,z=gap.bottom;
   // Around one opening, in from the right and back out again. It is also a line of its own, which stops where the
   // outside corners begin: red while a part is missing there, dashed while one is dragged.
   const mouth=notch(true)
       +' H'+(spine+rad)+' q'+(-rad)+' 0 '+(-rad)+' '+rad
       +' V'+(z-rad)+' q0 '+rad+' '+rad+' '+rad+(gap.tab?notch(false):'')
       +' H'+(w-rad);
   path+=' V'+(y-rad)+' q0 '+rad+' '+(-rad)+' '+rad+mouth+' q'+rad+' 0 '+rad+' '+rad;
   if(gap.bay)lines+='<path class="bayLine'+(gap.missing?' missingLine':'')+'" data-line="'+gap.bay+'" d="M'+(w-rad)+' '+y+mouth+'"/>'
  }
  path+=' V'+(h-rad)+' q0 '+rad+' '+(-rad)+' '+rad+' H'+rad+' q'+(-rad)+' 0 '+(-rad)+' '+(-rad)+' Z';
  return svg(path,w,h,lines)
 }
 if(span){
  path+=' V'+(h-r)+' q0 '+r+' '+(-r)+' '+r+joint(at+spine,true)+' H'+(spine+r)+' q'+(-r)+' 0 '+(-r)+' '+r+' V'+(span-r)+' q0 '+r+' '+r+' '+r+(tabEnd?joint(at+spine):'')+' H'+(w-r)+' q'+r+' 0 '+r+' '+r+' V'+(H-r)+' q0 '+r+' '+(-r)+' '+r
 }else if(k==='requirement'){
  let cut=k==='penalty'?7:10;
  path='M'+r+' 0'+joint(at)+' H'+(w-cut)+' l'+cut+' '+(k==='penalty'?cut:h/2)+' V'+(k==='penalty'?h-cut:h/2)+' L'+(w-cut)+' '+h
 }else{
  if(k==='pass')path+=' V'+(h/2-5)+' a5 5 0 0 0 0 10';
  path+=' V'+(h-radius)+' Q'+w+' '+h+' '+(w-radius)+' '+h
 }
 path+=(base?joint(at,true):'')+' H'+r+' q'+(-r)+' 0 '+(-r)+' '+(-r)+(main?' Z':' V'+r+' Q0 0 '+r+' 0 Z');
 return svg(path,w,H+(base?depth:0))
}
function svg(d,w,h,extra=''){return '<svg class="form" style="height:'+h+'px" viewBox="0 0 '+w+' '+h+'" preserveAspectRatio="none" aria-hidden="true"><path d="'+d+'" /><path d="'+d+'" style="fill:url(#shine);stroke:none;pointer-events:none"/>'+extra+'</svg>'}
function drawShapes(root){
 all('.piece,.part',root).forEach(e=>{
  let mini=e.classList.contains('part'),k=e.dataset.kind,container=e.classList.contains('wrap'),w=e.offsetWidth,h=e.offsetHeight,top=k!=='rule',base=e.dataset.bottom==='1',span=0,tabEnd=false;
  e.querySelector('.form')?.remove();if(!w)return;
  if(k==='rule'){
   const parent=e.parentElement;
   const cuts=mini?all('.miniGap',e).map(gap=>({y:gap.offsetTop,bottom:gap.offsetTop+gap.offsetHeight,tab:true})):
    all('.opening',parent).map(bay=>({y:bay.offsetTop,bottom:bay.offsetTop+bay.offsetHeight,bay:bay.dataset.bay,missing:'missing' in bay.dataset,tab:!bay.children.length||bay.lastElementChild.dataset.bottom==='1'}));
   const height=mini?h:parent.querySelector('.ruleEnd').offsetTop+parent.querySelector('.ruleEnd').offsetHeight;
   e.insertAdjacentHTML('afterbegin',profile(w,height,k,top,false,mini,0,false,'',cuts));return
  }
  if(container){
   if(mini){span=h-14;h-=30}
   else{
    let foot=e.nextElementSibling;
    while(foot&&foot.dataset.end!==e.dataset.row)foot=foot.nextElementSibling;
    if(foot){span=foot.offsetTop-e.offsetTop;tabEnd=foot.previousElementSibling.dataset.bottom==='1'||foot.previousElementSibling.classList.contains('innerGap')}
   }
  }
  e.insertAdjacentHTML('afterbegin',profile(w,h,k,top,base,mini,span,tabEnd,e.dataset.type))
 })
}
function toggle(on,title='Toggle rule'){return '<button class="toggle" role="switch" aria-label="'+E(title)+'" aria-checked="'+on+'"></button>'}
const glyph=(id,k)=>modById[id]?.icon||communityById[id]?.icon||({
manual:'MousePointerClick',scheduled:'CalendarClock',linked:'LinkRule',triggered:'Zap',activate:'Branch',extend:'Timer',mute:'Ticket',
specific_apps:'AppWindow',allow_apps:'LayoutGrid',specific_sites:'Globe',topic_sites:'ListFilter',allow_sites:'ShieldCheck',custom_site:'SlidersHorizontal',device:'Laptop',
always:'Clock3',once:'CalendarClock',routine:'CalendarDays',pomodoro:'Timer',time_limit:'Hourglass',session_limit:'History',
minimize:'Minimize2',close:'ShieldBan',earn:'Ticket',no_pass:'Ticket',physical:'MoveTask',mental:'ReadTask',countdown_pass:'Hourglass',typing_pass:'Keyboard',verifier_pass:'CircleCheck',engagement:'MousePointerClick',
timed:'Clock',rest_day:'Moon',limited:'Layers3',unlimited:'Maximize',no_seal:'LockKeyholeOpen',countdown_seal:'Timer',queued:'History',typing_seal:'Asterisk',task_seal:'CircleCheck',window_seal:'CalendarRange',active_seal:'LockKeyhole',partner:'KeyRound',restart_seal:'Power',verifier_seal:'ShieldCheck'
})[id.slice(5)]||I[k]||'SquareStack';
