function examplePair(pos){
 const first=uid(),second=uid();
 const header=(NAME,id)=>({...make('leko_rule',{NAME:freshName(NAME)}),uid:id});
 return [{x:pos.x,y:pos.y,a:[header('Study time',first),make('leko_manual'),make('leko_specific_apps',{APPS:'Discord, Steam'}),make('leko_close'),make('leko_activate',{RULE:second})]},
 {x:pos.x+480,y:pos.y+24,a:[header('Deep focus',second),make('leko_triggered'),make('leko_specific_sites',{SITES:'youtube.com, reddit.com'}),make('leko_close'),make('leko_countdown_seal',{WAIT_AMOUNT:10,WAIT_UNIT:'Minutes'})]}]
}
function addDemo(){
 const pair=examplePair(positionForNew());commit(()=>{focus=active=stacks.length;stacks.push(...pair)});center(tiny()?active:null)
}
pref();library();
detailsLayout(!drawerQuery.matches&&prefs.details!==false,false);
let drawerMode=drawerQuery.matches;
const saved=get(K)||get('leko.canvas.3')||get('leko.canvas.2');
if(saved?.shape===8&&saved.spaces?.length){
 spaces=saved.spaces;currentSpace=spaces[saved.current]?saved.current:0;
 // Bring unvisited spaces up to date before an export from the current space.
 for(const space of spaces)if(space!==spaces[currentSpace]&&space.board.stacks&&!space.board.ruleNumbers)prepareBoard(space.board)
}else{
 const board=saved?.pages||saved?.stacks?saved:{stacks:examplePair({x:0,y:0}),active:0,loose:[]};
 spaces=[{name:'Space 1',board}]
}
setup(spaces[currentSpace].board);
document.fonts.ready.then(()=>{library();render();if(!saved)center(tiny()?active:null)});
// The app opens on Home, without a focus ring on its button.
showPage('homeNav');document.activeElement?.blur();
// Its pieces are drawn to fit their words, so they are drawn again once the real font is ready.
document.fonts.ready.then(()=>{if(page==='homeNav')drawWelcome()});

let mobileView=tiny(),desktopCollapsed=false;
window.addEventListener('resize',()=>{
 closePop();
 if(tiny()!==mobileView){
  if(tiny()){desktopCollapsed=document.body.classList.contains('closed');hideMobile()}
  else document.body.classList.toggle('closed',desktopCollapsed);
  mobileView=tiny()
 }
 if(drawerMode!==drawerQuery.matches){
  drawerMode=drawerQuery.matches;detailsLayout(!drawerMode&&prefs.details!==false,false)
 }
 sizeFrame();library();center(tiny()&&active>=0?active:null)
});
