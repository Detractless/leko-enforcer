// Watches every page for a while without touching it. Nothing may move, and nothing may be redrawn.
// An active rule is on the canvas by now, so this includes the page asking Leko how it is doing.
const WATCH=2600,drawn=[];
const draw=window.requestAnimationFrame;
const watch=new MutationObserver(list=>{for(const change of list)drawn.push((change.target.id||change.target.parentElement?.id||change.target.className||change.target.nodeName)+' '+change.type)});
try{
 for(const name of Object.keys(PAGES)){
  await go(name);document.activeElement?.blur();
  // A message that is still on screen goes away first.
  await pause(name==='homeNav'?3800:900);await settle();
  drawn.length=0;
  window.requestAnimationFrame=go=>{drawn.push('a drawing loop');return draw.call(window,go)};
  watch.observe(document.documentElement,{subtree:true,childList:true,attributes:true,characterData:true});
  await pause(WATCH);
  watch.disconnect();window.requestAnimationFrame=draw;
  expect('rest',!drawn.length,name+' changes by itself: '+[...new Set(drawn)].slice(0,4).join(', '));
  const moving=document.getAnimations().filter(a=>a.playState==='running');
  expect('rest',!moving.length,name+' has '+moving.length+' running animations.')
 }
 await go('canvasNav');
 expect('rest',!el('homeView').checkVisibility()&&!el('homeView').getAnimations({subtree:true}).length,'Home goes on while another page is open.')
}finally{watch.disconnect();window.requestAnimationFrame=draw}
