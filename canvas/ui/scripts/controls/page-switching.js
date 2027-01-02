// Home, Canvas, Community and Help share one frame. The four footer buttons stay where they are on each.
let page='canvasNav';
const pages={
 homeNav:{view:$('homeView'),enter:drawWelcome},
 communityNav:{view:catalog,enter:startCommunity,leave:settleShelf},
 helpNav:{view:helpView,enter:startHelp}
};
const mainArea=document.querySelector('#frame main'),sideArea=document.querySelector('#frame aside');
function markNavigation(){
 for(const button of all('.sidefoot [data-action]')){
  if(button.dataset.action===page)button.setAttribute('aria-current','page');
  else button.removeAttribute('aria-current')
 }
}
function showPage(next){
 if(next===page){hideMobile();return}
 const footerFocus=document.activeElement?.closest('.sidefoot');
 cleanCarry();cleanup();closePop();clearTrace();holdBar.letGo();
 if(drawerQuery.matches&&!detailPanel.hidden)detailsLayout(false);
 const leaving=pages[page],entering=pages[next];
 page=next;
 $('frame').classList.toggle('pageOpen',!!entering);
 for(const {view} of Object.values(pages))view.hidden=view!==entering?.view;
 // Everything but the footer is out of reach while another page covers the canvas.
 for(const el of [mainArea,detailPanel,$('library'),sideArea.querySelector('.search')])el.inert=!!entering;
 markNavigation();
 leaving?.leave?.();
 entering?.enter();
 if(tiny())hideMobile();
 if(footerFocus&&footerFocus.checkVisibility({visibilityProperty:true}))return;
 (entering?entering.view.querySelector('.openCanvas,.catalogSwitch [aria-pressed=true]'):$('spacePicker')).focus({preventScroll:true})
}
