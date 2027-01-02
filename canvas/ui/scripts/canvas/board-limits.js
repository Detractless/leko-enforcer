// The canvas is one large board with edges, room for well over 100 rules. The view stops at the edges and
// whatever is dropped lands inside them. A saved canvas that is already larger keeps all its rules:
// the edge then runs around the outermost ones.
const boardLimits=(()=>{
 const HOME={l:-4550,t:-3350,r:6550,b:4950},RIM=24;
 // How far the view may pass each edge, so the map never covers a rule for good.
 const PAST={l:40,t:40,r:236,b:40};
 const ROOM={w:560,h:760},STEP=120;
 const edge=$('boardEdge');
 let area=HOME;

 const boxes=()=>all('.stack,[data-free]',world).filter(e=>!e.hidden).map(e=>({l:e.offsetLeft,t:e.offsetTop,r:e.offsetLeft+e.offsetWidth,b:e.offsetTop+e.offsetHeight}));
 // Called after every redraw.
 function measure(){
  area={...HOME};
  for(const e of boxes()){
   area.l=Math.min(area.l,e.l-RIM);area.t=Math.min(area.t,e.t-RIM);
   area.r=Math.max(area.r,e.r+RIM);area.b=Math.max(area.b,e.b+RIM)
  }
 }
 // Zooming out ends when the whole board is in view.
 const leastZoom=()=>Math.max(.15,Math.min((stage.clientWidth-PAST.l-PAST.r)/(area.r-area.l),(stage.clientHeight-PAST.t-PAST.b)/(area.b-area.t)));
 function between(v,low,high){return low>high?(low+high)/2:Math.max(low,Math.min(high,v))}
 // Closing the details can leave the view a little too far right. It may stay there until it is moved
 // back, so the canvas never jumps by itself.
 let shown=null;
 function keepView(v){
  const low=openWidth()-PAST.r-area.r*v.scale;
  return {scale:v.scale,
   px:between(v.px,shown?.scale===v.scale?Math.min(low,shown.px):low,PAST.l-area.l*v.scale),
   py:between(v.py,stage.clientHeight-PAST.b-area.b*v.scale,PAST.t-area.t*v.scale)}
 }
 function drawEdge(){
  shown={px,scale};
  edge.style.left=px+area.l*scale+'px';edge.style.top=py+area.t*scale+'px';
  edge.style.width=(area.r-area.l)*scale+'px';edge.style.height=(area.b-area.t)*scale+'px'
 }
 const fits=(pos,{w,h}=ROOM)=>pos.x>=area.l+RIM&&pos.y>=area.t+RIM&&pos.x+w<=area.r-RIM&&pos.y+h<=area.b-RIM;
 function hold(pos,{w,h}=ROOM){
  return {...pos,x:Math.round(Math.max(area.l+RIM,Math.min(pos.x,area.r-RIM-w))),y:Math.round(Math.max(area.t+RIM,Math.min(pos.y,area.b-RIM-h)))}
 }
 // The free place nearest to a spot, or null when the board is full.
 function nearestRoom(near,size=ROOM,ignore=-1){
  const taken=boxes().filter((_,i)=>i!==ignore);
  let best=null,least=Infinity;
  for(let y=area.t+RIM;y+size.h<=area.b-RIM;y+=STEP)for(let x=area.l+RIM;x+size.w<=area.r-RIM;x+=STEP){
   const far=Math.hypot(x-near.x,y-near.y);
   if(far<least&&!taken.some(e=>x<e.r+64&&x+size.w+64>e.l&&y<e.b+48&&y+size.h+48>e.t)){best={x,y};least=far}
  }
  return best
 }
 return {measure,leastZoom,keepView,drawEdge,fits,hold,nearestRoom}
})();
