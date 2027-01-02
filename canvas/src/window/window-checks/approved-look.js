// Measures what was approved piece by piece: the line under every top row, toggles with one outline
// and one shaded side, the same glass for toggles and search boxes, and a page that paints no ground.
const ok=(right,text)=>expect('look',right,text),clear='rgba(0, 0, 0, 0)';
const frame=el('frame'),box=e=>e.getBoundingClientRect(),zoomed=box(frame).width/frame.offsetWidth;
const from=e=>Math.round((box(e).top-box(frame).top)/zoomed),middle=e=>(box(e).top+box(e).height/2-box(frame).top)/zoomed;
const glass=e=>{const look=getComputedStyle(e);return [look.backgroundColor,look.boxShadow].join(' ')};

await go('canvasNav');
const height=from(el('stage'));
ok(Math.abs(from(el('library'))-height)<=1&&getComputedStyle(el('library')).borderTopColor!==clear,'The parts list has no line above it.');
for(const [name,row] of [['homeNav','.welcomeTop'],['communityNav','.communityHeader'],['helpNav','.communityHeader']]){
 await go(name);
 const view=el(PAGES[name]),line=getComputedStyle(view,'::before');
 ok(line.height==='1px'&&line.backgroundColor!==clear,name+' has no line below its top row.');
 ok(Math.abs(parseFloat(line.top)+from(view)-height)<=1,name+' has its line at another height.');
 ok(Math.abs(parseFloat(line.width)-view.clientWidth)<1,name+' has a line that does not reach across.');
 ok([...view.querySelector(row).querySelectorAll('button,label,.lekoMark')].every(e=>Math.abs(middle(e)-height/2)<=1),name+' has a top row that is not centered.')
}
for(const [name,id] of [['communityNav','communityCatalog'],['helpNav','helpView']]){
 await go(name);
 const view=el(id),search=view.querySelector('.catalogSearch'),toggles=view.querySelectorAll('.slideSwitch');
 ok(search,name+' has no search box.');ok(toggles.length,name+' has no toggle.');
 for(const toggle of toggles){
  const what='The toggle '+toggle.getAttribute('aria-label'),sides=[...toggle.children],shade=()=>getComputedStyle(toggle,'::before');
  ok(getComputedStyle(toggle).boxShadow!=='none',what+' has no outline.');
  ok(glass(toggle)===glass(search),what+' is not the same glass as the search box.');
  for(const side of [...sides].reverse()){
   side.click();await settle();
   ok(sides.filter(s=>s.getAttribute('aria-pressed')==='true').length===1,what+' does not have exactly one chosen side.');
   ok(sides.every(s=>getComputedStyle(s).backgroundColor===clear&&getComputedStyle(s).boxShadow==='none'),what+' paints a second lit side.');
   ok(shade().backgroundColor!==clear&&shade().boxShadow==='none'&&shade().opacity==='1',what+' has no plain shade on its chosen side.');
   const at=sides.indexOf(side)*parseFloat(shade().width)+3;
   ok(Math.abs(at-side.offsetLeft)<1.5,what+' has its shade beside the chosen words.')
  }
 }
}

// The desktop can only show through where the page paints nothing solid over its whole size. The soft
// shade of a page has to let more through than it covers.
const light=text=>text==='none'||(text.match(/rgba?\([^)]*\)/g)||[]).every(shade=>+(/rgba\(.*,\s*([\d.]+)\)/.exec(shade)?.[1]??1)<.5);
for(const name of Object.keys(PAGES)){
 await go(name);
 for(const e of [document.documentElement,document.body,frame,...(name==='canvasNav'?[]:[el(PAGES[name])])]){
  for(const part of [null,'::before','::after']){
   const look=getComputedStyle(e,part);
   if(part&&(look.content==='none'||parseFloat(look.height)<2))continue;
   expect('see through',look.backgroundColor===clear,(e.id||e.tagName)+(part||'')+' paints '+look.backgroundColor+' on '+name+'.');
   expect('see through',!look.backgroundImage.includes('url('),(e.id||e.tagName)+(part||'')+' paints a picture on '+name+'.');
   // A shade over a whole page also leaves a seam under the strip with the Mac buttons.
   expect('see through',look.backgroundImage==='none',(e.id||e.tagName)+(part||'')+' lays a shade over '+name+'.')
  }
 }
}
expect('see through',light(getComputedStyle(el('stage')).backgroundColor),'The canvas is too dark to see through.')
