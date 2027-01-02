const spacePicker=$('spacePicker');
let spaceDeleting=false,spaceConfirm=null,spaceScroll=0;
function updateSpaceTitle(){
 const name=spaces[currentSpace].name;
 if($('spaceName').textContent!==name)$('spaceName').textContent=name;
 spacePicker.setAttribute('aria-label','Switch space · '+name);
 spacePicker.title=name
}
function closePop(){
 nameList.finish();
 if(activeMenu?.hasAttribute?.('aria-expanded'))activeMenu.setAttribute('aria-expanded','false');
 menu.removeAttribute('role');
 if(activeMenu===spacePicker){
  menu.classList.remove('spaceMenu');
  menu.removeAttribute('aria-label');menu.onfocusout=null;
  spaceDeleting=false;spaceConfirm=null;spaceScroll=0
 }
 menu.hidden=true;activeMenu=null
}
function deleteSpace(space){
 const index=spaces.indexOf(space);
 if(index<0||enforcement.wouldLose(index===currentSpace?stacks:space.board.stacks||[],[]))return;
 if(index===currentSpace){
  spaces.splice(index,1);
  if(!spaces.length)spaces.push({name:'Space 1',board:{stacks:[],loose:[],active:-1}});
  mountSpace(Math.min(index,spaces.length-1))
 }else{
  spaces.splice(index,1);
  if(index<currentSpace)currentSpace--;
  updateSpaceTitle();save()
 }
 sessions.delete(space)
}
function spaceRow(space,i){
 const name=E(space.name),selected=currentSpace===i;
 if(spaceDeleting)return '<button class="mrow deleteSpaceRow" data-delete-space="'+i+'" role="menuitem" aria-label="Delete '+name+'" title="Delete '+name+'"><span>'+name+'</span>'+ico('Trash2',16)+'</button>';
 return '<button class="mrow" role="menuitemradio" data-space="'+i+'" aria-checked="'+selected+'" title="'+name+'"><span>'+name+'</span>'+(selected?ico('Check',16):'')+'</button>'
}
function drawSpaceMenu(focusSelector,keepScroll=false){
 if(spaceConfirm){
  const space=spaceConfirm,board=space===spaces[currentSpace]?boardState():space.board;
  const n=board.stacks.filter(idOf).length,hasParts=board.stacks.length>n||board.loose?.length;
  const contents=n?n+' '+(n===1?'rule':'rules')+(hasParts?' and loose parts':''):hasParts?'loose parts':'';
  const notice=(contents?'This will permanently delete '+contents+'.':'This canvas is empty.')+(spaces.length===1?' A blank Space 1 will open.':'');
  menu.setAttribute('role','group');
  menu.setAttribute('aria-label','Confirm space deletion');
  menu.innerHTML='<div class="spaceConfirm"><strong>Delete '+E(space.name)+'?</strong><p>'+notice+'</p><div class="spaceConfirmActions"><button type="button" id="cancelSpaceDelete">Cancel</button><button type="button" id="confirmSpaceDelete">Delete</button></div></div>'
 }else{
  menu.setAttribute('role','menu');
  menu.setAttribute('aria-label',spaceDeleting?'Delete spaces':'Spaces');
  menu.innerHTML='<div class="spaceList">'+spaces.map((s,i)=>'<div class="spaceRow" data-space-row="'+i+'">'+spaceRow(s,i)+'</div>').join('')+'</div><hr>'+
   (spaceDeleting?'<div class="spaceFooter"><button class="mrow" role="menuitem" id="doneSpaces">'+ico('Check',17)+'Done</button></div>':
    '<div class="spaceFooter"><button class="mrow" role="menuitem" id="newSpace">'+ico('Plus',17)+'New space</button><button class="spaceOptions" id="spaceOptions" role="menuitem" aria-label="Delete spaces" title="Delete spaces">'+ico('Ellipsis',19)+'</button></div>')
 }
 menu.hidden=false;
 const r=spacePicker.getBoundingClientRect();
 menu.style.left=Math.max(8,Math.min(innerWidth-menu.offsetWidth-8,(r.left+r.right-menu.offsetWidth)/2))+'px';
 menu.style.top=Math.max(8,Math.min(innerHeight-menu.offsetHeight-8,r.bottom+7))+'px';
 const list=menu.querySelector('.spaceList');
 if(list){
  if(keepScroll)list.scrollTop=spaceScroll;
  else menu.querySelector(spaceDeleting?'[data-delete-space="'+currentSpace+'"]':'[aria-checked=true]')?.scrollIntoView({block:'nearest'})
 }
 if(focusSelector)menu.querySelector(focusSelector)?.focus({preventScroll:true})
}
function exitSpaceDelete(){
 if(spaceConfirm){
  const i=spaces.indexOf(spaceConfirm);
  spaceConfirm=null;drawSpaceMenu('[data-delete-space="'+i+'"]',true);return
 }
 if(spaceDeleting){spaceDeleting=false;drawSpaceMenu('#spaceOptions',true);return}
 closePop();spacePicker.focus({preventScroll:true})
}
function openSpaces(){
 if(activeMenu===spacePicker){closePop();return}
 closePop();
 activeMenu=spacePicker;
 spacePicker.setAttribute('aria-expanded','true');
 menu.classList.add('spaceMenu');
 drawSpaceMenu(spacePicker.matches(':focus-visible')?'[aria-checked=true]':null);
 menu.onclick=e=>{
  const btn=e.target.closest('button');if(!btn||btn.disabled)return;
  const list=menu.querySelector('.spaceList');
  if(list)spaceScroll=list.scrollTop;
  if(btn.id==='spaceOptions'){
   spaceDeleting=true;drawSpaceMenu('#doneSpaces',true);return
  }
  if(btn.id==='doneSpaces'||btn.id==='cancelSpaceDelete'){exitSpaceDelete();return}
  if(btn.hasAttribute('data-delete-space')){
   spaceConfirm=spaces[+btn.dataset.deleteSpace];drawSpaceMenu('#cancelSpaceDelete');return
  }
  if(btn.id==='confirmSpaceDelete'){
   const space=spaceConfirm,scroll=spaceScroll,i=spaces.indexOf(space);
   spaceConfirm=null;deleteSpace(space);
   if(activeMenu!==spacePicker)openSpaces();
   spaceDeleting=spaces.length>1;spaceScroll=scroll;
   drawSpaceMenu(spaceDeleting?'[data-delete-space="'+Math.min(i,spaces.length-1)+'"]':'[aria-checked=true]',true);
   return
  }
  closePop();
  if(btn.id==='newSpace')newSpace();else if(btn.hasAttribute('data-space'))switchSpace(+btn.dataset.space);
  spacePicker.focus({preventScroll:true})
 };
 menu.onkeydown=e=>{
  const key=e.key;
  if(key==='Escape'){e.preventDefault();e.stopPropagation();exitSpaceDelete();return}
  if(!['ArrowDown','ArrowUp','Home','End','ArrowLeft','ArrowRight','Tab'].includes(key))return;
  const list=all('button:enabled',menu),n=list.indexOf(document.activeElement);
  if(!list.length)return;
  e.preventDefault();
  if(key==='Tab'&&!spaceConfirm){closePop();spacePicker.focus();return}
  const back=['ArrowLeft','ArrowUp'].includes(key)||(key==='Tab'&&e.shiftKey);
  const next=key==='Home'?0:key==='End'?list.length-1:n<0?(back?list.length-1:0):(n+(back?list.length-1:1))%list.length;
  list[next]?.focus()
 }
}
spacePicker.onclick=openSpaces;
spacePicker.onkeydown=e=>{
 if(!['ArrowDown','ArrowUp'].includes(e.key))return;
 e.preventDefault();if(activeMenu!==spacePicker)openSpaces();
 menu.querySelector('[aria-checked=true],button:enabled')?.focus()
};
