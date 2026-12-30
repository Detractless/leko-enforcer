const catalog=$('communityCatalog'),catalogList=$('communityList'),catalogSearch=$('communitySearch');
let catalogOpener=null,catalogInert=[],catalogFilter='all';
let catalogMods=false,changedShelf=false;
function installedCommunity(mod=false){
 const ids=mod?prefs.communityMods:prefs.community;
 if(!Array.isArray(ids))return mod?modPacks.filter(d=>d.initial).map(d=>d.id):initialCommunity;
 return ids.filter(id=>mod?modPacks.some(d=>d.id===id):Object.hasOwn(communityById,id))
}
function communityMatches(p,q){
 const query=q.toLowerCase().trim();
 const text=[p.label,p.description,p.value,p.keywords,p.config,p.pack?'community modifications mods':communityScope(p)+' community targets'].join(' ').toLowerCase();
 return text.includes(query)||query.split(/\s+/).every(word=>text.includes(word))
}
function communityPart(p){
 const d=specs[p.id];
 return '<button class="part communityPart" data-kind="'+d.prev+'" data-type="'+p.id+'" data-top="1" data-bottom="1" title="'+E(d.label+' · '+(p.pack?'Drag onto the Mod slot to add or replace the mod':communityScope(p)+' · Drag onto a Target opening'))+'">'+ico(p.icon,14).replace('class="i"','class="i stamp"')+'<span>'+E(p.label)+'</span>'+ico('GripVertical',15)+'</button>'
}
function communityGroup(q,mods){
 const key=mods?'communityMods':'community',name=mods?'Community mods':'Community targets';
 const added=new Set(installedCommunity(mods));
 const parts=(mods?modPacks:communityPacks).filter(p=>added.has(p.id)&&communityMatches(p,q)).map(communityPart).join('');
 if(q&&!parts)return '';
 const open=!!q||groupsOpen.has(key);
 return '<section class="group communityGroup"><button class="groupbtn" data-family="'+key+'" data-group="'+key+'" aria-expanded="'+open+'"><span class="family"></span><span class="grow">'+name+'</span>'+ico(open?'ChevronUp':'ChevronDown',15)+'</button>'+
  (open?'<div class="parts communityParts">'+(parts||'<span class="emptyPacks">Add packs from the community library.</span>')+'</div>':'')+'</section>'
}
function renderCommunityCatalog(){
 const added=new Set(installedCommunity(catalogMods)),q=catalogSearch.value.trim();
 for(const el of all('[data-shelf]',catalog))el.setAttribute('aria-pressed',String((el.dataset.shelf==='mods')===catalogMods));
 const packs=(catalogMods?modPacks:communityPacks).filter(p=>{
  if(!communityMatches(p,q))return false;
  if(catalogFilter==='all')return true;
  if(catalogMods)return p.scopes.includes(catalogFilter==='apps'?'Apps':'Websites');
  return catalogFilter==='apps'?p.scope==='apps':p.scope!=='apps'
 });
 catalogList.innerHTML=packs.length?packs.map(p=>{
  const inLibrary=added.has(p.id),label=inLibrary?'Added':'Add';
  return '<article class="communityCard" data-pack="'+p.id+'">'+
   '<div class="packTop"><span class="packIcon">'+ico(p.icon,22)+'</span><div class="packName"><strong>'+E(p.label)+'</strong><span>'+(p.pack?E(p.value):communityScope(p))+'</span></div>'+
   '<button type="button" class="packAdd" data-pack-id="'+p.id+'" aria-pressed="'+inLibrary+'" aria-label="'+(inLibrary?'Remove ':'Add ')+E(p.label)+(inLibrary?' from parts':' to parts')+'">'+ico(inLibrary?'Check':'Plus',16)+'<span>'+label+'</span></button></div>'+
   '<p>'+E(p.description)+'</p><div class="packContents">'+(p.pack?ico('FileJson',14)+E(p.config)+' · v'+p.version:E(p.value))+'</div></article>'
 }).join(''):'<div class="communityEmpty">No matching packs</div>';
 for(const button of all('[data-catalog-filter]',catalog))button.setAttribute('aria-pressed',String(button.dataset.catalogFilter===catalogFilter))
}
function toggleCommunity(id){
 if(!(catalogMods?modPacks.some(d=>d.id===id):Object.hasOwn(communityById,id)))return;
 const ids=new Set(installedCommunity(catalogMods));
 if(ids.has(id))ids.delete(id);else ids.add(id);
 const key=catalogMods?'communityMods':'community';
 prefs[key]=[...ids];pref();groupsOpen.add(key);
 changedShelf=key;
 renderCommunityCatalog();
 catalogList.querySelector('[data-pack-id="'+id+'"]')?.focus({preventScroll:true})
}
function openCommunity(){
 if(!catalog.hidden)return;
 catalogOpener=document.activeElement;
 cleanCarry();cleanup();closePop();clearTrace();resetCopy();if(tool)showTool('');
 catalogFilter='all';catalogSearch.value='';catalogMods=modRules(chosen()?.a);changedShelf=false;
 catalogInert=[...$('frame').children].filter(el=>el!==catalog).map(el=>[el,el.inert]);
 for(const [el] of catalogInert)el.inert=true;
 $('frame').classList.add('communityOpen');
 catalog.hidden=false;markNavigation('communityNav');
 renderCommunityCatalog();
 $('communityBody').scrollTop=0;
 $('communityBack').focus({preventScroll:true})
}
function closeCommunity(){
 if(catalog.hidden)return;
 catalog.hidden=true;markNavigation('canvasNav');$('frame').classList.remove('communityOpen');
 for(const [el,inert] of catalogInert)el.inert=inert;
 catalogInert=[];
 const drawerActive=drawerQuery.matches&&!detailPanel.hidden;
 document.querySelector('#frame main').inert=drawerActive;
 document.querySelector('#frame aside').inert=drawerActive;
 if(changedShelf){
  $('search').value='';library();
  $('library').querySelector('[data-group="'+changedShelf+'"]')?.scrollIntoView({block:'nearest'})
 }
 const opener=catalogOpener?.isConnected?catalogOpener:$('browseCommunity');
 (opener||$('spacePicker')).focus({preventScroll:true});catalogOpener=null
}
$('communityBack').onclick=closeCommunity;
catalogSearch.oninput=renderCommunityCatalog;
catalog.onclick=e=>{
 const shelf=e.target.closest('[data-shelf]');
 if(shelf){
  catalogMods=shelf.dataset.shelf==='mods';catalogFilter='all';catalogSearch.value='';
  renderCommunityCatalog();$('communityBody').scrollTop=0;return
 }
 const add=e.target.closest('[data-pack-id]');
 if(add){toggleCommunity(add.dataset.packId);return}
 const filter=e.target.closest('[data-catalog-filter]');
 if(filter){catalogFilter=filter.dataset.catalogFilter;renderCommunityCatalog()}
};
catalog.addEventListener('keydown',e=>{
 if(e.key!=='Tab')return;
 const list=all('button:enabled,input:enabled',catalog);
 if(!list.length)return;
 if(e.shiftKey&&document.activeElement===list[0]){e.preventDefault();list.at(-1).focus()}
 else if(!e.shiftKey&&document.activeElement===list.at(-1)){e.preventDefault();list[0].focus()}
});
