// An empty canvas, a search with no match and a failed save each have to say so in plain words.
const says=(right,text)=>expect('plain words',right,text),words=e=>e.innerText.trim();
const look=async(input,text)=>{input.value=text;input.dispatchEvent(new Event('input',{bubbles:true}));await settle()};
// The folder takes no files now. The first change finds that out and the next one tells, once.
let told='';
new MutationObserver(()=>{if(seen(el('toast'))&&/autosave/i.test(el('toast').textContent))told=el('toast').textContent}).observe(el('toast'),{attributes:true,childList:true});
await go('canvasNav');
newSpace();await settle();
says(seen(el('empty'))&&words(el('empty')).includes('Start with a rule'),'The empty canvas does not say how to start.');
const template=el('empty').querySelector('button');
template?.click();await settle();
says(!el('menu').hidden&&el('menu').querySelectorAll('button').length>2,'The empty canvas offers no template.');
closePop();

await look(el('search'),'zzqqxx');
says(words(el('library')).length>5,'A search for parts with no match shows nothing.');
await look(el('search'),'');
for(const [name,id,body] of [['communityNav','communitySearch','communityList'],['helpNav','helpSearch','helpBody']]){
 await go(name);await look(el(id),'zzqqxx');
 says(/no matching/i.test(words(el(body))),'The search on '+name+' ends without words.');
 await look(el(id),'');
 says(words(el(body)).length>40,'The list on '+name+' does not come back.')
}

await go('canvasNav');
for(let i=0;i<3;i++){openRule([make('leko_rule',{NAME:'Unsaved '+i})]);await pause(500)}
says(told.includes('Export your spaces'),'A failed save does not say what to do. It said: '+(told||'nothing'))
