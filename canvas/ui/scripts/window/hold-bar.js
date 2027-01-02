// The press-and-hold bar. It fills while the pointer, Space or Enter stays down, and only a full
// 3.5 seconds runs what it was given. Letting go, leaving it or any change to the rule cancels.
const holdBar=(()=>{
 const HOLD=3500,BACK=260;
 const bar=$('holdBar'),words=bar.querySelector('.holdWords');
 const calm=matchMedia('(prefers-reduced-motion:reduce)');
 let offer=null,latest=null,held=null,shown=0,frame=0,running=false;

 // One phrase from start to finish: the fill shows the progress, so the words never change.
 function write(text){if(words.textContent!==text)words.textContent=text}
 function paint(amount){shown=amount;bar.style.setProperty('--held',(amount*100).toFixed(2)+'%')}
 function step(){
  const amount=Math.min(1,(performance.now()-held.since)/HOLD);
  paint(amount);
  if(amount<1){frame=requestAnimationFrame(step);return}
  const {run}=offer;
  held=null;running=true;bar.classList.remove('holding');bar.setAttribute('aria-busy','true');
  Promise.resolve(run()).finally(()=>{
   running=false;bar.removeAttribute('aria-busy');show(latest);drain();
   // The bar leaves once the rule is active, so the keyboard focus moves to the switch it unlocked.
   if(bar.hidden&&[document.body,bar].includes(document.activeElement))(ruleSwitch.hidden?detailPanel:ruleSwitch).focus({preventScroll:true})
  })
 }
 function press(by){
  if(held||running||!offer||bar.disabled)return;
  cancelAnimationFrame(frame);
  held={by,since:performance.now()};
  bar.classList.add('holding');paint(0);frame=requestAnimationFrame(step)
 }
 function drain(){
  cancelAnimationFrame(frame);
  if(calm.matches||bar.hidden){paint(0);return}
  const from=shown,since=performance.now();
  const back=()=>{
   const t=Math.min(1,(performance.now()-since)/BACK);
   paint(from*(1-t)**3);if(t<1)frame=requestAnimationFrame(back)
  };
  back()
 }
 function letGo(){
  if(!held)return;
  held=null;bar.classList.remove('holding');drain()
 }

 bar.addEventListener('pointerdown',e=>{
  if(e.button!==0||!e.isPrimary)return;
  bar.setPointerCapture(e.pointerId);press(e.pointerId)
 });
 bar.addEventListener('pointermove',e=>{
  if(held?.by!==e.pointerId)return;
  const r=bar.getBoundingClientRect();
  if(e.clientX<r.left||e.clientX>r.right||e.clientY<r.top||e.clientY>r.bottom)letGo()
 });
 for(const type of ['pointerup','pointercancel','lostpointercapture'])bar.addEventListener(type,e=>{if(held?.by===e.pointerId)letGo()});
 bar.addEventListener('keydown',e=>{
  if(e.key==='Escape'&&held){e.preventDefault();e.stopPropagation();letGo();return}
  if(![' ','Enter'].includes(e.key))return;
  e.preventDefault();
  if(!e.repeat&&!e.metaKey&&!e.ctrlKey&&!e.altKey)press(e.key)
 });
 bar.addEventListener('keyup',e=>{
  if([' ','Enter'].includes(e.key))e.preventDefault();
  if(held?.by===e.key)letGo()
 });
 bar.addEventListener('contextmenu',e=>e.preventDefault());
 bar.addEventListener('blur',()=>letGo());
 window.addEventListener('blur',()=>letGo());
 document.addEventListener('visibilitychange',()=>{if(document.hidden)letGo()});

 // `key` names the exact rule and version on offer; a different one ends a hold in progress.
 function show(next){
  latest=next;
  if(running)return;
  if(held&&(next?.key!==offer?.key||!next?.run))letGo();
  offer=next;bar.hidden=!next;
  bar.disabled=!next?.run;
  write(next?.label||'');
  if(!next){cancelAnimationFrame(frame);paint(0)}
 }
 return {show,letGo}
})();
