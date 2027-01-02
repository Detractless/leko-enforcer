// A website or app field holds several names. On the canvas it shows the first one and how many more there are.
// A click opens this panel, which lists all of them: change one, remove one, or add another.
const nameList=(()=>{
 const words={SITES:['Websites','website'],APPS:['Apps','app'],TOPICS:['Topics','topic'],TARGETS:['Apps and websites','app or website']};
 let field=null;
 const wordsFor=d=>words[d.key]||words[d.type==='apps'?'APPS':'SITES'];
 const saved=()=>{const d=locationOf(field);return d.empty?[]:namesIn(d.value)};
 const entry=()=>menu.querySelector('.nameAdd input');

 function draw(){
  const [,one]=wordsFor(locationOf(field));
  const box=(value,about)=>'<input type="text" value="'+E(value)+'" maxlength="200" autocomplete="off" autocapitalize="off" spellcheck="false" '+about+'>';
  menu.innerHTML='<div class="nameRows">'+saved().map(name=>'<div class="nameRow">'+box(name,'aria-label="Change '+E(name)+'"')+
    '<button type="button" class="ic" aria-label="Remove '+E(name)+'" title="Remove '+E(name)+'">'+ico('X',16)+'</button></div>').join('')+'</div>'+
   '<label class="nameAdd">'+ico('Plus',16)+box('','placeholder="Add '+(/^[aeiou]/.test(one)?'an ':'a ')+one+'"')+'</label>';
  if(locationOf(field).type==='apps')appSuggestions.attach(entry(),saved);
  const rows=menu.querySelector('.nameRows'),r=field.getBoundingClientRect();
  rows.scrollTop=rows.scrollHeight;
  menu.style.left=Math.max(8,Math.min(innerWidth-menu.offsetWidth-12,r.left))+'px';
  menu.style.top=Math.max(8,Math.min(innerHeight-menu.offsetHeight-8,r.bottom+6))+'px'
 }
 // Reads every name in the panel. An emptied row is a removed name, and a name can be listed only once.
 function keep(){
  const seen=new Set(),d=locationOf(field);
  const names=all('input',menu).flatMap(input=>namesIn(input.value)).filter(name=>!seen.has(name.toLowerCase())&&seen.add(name.toLowerCase()));
  const value=names.join(', ');
  if(value.length>400){toast('This list is full.');return false}
  if(value===saved().join(', '))return true;
  if(!names.length&&d.source==='free'){field=null;closePop();commit(()=>unplug(d));return false}
  commit(()=>names.length?putInput(d,value):unplug(d),()=>refreshInput(field,d));
  return true
 }
 function save(typing=true){
  if(!field||!keep())return;
  const names=saved(),rows=all('.nameRow input',menu);
  // While the rows still match, they stay in place, so a click on the next one is not lost.
  if(names.length===rows.length&&!entry().value&&names.every((name,i)=>rows[i].value.trim()===name)){
   rows.forEach(row=>row.defaultValue=row.value);
   if(typing)entry().focus({preventScroll:true});
   return
  }
  draw();if(typing)entry().focus({preventScroll:true})
 }
 function open(el){
  if(activeMenu===el){closePop();return}
  closePop();field=activeMenu=el;
  menu.classList.add('nameMenu');menu.setAttribute('role','group');menu.setAttribute('aria-label',wordsFor(locationOf(el))[0]);
  menu.hidden=false;draw();entry().focus({preventScroll:true});
  menu.onchange=()=>save(false);
  menu.onclick=e=>{
   const row=e.target.closest('button')?.closest('.nameRow');
   if(row){row.querySelector('input').value='';save()}
  };
  menu.onkeydown=e=>{
   if(!e.target.matches('input'))return;
   if(e.key==='Escape')e.target.value=e.target.defaultValue;
   if(e.key!=='Enter')return;
   e.preventDefault();
   if(e.target===entry()&&!e.target.value.trim()){closePop();el.focus({preventScroll:true})}
   else save()
  }
 }
 // Runs as the panel closes, so a name that was typed but not entered is kept.
 function finish(){
  if(field?.isConnected)keep();
  field=null;menu.onchange=null;menu.classList.remove('nameMenu');menu.removeAttribute('aria-label')
 }
 return {open,finish}
})();
