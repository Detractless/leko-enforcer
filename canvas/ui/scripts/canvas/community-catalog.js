const catalog=$('communityCatalog'),catalogList=$('communityList'),catalogSearch=$('communitySearch');
let catalogFilter='all',catalogMods=false,changedShelf=false;
function installedCommunity(mod=false){
 const ids=mod?prefs.communityMods:prefs.community;
 if(!Array.isArray(ids))return mod?modPacks.filter(d=>d.initial).map(d=>d.id):initialCommunity;
 return ids.filter(id=>mod?modPacks.some(d=>d.id===id):Object.hasOwn(communityById,id))
}
function communityMatches(p,q){
 const query=q.toLowerCase().trim();
 const text=[p.label,p.description,p.value,p.keywords,packSharing[p.id].by,p.pack?'community modifications mods':communityScope(p)+' community targets'].join(' ').toLowerCase();
 return text.includes(query)||query.split(/\s+/).every(word=>text.includes(word))
}
function communityPart(p){
 const d=specs[p.id];
 return '<button class="part communityPart" data-kind="'+d.prev+'" data-type="'+p.id+'" data-top="1" data-bottom="1" title="'+E(d.label+' · '+(p.pack?'Drag onto the Mod slot to add or replace the mod':communityScope(p)+' · Drag onto a Target opening'))+'">'+packStamp(p.id)+'<span>'+E(p.label)+'</span>'+ico('GripVertical',15)+'</button>'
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
  if(catalogMods)return p.reach.includes(catalogFilter==='apps'?'Apps':'Websites');
  return catalogFilter==='apps'?p.scope==='apps':p.scope!=='apps'
 });
 catalogList.innerHTML=packs.length?packs.map(p=>{
  return '<article class="communityCard" data-pack="'+p.id+'">'+
   '<div class="packTop">'+packIcon(p.id)+'<div class="packName"><strong>'+E(p.label)+'</strong>'+packAuthor(p.id)+'</div>'+
   (added.has(p.id)?'<span class="packHas" title="Added">'+ico('Check',14)+'<span>Added</span></span>':'')+
   '<button type="button" class="packView" data-view-pack="'+p.id+'" aria-label="View '+E(p.label)+'">View</button></div>'+
   '<p>'+E(p.description)+'</p><div class="packContents">'+E(p.value)+'</div></article>'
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
 refreshPackAdd()
}
function startCommunity(){
 closePack();
 catalogFilter='all';catalogSearch.value='';catalogMods=modRules(chosen()?.a);changedShelf=false;
 renderCommunityCatalog();
 $('communityBody').scrollTop=0
}
// Show what was just added or removed, back in the parts list.
function settleShelf(){
 if(!changedShelf)return;
 $('search').value='';library();
 $('library').querySelector('[data-group="'+changedShelf+'"]')?.scrollIntoView({block:'nearest'})
}
catalogSearch.oninput=()=>{closePack();renderCommunityCatalog()};
catalog.onclick=e=>{
 const view=e.target.closest('[data-view-pack]');
 if(view){openPack(view.dataset.viewPack);return}
 if(e.target.closest('[data-close-pack]')){closePack(true);return}
 const shelf=e.target.closest('[data-shelf]');
 if(shelf){
  closePack();
  catalogMods=shelf.dataset.shelf==='mods';catalogFilter='all';catalogSearch.value='';
  renderCommunityCatalog();$('communityBody').scrollTop=0;return
 }
 const add=e.target.closest('[data-pack-id]');
 if(add){toggleCommunity(add.dataset.packId);return}
 const filter=e.target.closest('[data-catalog-filter]');
 if(filter){catalogFilter=filter.dataset.catalogFilter;renderCommunityCatalog()}
};