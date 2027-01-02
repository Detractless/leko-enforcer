// The canvas selection is the single source of truth for the details pane.
const detailPanel=$('ruleDetails'),detailButton=$('detailsButton'),ruleSwitch=$('ruleSwitch');
const drawerQuery=matchMedia('(max-width:1000px)');
let detailKey='',detailContent='';
const storyView=$('ruleStory'),detailScroll=storyView.parentElement;

// A trace points at a specific piece, so stacked penalties stay distinct. What is still missing has no
// piece yet, so its name, such as 'penalty', points at the opening where it goes.
// A trace only lights the part up. Neither pointing nor clicking ever moves the canvas.
let readingSpan=null;
function storySpan(owner,part,html){
 if(!part||!html||!owner||owner.hidden)return html;
 const stack=stacks.indexOf(owner),spot=typeof part==='string'?part:owner.a.indexOf(part);
 if(stack<0||spot===-1)return html;
 return '<span tabindex="0" data-trace="'+stack+':'+spot+'">'+html+'</span>'
}
function clearTrace(){
 readingSpan?.classList.remove('readingPart');readingSpan=null;
 for(const p of all('.traced',world))p.classList.remove('traced')
}
function tracePart(span){
 if(!span||!storyView.contains(span))return;
 const [i,spot]=span.dataset.trace.split(':');
 const root=world.children[i];if(!root||root.hidden)return;
 clearTrace();readingSpan=span;span.classList.add('readingPart');
 for(const found of all('.piece[data-row="'+spot+'"],.opening[data-bay="'+spot+'"]',root))found.classList.add('traced')
}
storyView.addEventListener('pointerover',e=>{
 if(e.pointerType==='touch'||e.buttons)return;
 const el=e.target.closest('[data-trace]');if(el&&el!==readingSpan)tracePart(el)
});
storyView.addEventListener('pointerout',e=>{
 if(e.pointerType!=='touch'&&readingSpan&&!readingSpan.contains(e.relatedTarget))clearTrace()
});
storyView.addEventListener('focusin',e=>{tracePart(e.target.closest('[data-trace]'))});
storyView.addEventListener('focusout',clearTrace);

// The details lie over the right side of the canvas, so opening or closing them never moves a rule.
const openWidth=()=>stage.clientWidth-(detailPanel.hidden||drawerQuery.matches?0:detailPanel.offsetWidth);
function detailsLayout(open,adjust=true){
 if(!open){clearTrace();holdBar.letGo()}
 const drawer=drawerQuery.matches;
 if(drawer&&open){hideMobile();closePop()}
 $('frame').classList.toggle('hasDetails',open);
 detailPanel.hidden=!open;
 $('detailsShade').hidden=!(drawer&&open);
 detailButton.setAttribute('aria-expanded',String(open));
 detailButton.title=open?'Close rule details':'Show rule details';
 detailButton.setAttribute('aria-label',detailButton.title);
 document.querySelector('#frame main').inert=open&&drawer;
 document.querySelector('#frame aside').inert=open&&drawer;
 if(!adjust)return;
 if(drawer){
  if(open)$('dismissDetails').focus({preventScroll:true});
  else detailButton.focus({preventScroll:true})
 }else{
  prefs.details=open;put(P,prefs);minimap.place()
 }
}
// A click on a rule opens its details and a click on the empty canvas closes them. In a narrow window the
// details cover the canvas, so there only a rule's title opens them and its parts stay within reach.
function detailsByClick(target){
 if(target===stage){if(!detailPanel.hidden)detailsLayout(false);return}
 if(detailPanel.hidden&&target.closest(drawerQuery.matches?'.stack.contains .piece.head':'.stack.contains'))detailsLayout(true)
}
detailButton.onclick=()=>detailsLayout(detailPanel.hidden);
$('dismissDetails').onclick=$('detailsShade').onclick=()=>detailsLayout(false);
// The switch stays off and gray until a full hold has given the rule to Leko. The hold only
// unlocks it; turning the rule on is always a second, separate step.
function drawRuleSwitch(o,swapped=false){
 const id=idOf(o);
 ruleSwitch.hidden=!id||modeOf(o.a)!=='manual';
 if(ruleSwitch.hidden)return;
 const on=o.a[0].fields.ENABLED==='On',open=enforcement.unlocked(id),name=nameOf(o.a);
 // Another rule's switch appears as it is. Only this rule's own change is animated.
 ruleSwitch.classList.toggle('still',swapped);
 ruleSwitch.disabled=!open;
 ruleSwitch.setAttribute('aria-checked',String(on));
 ruleSwitch.title=open?(on?'Turn off ':'Turn on ')+name:'Activate '+name+' to use this switch';
 ruleSwitch.setAttribute('aria-label',name)
}
ruleSwitch.onclick=()=>{
 const o=chosen();
 if(idOf(o)&&modeOf(o.a)==='manual')enforcement.switchRule(idOf(o),o.a[0].fields.ENABLED!=='On')
};
