// Opens Home, Canvas, Community and Help, and uses every button on each of them once.
const ok=(right,text)=>expect('pages',right,text);
const nameOfButton=b=>b.getAttribute('aria-label')||b.title||b.textContent.trim();
// A press has to change something the person can see: the page, the focus or a menu.
async function press(button,what=nameOfButton(button)){
 let changed=false;
 const watch=new MutationObserver(()=>{changed=true}),before=document.activeElement;
 watch.observe(document.body,{subtree:true,childList:true,attributes:true,characterData:true});
 button.click();await settle();
 changed||=watch.takeRecords().length>0||document.activeElement!==before;
 watch.disconnect();
 ok(changed,'"'+what+'" did nothing.')
}
async function escape(){
 document.activeElement.dispatchEvent(new KeyboardEvent('keydown',{key:'Escape',bubbles:true,cancelable:true}));await settle()
}
const only=async(name,view)=>{
 for(const [other,id] of Object.entries(PAGES)){
  const current=document.querySelector('.sidefoot [data-action="'+other+'"]').getAttribute('aria-current')==='page';
  ok(current===(other===name),(other===name?'The button of '+name+' is not marked.':other+' is marked while '+name+' is open.'));
  if(other!=='canvasNav')ok(seen(el(id))===(other===name),id+(other===name?' is not shown.':' is shown on '+name+'.'))
 }
 ok(view.innerText.trim().length>20,name+' is empty.');
 for(const b of view.querySelectorAll('button'))if(seen(b)&&!b.closest('[aria-hidden=true]'))ok(nameOfButton(b),'A button on '+name+' has no name: '+b.outerHTML.slice(0,90))
};

ok(window.lekoBridge?.inWindow,'The page has no link to Leko.');
ok(!document.body.textContent.includes('undefined'),'The page shows "undefined".');
await settle();await only('homeNav',el('homeView'));
for(const [name,id] of [...Object.entries(PAGES).slice(1),['homeNav','homeView']]){await go(name);await only(name,name==='canvasNav'?document.querySelector('#frame main'):el(id))}

// Home: two notes to send, and the way to the canvas.
const modal=el('modal');
for(const key of ['feature','feedback']){
 await press(el('homeView').querySelector('[data-kind-of-note="'+key+'"]'));
 ok(modal.open,'The '+key+' form did not open.');
 modal.querySelector('textarea').value='A note';
 [...modal.querySelectorAll('button')].find(b=>b.textContent.includes('Send'))?.click();await settle();
 ok(!modal.open,'The '+key+' form stayed open.');
 ok(/nothing was sent/.test(el('toast').textContent),'The '+key+' form does not say that nothing was sent.')
}
await press(el('homeView').querySelector('.openCanvas'));
await only('canvasNav',document.querySelector('#frame main'));

// Canvas: the top row, a new part, undo and redo, the parts list, the map and Rule Details.
const count=()=>document.querySelectorAll('#world .stack').length,start=count(),menu=el('menu');
ok(start>0,'No rule is drawn.');
ok(el('undoButton').disabled&&el('redoButton').disabled,'Undo or redo is on before any change.');
for(const [id,words] of [['spacePicker',['Space 1','New space']],['optionsButton',['Import rule','Export rule','Import spaces','Export spaces','Clock']]]){
 el(id).focus();ok(document.activeElement===el(id),id+' does not take the keyboard.');
 await press(el(id));
 ok(!menu.hidden,id+' opened no menu.');
 for(const word of words)ok(menu.textContent.includes(word),id+' does not offer '+word+'.');
 await escape();ok(menu.hidden,id+' stayed open after Escape.')
}
const starter=document.querySelector('#library .part.starter');
ok(starter,'The parts list offers no rule to start with.');
await press(starter,'A new rule from the keyboard');
ok(count()===start+1,'The new rule was not drawn.');
await press(el('undoButton'));ok(count()===start,'Undo did not take the rule back.');
await press(el('redoButton'));ok(count()===start+1,'Redo did not bring the rule back.');
await press(el('undoButton'));
for(const group of [...document.querySelectorAll('#library .groupbtn')].map(b=>b.dataset.group)){
 const button=()=>document.querySelector('#library [data-group="'+group+'"]');
 await press(button(),'The list '+group);await press(button(),'The list '+group)
}
const details=el('ruleDetails'),wasHidden=details.hidden;
await press(el('detailsButton'));ok(details.hidden!==wasHidden,'The details button did not switch the panel.');
await press(el('detailsButton'));ok(details.hidden===wasHidden,'The details button did not switch the panel back.');
if(details.hidden)await press(el('detailsButton'));
ok(el('ruleStory').innerText.trim().length>20,'Rule Details tells no story.');
await press(el('dismissDetails'));await press(el('detailsButton'));
for(const zoomButton of ['in','out','in','reset','in','fit'])await press(document.querySelector('#mapZoom [data-action="'+zoomButton+'"]'));

// Community: both shelves, every filter, one pack opened, added, removed and closed.
await go('communityNav');
const community=el('communityCatalog'),list=el('communityList');
for(const shelf of ['mods','targets']){
 await press(community.querySelector('[data-shelf="'+shelf+'"]'));
 ok(list.querySelectorAll('.communityCard').length>0,'The shelf '+shelf+' is empty.');
 for(const filter of ['apps','websites','all'])await press(community.querySelector('[data-catalog-filter="'+filter+'"]'))
}
await press(list.querySelector('[data-view-pack]'));
ok(seen(el('packPage')),'The pack did not open.');
await press(el('packPage').querySelector('.packAdd'));await press(el('packPage').querySelector('.packAdd'));
await press(el('packPage').querySelector('[data-close-pack]'));
ok(seen(list)&&!seen(el('packPage')),'Back did not return to the packs.');

// Help: both lists, every answer, and the form at the end.
await go('helpNav');
for(const shelf of [...el('helpView').querySelectorAll('[data-help-shelf]')].reverse()){
 await press(shelf);
 const answers=[...el('helpBody').querySelectorAll('details')];
 ok(answers.length>2,shelf.textContent+' has no answers.');
 for(const answer of answers){await press(answer.querySelector('summary'),'A question');ok(answer.open,'A question did not open.')}
 await press(el('helpBody').querySelector('.helpMore'));
 ok(modal.open,'The form under '+shelf.textContent+' did not open.');
 modal.querySelector('button').click();modal.close();await settle()
}
const apps=await window.lekoBridge.request('list-apps');
ok(apps.length>0,'No installed app was listed.');
await go('homeNav')
