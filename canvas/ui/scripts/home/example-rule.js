// The finished rule shown on Home, for someone who wants to watch less. Only a picture of a
// rule: it is drawn by the canvas's own code, but can't be changed and is never saved.
const exampleRule=(()=>{
 // SIZE is the share of the largest size that fits.
 const LARGEST=1.8,SIZE=.79;
 const parts=()=>[
  make('leko_rule',{NAME:'Limited TV'}),
  make('leko_scheduled'),
  make('leko_specific_sites',{SITES:'netflix.com, youtube.com, hulu.com, disneyplus.com'}),
  make('leko_time_limit',{LIMIT_AMOUNT:1,LIMIT_UNIT:'Hours'}),
  make('leko_close'),
  make('leko_physical',{REPS:20,COUNT:5}),
  make('leko_countdown_seal',{WAIT_AMOUNT:72,WAIT_UNIT:'Hours'})
 ];
 let box=null;
 // The drawn shapes are measured, because they reach past the boxes of their parts.
 function fit(){
  if(!box?.clientHeight)return;
  box.style.setProperty('--size',1);
  // The whole window may be drawn smaller than its own pixels; the measured shapes are turned back into those.
  const shrunk=box.getBoundingClientRect().width/box.offsetWidth,from=box.querySelector('.exampleRule').getBoundingClientRect();
  const shapes=all('.form',box).map(form=>form.getBoundingClientRect());
  const tall=(Math.max(...shapes.map(shape=>shape.bottom))-from.top)/shrunk,wide=(Math.max(...shapes.map(shape=>shape.right))-from.left)/shrunk;
  box.style.setProperty('--tall',tall+'px');box.style.setProperty('--wide',wide+'px');
  box.style.setProperty('--size',(SIZE*Math.min(LARGEST,box.clientHeight/tall,box.clientWidth/wide)).toFixed(3))
 }
 window.addEventListener('resize',()=>requestAnimationFrame(fit));
 function draw(place){
  box=place;
  const space=document.createElement('div'),rule=document.createElement('div'),art=renderStack({x:0,y:0,a:parts()},0);
  art.querySelector('.note')?.remove();
  space.className='exampleSpace';space.inert=true;space.setAttribute('aria-hidden',true);
  rule.className='exampleRule';rule.append(art);space.append(rule);
  box.replaceChildren(space);drawShapes(space);
  // Once before the first paint, and again only when the window changes its size.
  fit()
 }
 return {draw,parts}
})();
