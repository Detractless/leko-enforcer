const modBays=['activation','modification','schedule','pass','seal'];
function trayStarter(part){
 return starterParts(undefined,part.dataset.start==='modification')
}

const startLabels={modification:'Mod',activation:'Activation',target:'Target',schedule:'Schedule',penalty:'Penalty',pass:'Pass',seal:'Seal'};
const startBays=['activation','target','schedule','penalty','pass','seal'];
function armLabel(k,mode){
 return startLabels[k]+(mode!=='scheduled'&&mode!=='none'&&k==='schedule'?'<small>Optional</small>':'')
}
function rulePart(mode,icon,name){
 const openings=(mode==='modification'?modBays:startBays).map(k=>'<span class="miniArm">'+armLabel(k,mode)+'</span><span class="miniGap"></span>').join('');
 return '<button class="part wrap starter" data-kind="rule" data-type="leko_rule" data-start="'+mode+'" title="Drag onto the canvas to create a '+name.toLowerCase()+'"><span class="miniHead">'+ico(icon,16)+name+'</span>'+openings+'<span class="miniFoot"></span></button>'
}
function startTools(q){
 const parts=[['target','SquareStack','Target rule'],['modification','SlidersHorizontal','Mod rule']]
  .filter(([,icon,name])=>('new rule start '+name.toLowerCase()).includes(q))
  .map(([type,icon,name])=>rulePart(type,icon,name)).join('');
 function group(id,title,content){
 let open=q||groupsOpen.has(id);return content?'<section class="group"><button class="groupbtn" data-group="'+id+'" data-family="'+id+'" aria-expanded="'+!!open+'"><span class="family"></span><span class="grow">'+title+'</span>'+ico(open?'ChevronUp':'ChevronDown',15)+'</button>'+(open?'<div class="parts">'+content+'</div>':'')+'</section>':''
 }
 return group('rule','Rule',parts)
}
function targetText(b){return b.type==='leko_device'?'Whole device':b.type.endsWith('_apps')?'Apps':'Websites'}
function targetFields(b){
 const pack=spec(b).communityPack;
 return '<span class="partName">'+(pack?packStamp(pack.id)+E(pack.label):targetText(b))+'</span>'+(pack||b.type==='leko_device'?'':fieldsHTML(b))
}
// Only real pieces are serialized. The cutouts belong to the starter's outline.
function starterParts(name,mod=false){
 const NAME=name||defaultRuleName(mod);
 return [{...make('leko_rule',mod?{NAME,RULE_TYPE:'Mod'}:{NAME}),start:'blank'}]
}
function legacyEmpty(type){return type==='leko_no_pass'||type==='leko_no_seal'}
function bayFor(k){
 if(k==='time'||k==='usage')return 'schedule';
 if(k==='guard')return 'target';
 return ['requirement','length','cap'].includes(k)?'pass':k
}
function destination(root,k){
 if(['penalty','pass'].includes(k)&&root.querySelector('[data-bay="'+k+'"]'))return root.querySelector('[data-bay="'+k+'"]');
 const found=root.querySelector('.piece[data-kind="'+k+'"]');
 if(found)return found;
 const bay=root.querySelector('[data-bay="'+bayFor(k)+'"]');
 if(bay)return bay.querySelector('.innerGap')||bay;
 return root.querySelector('.innerGap')||root.querySelector('.piece')
}
function renderStack(o,i){
 const a=o.a,root=document.createElement('div'),inside=isRule(a);
 if(inside)root.dataset.ruleType=modRules(a)?'modification':'target';
 root.className='stack'+(inside?' contains':'');root.dataset.idx=i;
 root.style.left=o.x+'px';root.style.top=o.y+'px';if(o.hidden)root.hidden=true;
 const foot=(j,k)=>'<div class="end '+k+'End" data-end="'+j+'"></div>';
 const innerGap=(k,t)=>'<div class="innerGap" data-inside="'+k+'" title="'+E(t)+'"></div>';
 function piece(j,extra=''){
  const b=a[j],k=kind(b),d=spec(b),header=k==='rule',isIf=k==='guard';
  const label=b.type==='leko_pomodoro'?'Pomodoro':L[k];
  let content;
  if(header){
   const title=E(b.fields.NAME);
   content=(modRules(a)?'<span class="modMark" title="Mod rule">'+ico('SlidersHorizontal',16)+'</span>':'')+'<span class="starterName" data-token="condition" data-key="test">'+title+'</span><span class="grow"></span><button class="ic more" title="Rule options" aria-label="Rule options">'+ico('Ellipsis',18)+'</button>';
   if(b.test)content+='<div class="startCondition"><span>When</span>'+chip('condition',b.test,'data-key="test"')+'</div>'
  }else if(k==='activation'||(k==='penalty'&&!immediate(b))){
   content=connectionBody(b)
  }else if(isIf){
   content='<span class="label">If</span>'+chip('condition',b.test,'data-key="test"',!b.test)+'<span class="label">then</span>'
  }else if(k==='modification'){
   content=modHTML(b)
  }else if(isPass(b)){
   content=passHTML(b,modRules(a))
  }else if(spec(b).group==='legacy'){
   content='<span class="label">Replace retired '+(k==='seal'?'seal':'pass')+'</span>'
  }else if(inside&&['penalty','pass','seal'].includes(k)&&!d.fields.some(f=>f.name)){
   content='<span class="label">'+E(d.label)+'</span>'
  }else{
   const caption=inside&&(k==='seal'||k==='target'||k==='time'&&b.type!=='leko_pomodoro')?'':'<span class="label">'+label+'</span>';
   const prefix=inside&&b.type==='leko_once'?'<span class="label">From</span>':'';
   content='<div class="rowbody">'+caption+prefix+(k==='target'?targetFields(b):fieldsHTML(b))+'</div>'
  }
  const name=header?b.fields.NAME+' · Drag to move this rule':(isPass(b)?passTask(b):d.label)+' · Drag to move or detach';
  const cls='piece'+(header?' head':'')+(header||isIf?' wrap':'')+(isPass(b)?' passPiece':'')+extra;
  return '<div class="'+cls+'" data-row="'+j+'" data-kind="'+k+'" data-type="'+b.type+'" data-bottom="'+Number(!header&&!isIf&&!!d.next)+'" style="--z:'+(200-j)+'" tabindex="0" title="'+E(name)+'">'+content+'</div>'
 }
 function sequence(indices){
  let html='',g=-1,hasPass=false;
  for(const j of indices){
   if(isPass(a[j])){if(hasPass)html+='<div class="passOr" aria-label="Or, user’s choice"><span>Or</span></div>';hasPass=true}
   if(a[j].type==='leko_if')g=j;
   html+=piece(j,g>=0&&j>g?' guarded':'')
  }
  if(g>=0){
   if(indices.at(-1)===g)html+=innerGap('guard','Drag a target here');
   html+=foot(g,'guard')
  }
  return html
 }
 const indices=a.map((_,j)=>j);
 if(!inside){
  root.innerHTML=sequence(indices);return root
 }
 const hints={modification:'Drop a mod here. Dropping another replaces it.',activation:'Drag an activation here',target:'Drag a target here',schedule:modeOf(a)==='manual'?'Optional schedule or usage limit':'Drag a schedule or a usage limit here',penalty:'Drag a penalty here',pass:'Drop a pass here or leave empty for no pass',seal:'Drag a seal here'};
 const bays=modRules(a)?modBays:a.some(b=>b.type==='leko_device')?startBays.filter(k=>k!=='pass'):startBays;
 const missing=missingBays(a);
 let html=piece(0)+'<span class="stateLabel"></span>';
 for(const k of bays){
  html+='<div class="bridge" data-bridge="'+k+'">'+armLabel(k,modeOf(a))+'</div>';
  const children=sequence(indices.filter(j=>j>0&&bayFor(kind(a[j]))===k));
  const lacks=!children&&missing.includes(k);
  html+='<div class="opening" data-bay="'+k+'"'+(children?'':' data-slot="'+k+'"')+(lacks?' data-missing':'')+' role="group" aria-label="'+startLabels[k]+(lacks?', still empty':'')+'" title="'+hints[k]+'">'+children+'</div>'
 }

 root.innerHTML=html+foot(0,'rule');
 root.insertAdjacentHTML('beforeend',stackNotice(a));
 return root
}
function stackNotice(a){
 if(!isRule(a))return '';
 const q=issues(a).filter(msg=>!['Add a mod','Add a target','Choose a penalty','Add a schedule','Add an activation'].includes(msg)&&!msg.startsWith('Choose a pass '));
 if(!q.length&&modeOf(a)==='triggered'&&a[0].uid&&!links().some(edge=>!edge.follows&&edge.to.a===a))
  return '<div class="note">'+ico('Branch',14)+'Connect an Activate rule penalty</div>';
 return q.length?'<div class="note">'+ico('CircleAlert',14)+E(q[0])+(q.length>1?' +'+(q.length-1):'')+'</div>':enforcement.noteFor(a)
}

function render(){
 drawPage();world.replaceChildren(...stacks.map(renderStack));world.insertAdjacentHTML('beforeend',looseHTML());
 drawShapes(world);$('empty').hidden=!!(stacks.some(s=>!s.hidden)||loose.length);boardLimits.measure();view();drawLinks();updateDetails()
}
function view(){({px,py}=boardLimits.keepView({px,py,scale}));boardLimits.drawEdge();minimap.place();world.style.transform='translate('+px+'px,'+py+'px) scale('+scale+')';stage.style.backgroundSize=25*scale+'px '+25*scale+'px';stage.style.backgroundPosition=px+'px '+py+'px';$('percent').textContent=Math.round(scale*100)+'%'}
function revealStack(index){
 const el=world.children[index];if(!el)return;
 const r=el.getBoundingClientRect(),bounds=stage.getBoundingClientRect();
 const beyond=r.right>bounds.right-5||r.left<bounds.left+5||r.top<bounds.top||r.bottom>bounds.bottom;
 if(beyond)center(index)
}
// Where the canvas should sit to show one rule or all of them, beside or below the map if they'd meet.
function fitView(index=null,fit=true){
 const list=all('.stack,[data-free]',world).filter(e=>!e.hidden&&(index==null||+e.dataset.idx===index));
 if(!list.length)return {px:0,py:0,scale:1};
 const boxes=list.map(e=>({l:e.offsetLeft,t:e.offsetTop,r:e.offsetLeft+e.offsetWidth,b:e.offsetTop+e.offsetHeight+(e.querySelector('.note')?30:0)}));
 const l=Math.min(...boxes.map(e=>e.l)),r=Math.max(...boxes.map(e=>e.r)),t=Math.min(...boxes.map(e=>e.t)),b=Math.max(...boxes.map(e=>e.b));
 const place=(wide,top)=>{
  const space=Math.max(80,stage.clientHeight-top-43);
  const z=fit?Math.max(boardLimits.leastZoom(),Math.min(1,(wide-28)/(r-l),space/(b-t))):scale;
  return boardLimits.keepView({px:Math.round((wide-(l+r)*z)/2),py:Math.round(top+(space-(t+b)*z)/2),scale:z})
 };
 const map=minimap.corner(),usual=place(openWidth(),43);
 const meets=v=>map&&boxes.some(e=>e.r*v.scale+v.px>map.left-12&&e.t*v.scale+v.py<map.bottom+12);
 if(!meets(usual))return usual;
 const [best]=[place(map.left-4,43),place(openWidth(),map.bottom+16)].filter(v=>!meets(v)).sort((a,b)=>b.scale-a.scale);
 // Showing everything may shrink further than showing one rule, which has to stay readable.
 return best?.scale>=usual.scale*(index==null?.4:.72)?best:usual
}
function center(index=null,fit=true){({px,py,scale}=fitView(index,fit));view();save()}
function zoom(z,x=openWidth()/2,y=stage.clientHeight/2){z=Math.max(Math.min(scale,boardLimits.leastZoom()),Math.min(2.5,z));px=x-(x-px)*z/scale;py=y-(y-py)*z/scale;scale=z;view();save()}
function partMatches(d,q){
 const terms={leko_activate:'activate another rule trigger link penalty',leko_extend:'extend current restriction',leko_mute:'pause passes',leko_lock:'computer device',leko_logout:'log off sign out computer device',leko_restart:'reboot computer device',leko_shutdown:'turn power off computer device',leko_physical:'exercise reps repetitions pushups pullups',leko_mental:'reading listening watching audio video audiobook podcast learning book flashcards review cards',leko_typing_pass:'characters'}[d.id]||'';
 const tasks=d.passPart?d.fields.filter(x=>x.name==='EXERCISE'||x.name==='ACTIVITY').flatMap(x=>x.values).join(' '):'';
 const keywords=(d.label+' '+d.group+(d.mod?' mods':'')+' '+terms+' '+tasks+' '+(d.mod?.keywords||'')).toLowerCase();
 return keywords.includes(q)||keywords.replace(/[- ]/g,'').includes(q.replace(/[- ]/g,''))
}
function library(){let q=$('search').value.toLowerCase().trim();let list=$('library');
const groups=['activation','target','community','modifications','communityMods','schedule','tokens','penalty','pass','seal'];
list.innerHTML=startTools(q)+groups.map(g=>{
 if(g==='community'||g==='communityMods')return communityGroup(q,g==='communityMods');
 if(g==='tokens')return palette(q);
 let arr=Object.values(specs).filter(d=>d.group===g&&!legacyEmpty(d.id)&&partMatches(d,q));if(!arr.length)return '';let open=q||groupsOpen.has(g);return '<section class="group"><button class="groupbtn" data-group="'+g+'" data-family="'+g+'" aria-expanded="'+!!open+'"><span class="family"></span><span class="grow">'+L[g]+'</span>'+ico(open?'ChevronUp':'ChevronDown',15)+'</button>'+(open?'<div class="parts">'+arr.map(d=>'<button class="part '+(d.mouth?'wrap':'')+'" data-kind="'+(d.prev||'rule')+'" data-type="'+d.id+'" data-top="'+Number(!!d.prev)+'" data-bottom="'+Number(!!d.next)+'" title="'+(d.mod?'Drag onto the Mod slot to add or replace the mod':'Drag onto a rule to add or replace this part')+'">'+ico(glyph(d.id,d.prev),14).replace('class="i"','class="i stamp"')+'<span>'+E(d.label)+'</span>'+ico('GripVertical',15)+'</button>').join('')+'</div>':'')+'</section>'}).join('')||'<div class="empty">No matching parts</div>';drawShapes(list)}
