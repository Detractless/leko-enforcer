const examples={detox:'Digital detox',study:'Study time',limit:'Daily website limit',pomodoro:'Pomodoro focus',sealed:'Focus with a pass',device:'Evening lock'};
const actions={
 homeNav:()=>showPage('homeNav'),
 canvasNav:()=>showPage('canvasNav'),
 communityNav:()=>showPage('communityNav'),
 helpNav:()=>showPage('helpNav'),
 feedback:button=>openFeedback(button.dataset.kindOfNote), side:()=>setSide(document.body.classList.contains('closed')),
 undo:()=>historyMove(past,future),
 redo:()=>historyMove(future,past),
 templateMenu:openTemplateMenu,
 optionsMenu:openOptionsMenu,
 in:()=>zoom(scale*1.15),out:()=>zoom(scale/1.15),fit:()=>center(),reset:()=>zoom(1)
};
document.addEventListener('click',e=>{
const stack=e.target.closest('.stack.contains');if(stack&&+stack.dataset.idx!==active)selectRule(+stack.dataset.idx);
const ref=e.target.closest('.linkChoice');if(ref){linkPicker(ref);return}
const password=e.target.closest('.passwordPreview');if(password){previewPassword(password);return}
let token=e.target.closest('.chip'),dd=e.target.closest('.choice');if(token){if(!token.hasAttribute('data-bank')||e.detail===0)clickChip(token);return}
if(dd){let b=stacks[+dd.closest('.stack').dataset.idx].a[+dd.closest('.piece').dataset.row],k=dd.dataset.choice;pop(dd,spec(b).fields.find(f=>f.name===k).values.map(v=>[b.fields[k]===v?'Check':'Circle',v,()=>applyChoice(b,k,v)]));return}
let btn=e.target.closest('[data-action]'),part=e.target.closest('.part'),piece=e.target.closest('.piece');
if(btn)actions[btn.dataset.action](btn);
else if(part){if(e.detail===0){hideMobile();keyDrop(part)}}
else{if(piece)pieceClick(e,piece);if(!e.target.closest('button,input'))detailsByClick(e.target)}
});
document.addEventListener('keydown',e=>{if(dialog.open)return;if(page!=='canvasNav'){if(e.key==='Escape'){e.preventDefault();showPage('canvasNav')}return}if(e.target.matches('[data-free]')&&['Backspace','Delete'].includes(e.key)){e.preventDefault();let d=locationOf(e.target);commit(()=>unplug(d));return}
if(e.key==='Escape'){if(drawerQuery.matches&&!detailPanel.hidden){detailsLayout(false);return}cleanCarry();cleanup();if(!menu.hidden){let anchor=activeMenu;closePop();anchor?.focus?.();return}if(tiny()&&!document.body.classList.contains('closed')){hideMobile();return}return}if(e.target.closest('input,textarea,select'))return;
// Option changes the letter a Mac keyboard sends, so the key itself decides.
if((e.metaKey||e.ctrlKey)&&(e.key.toLowerCase()==='n'||e.code==='KeyN')&&e.altKey){e.preventDefault();makeRule();return}
if((e.metaKey||e.ctrlKey)&&e.key.toLowerCase()==='z'){e.preventDefault();e.shiftKey?actions.redo():actions.undo()}if(e.target.matches('.piece:not(.missing)')){if(['Backspace','Delete'].includes(e.key)&&e.target.dataset.row!=null){e.preventDefault();remove(+e.target.closest('.stack').dataset.idx,+e.target.dataset.row)}}});
