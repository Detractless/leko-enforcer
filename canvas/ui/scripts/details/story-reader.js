// The canvas selection is the single source of truth for the details pane.
const detailPanel=$('ruleDetails'),detailButton=$('detailsButton'),ruleSwitch=$('ruleSwitch');
const drawerQuery=matchMedia('(max-width:1000px)');
let detailKey='',detailContent='';
// Read-only views of one rule. Only the active view is copied.
const storyView=$('ruleStory'),sourceView=$('ruleSource'),detailScroll=storyView.parentElement;
const swapView=$('swapView'),copyView=$('copyView');
let showingSource=false,storyScroll=0,codeScroll=0,copyTimeout,copyAttempt=0;
function styledSource(raw){
 // Values can include arbitrary user text. Escape everything, including JSON keys.
 const tokens=/"(?:\\.|[^"\\])*"|true|false|null|-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?/g;
 let out='',last=0;
 for(const token of raw.matchAll(tokens)){
  const i=token.index,end=i+token[0].length;
  const cls=token[0][0]!=='"'?'literalToken':raw[end]===':'?'keyToken':'valueToken';
  out+=E(raw.slice(last,i))+'<span class="'+cls+'">'+E(token[0])+'</span>';last=end
 }
 // Keep continuation lines aligned while preserving every source character for copying.
 const lines=(out+E(raw.slice(last))).split('\n');
 return lines.map((line,i)=>{
  const indent=line.length-line.trimStart().length+2;
  return '<span class="sourceLine" style="--indent:'+indent+'ch">'+line+(i<lines.length-1?'\n':'')+'</span>'
 }).join('')
}
function refreshCode(o){
 const text=o&&showingSource?JSON.stringify(o.a,null,2):'';
 if(sourceView.textContent!==text){
  const top=detailScroll.scrollTop;
  sourceView.innerHTML=styledSource(text);
  if(showingSource)detailScroll.scrollTop=top;
  resetCopy()
 }
}
function resetCopy(){
 copyAttempt++;clearTimeout(copyTimeout);
 copyView.classList.remove('copied');
 copyView.querySelector('.copyLabel').textContent='';
 $('copyGlyph').innerHTML=ico('Copy',18)
}
function switchReadout(code){
 const o=chosen();showingSource=code&&!!idOf(o);
 clearTrace();resetCopy();
 storyView.hidden=showingSource;sourceView.hidden=!showingSource;
 detailScroll.classList.toggle('sourceView',showingSource);
 swapView.innerHTML=showingSource?ico('ReadLines',19)+'Description':ico('RuleCode',20)+'JSON';
 swapView.title=showingSource?'View description':'View JSON';
 swapView.setAttribute('aria-label',swapView.title);
 copyView.title=showingSource?'Copy JSON':'Copy description';
 copyView.setAttribute('aria-label',copyView.title);
 refreshCode(o);detailScroll.scrollTop=showingSource?codeScroll:storyScroll
}
swapView.onclick=()=>{
 if(showingSource)codeScroll=detailScroll.scrollTop;else storyScroll=detailScroll.scrollTop;
 switchReadout(!showingSource)
};
function selectedContent(){
 if(showingSource)return sourceView.textContent;
 return all('.stepWords,p',storyView).map(line=>{
  const n=line.parentElement.querySelector(':scope > .stepNumber');
  return (n?n.textContent+'. ':'')+line.textContent
 }).join('\n\n')
}
function copySelection(text){
 const current=showingSource?sourceView:storyView;
 const selection=window.getSelection(),range=document.createRange();
 if(!selection)return false;
 range.selectNodeContents(current);selection.removeAllRanges();selection.addRange(range);
 const plain=e=>{if(e.clipboardData){e.clipboardData.setData('text/plain',text);e.preventDefault()}};
 document.addEventListener('copy',plain);
 let ok=false;
 try{ok=!!document.execCommand('copy')}catch{}
 finally{document.removeEventListener('copy',plain)}
 if(ok)selection.removeAllRanges();
 return ok
}
copyView.onclick=async()=>{
 resetCopy();
 const request=copyAttempt,text=selectedContent();
 if(!text||!idOf(chosen()))return;
 let ok=false;
 try{if(navigator.clipboard?.writeText){await navigator.clipboard.writeText(text);ok=true}}catch{}
 if(request!==copyAttempt)return;
 if(!ok)ok=copySelection(text);
 if(!ok){
  toast(matchMedia('(pointer:coarse)').matches?'Text selected. Use your device’s Copy command.':'Text selected. Press ⌘C or Ctrl+C to copy.');
  return
 }
 copyView.classList.add('copied');
 $('copyGlyph').innerHTML=ico('Check',18);
 copyView.querySelector('.copyLabel').textContent='Copied';
 copyTimeout=setTimeout(resetCopy,1600)
};

// A trace points at a specific piece, so stacked penalties stay distinct.
let readingSpan=null,traceTimeout;
function storySpan(owner,part,html){
 if(!part||!html||!owner||owner.hidden)return html;
 const stack=stacks.indexOf(owner),index=owner.a.indexOf(part);
 if(stack<0||index<0)return html;
 return '<span role="button" tabindex="0" data-trace="'+stack+':'+index+'" title="Show on canvas">'+html+'</span>'
}
function clearTrace(){
 clearTimeout(traceTimeout);
 readingSpan?.classList.remove('readingPart');readingSpan=null;
 for(const p of all('.traced',world))p.classList.remove('traced')
}
function tracePart(span,locate=false){
 if(!span||!storyView.contains(span))return;
 const [i,j]=span.dataset.trace.split(':').map(Number);
 const root=world.children[i];if(!root||root.hidden)return;
 if(locate&&drawerQuery.matches)detailsLayout(false);
 clearTrace();readingSpan=span;span.classList.add('readingPart');
 for(const piece of all('.piece[data-row="'+j+'"]',root))piece.classList.add('traced');
 if(locate){
  revealStack(i);
  traceTimeout=setTimeout(clearTrace,1900)
 }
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
storyView.addEventListener('click',e=>{
 if(!window.getSelection()?.isCollapsed)return;
 tracePart(e.target.closest('[data-trace]'),true)
});
storyView.addEventListener('keydown',e=>{
 if(e.key==='Enter'||e.key===' '){e.preventDefault();tracePart(e.target.closest('[data-trace]'),true)}
});

function detailsLayout(open,adjust=true){
 if(!open){clearTrace();resetCopy()}
 const drawer=drawerQuery.matches,w=stage.clientWidth;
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
  prefs.details=open;put(P,prefs);
  const delta=stage.clientWidth-w;
  px+=delta/2;view();
  const bounds=stage.getBoundingClientRect();
  const panels=all('.contains:not([hidden])',world);
  if(delta<0&&panels.some(el=>{const r=el.getBoundingClientRect();return r.left<bounds.left||r.right>bounds.right})){
   const wasInView=panels.every(el=>{const r=el.getBoundingClientRect();return r.left>=bounds.left+delta*density/2&&r.right<=bounds.right-delta*density/2});
   if(wasInView)center();else if(active>=0)revealStack(active)
  }
  save()
 }
}
detailButton.onclick=()=>detailsLayout(detailPanel.hidden);
$('dismissDetails').onclick=$('detailsShade').onclick=()=>detailsLayout(false);
ruleSwitch.onclick=()=>{
 const o=chosen();if(!idOf(o)||modeOf(o.a)!=='manual')return;
 const id=idOf(o),on=o.a[0].fields.ENABLED!=='On';
 enforcement.switchRule(id,on,()=>commit(()=>{
  const rule=findRule(id);if(!rule)return;
  focus=stacks.indexOf(rule);rule.a[0].fields.ENABLED=on?'On':'Off'
 }))
};
