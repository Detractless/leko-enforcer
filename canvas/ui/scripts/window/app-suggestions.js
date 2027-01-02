// Offers the apps installed on this Mac while the name of an app is being typed.
const appSuggestions=(()=>{
 const box=document.createElement('div');
 box.id='appSuggestions';box.className='menu';box.hidden=true;box.setAttribute('role','listbox');box.setAttribute('aria-label','Installed apps');
 document.body.append(box);
 let names=[],field=null,taken=()=>[],shown=[],chosenRow=-1;

 function load(){
  if(lekoBridge.inWindow)lekoBridge.request('list-apps').then(list=>{names=list.map(app=>app.name);if(field)draw()},()=>{})
 }
 function matching(){
  const typed=field.value.trim().toLowerCase(),used=new Set(taken().map(name=>name.toLowerCase()));
  if(!typed)return [];
  const free=names.filter(name=>!used.has(name.toLowerCase())&&name.toLowerCase()!==typed);
  const begins=free.filter(name=>name.toLowerCase().startsWith(typed));
  return [...begins,...free.filter(name=>!begins.includes(name)&&name.toLowerCase().includes(typed))].slice(0,6)
 }
 function draw(){
  shown=matching();chosenRow=-1;
  field.setAttribute('aria-expanded',String(!!shown.length));field.removeAttribute('aria-activedescendant');
  box.hidden=!shown.length;if(!shown.length)return;
  box.innerHTML=shown.map((name,i)=>'<div class="mrow" role="option" id="appChoice'+i+'" data-app="'+i+'" aria-selected="false">'+ico('AppWindow',16)+'<span>'+E(name)+'</span></div>').join('');
  const r=field.getBoundingClientRect();
  box.style.left=Math.max(8,Math.min(innerWidth-box.offsetWidth-8,r.left))+'px';
  box.style.top=(r.bottom+6+box.offsetHeight>innerHeight-8?Math.max(8,r.top-box.offsetHeight-6):r.bottom+6)+'px'
 }
 function mark(row){
  chosenRow=row;
  all('.mrow',box).forEach((el,i)=>{el.classList.toggle('markedApp',i===row);el.setAttribute('aria-selected',String(i===row))});
  field.setAttribute('aria-activedescendant','appChoice'+row)
 }
 function take(row){
  const input=field;
  input.value=shown[row];box.hidden=true;
  input.dispatchEvent(new KeyboardEvent('keydown',{key:'Enter',bubbles:true,cancelable:true}))
 }
 function keys(e){
  if(box.hidden)return;
  if(e.key==='ArrowDown'||e.key==='ArrowUp')mark((chosenRow+(e.key==='ArrowDown'?1:shown.length-(chosenRow<0?0:1)))%shown.length);
  else if(e.key==='Enter'&&chosenRow>=0)take(chosenRow);
  else if(e.key==='Escape')box.hidden=true;
  else return;
  e.preventDefault();e.stopImmediatePropagation()
 }
 // Keep the field focused, so a click on a name does not end the edit.
 box.addEventListener('pointerdown',e=>{
  e.preventDefault();e.stopPropagation();
  const row=e.target.closest('[data-app]');if(row&&field)take(+row.dataset.app)
 });
 box.addEventListener('mousedown',e=>e.preventDefault());

 // used() gives the names the list already has, which are not offered again.
 function attach(input,used){
  field=input;taken=used;box.hidden=true;
  input.setAttribute('role','combobox');input.setAttribute('aria-autocomplete','list');
  input.setAttribute('aria-controls','appSuggestions');input.setAttribute('aria-expanded','false');
  input.addEventListener('keydown',keys,true);
  input.addEventListener('input',draw);
  input.addEventListener('blur',()=>{if(field===input){field=null;box.hidden=true}});
  load()
 }
 return {attach}
})();
