const modScopeKey=scope=>scope==='Apps'?'APPS':scope==='Websites'?'SITES':null;
const modDefinitions=[
 {id:'leko_grayscale',label:'Grayscale',icon:'Grayscale',effect:'show content in grayscale',scopes:['Whole device','Apps','Websites'],keywords:'greyscale screen color colour monochrome'},
 {id:'leko_hide_likes',label:'Hide likes & hearts',icon:'LikeOff',effect:'hide likes and hearts',scopes:['Social media','Websites'],keywords:'reactions social media counts'},
 {id:'leko_hide_comments',label:'Hide comments',icon:'MessageCircle',effect:'hide comments',scopes:['Social media','Websites'],keywords:'replies discussion'},
 {id:'leko_hide_recommendations',label:'Hide recommendations',icon:'EyeClosed',effect:'hide recommended posts and videos',scopes:['Social media','Websites'],keywords:'suggestions feed recommended videos'},
 {id:'leko_mod_shorts',label:'Hide short videos',icon:'VideoTask',effect:'hide short video feeds',scopes:['Social media','Websites'],keywords:'shorts reels short-form',pack:'hide-short-videos',description:'Remove short video feeds from supported social platforms.',initial:true},
 {id:'leko_mod_followers',label:'Hide follower counts',icon:'EyeClosed',effect:'hide follower counts',scopes:['Social media','Websites'],keywords:'metrics subscriptions',pack:'hide-follower-counts',description:'Hide public follower and subscriber totals on supported profiles.',initial:true},
 {id:'leko_mod_read',label:'Reader view',icon:'ReadTask',effect:'show articles in reader view',scopes:['Websites'],sites:'medium.com, substack.com',keywords:'article clean page reading',pack:'reader-view',description:'Simplify article pages by hiding sidebars and related links.'},
 {id:'leko_mod_autoplay',label:'Disable autoplay',icon:'Play',effect:'stop videos from playing automatically',scopes:['Websites','Social media'],sites:'youtube.com, netflix.com',keywords:'autoplay playback',pack:'disable-autoplay',description:'Require a click to start the next video on supported sites.'},
 {id:'leko_mod_dim',label:'Dim bright colors',icon:'Sun',effect:'dim bright colors',scopes:['Apps','Websites','Whole device'],keywords:'brightness glare',pack:'dim-bright-colors',description:'Soften bright colors in selected apps, on websites or across the entire screen.'},
 {id:'leko_mod_badges',label:'Hide notification badges',icon:'CircleSlash',effect:'hide notification badges',scopes:['Apps','Websites'],keywords:'unread dots badges',pack:'hide-notification-badges',description:'Remove unread counts and attention dots from selected apps or sites.'}
];
const modPacks=modDefinitions.filter(d=>d.pack);
const modById=Object.fromEntries(modDefinitions.map(d=>[d.id,d]));
for(const d of modDefinitions){
 const defs=[opt('SCOPE',d.scopes)];
 if(d.scopes.includes('Apps'))defs.push(text('APPS','Discord, Steam'));
 if(d.scopes.includes('Websites'))defs.push(text('SITES',d.sites||'youtube.com, reddit.com'));
 if(d.pack){
  d.config=d.pack+'.json';d.version='1.0.0';
  d.value=d.scopes.join(' · ');d.scope=d.scopes.includes('Apps')?'apps':'sites';
 }
 add(d.id,d.pack?'communityMods':'modifications',d.label,'modification',T,defs);
 specs[d.id].mod=d
}
function prepareMod(b,original){
 const d=specs[b.type].mod,f=b.fields,which=modScopeKey(f.SCOPE);
 for(const name of ['APPS','SITES'])if(name!==which)delete f[name];
 if(d.pack){
  const pinned={LIBRARY_ID:d.id,VERSION:d.version,CONFIG:d.config};
  for(const [key,value] of Object.entries(pinned)){
   if(original[key]!=null&&original[key]!==value)throw Error('Unsupported mod configuration.');
   f[key]=value
  }
 }
 return b
}
function modHTML(b){
 const m=spec(b).mod,f=b.fields,k=modScopeKey(f.SCOPE);
 const title=m.pack?m.config+' · v'+m.version:m.label;
 const label='<span class="modName" title="'+E(title)+'">'+ico(m.icon,15)+E(m.label)+'</span>';
 const scope=m.scopes.length>1?'<button type="button" class="choice" data-choice="SCOPE" aria-haspopup="menu" aria-label="'+E(m.label+' scope, '+f.SCOPE)+'" title="Where this mod applies">'+E(f.SCOPE)+ico('ChevronDown',12)+'</button>':'<span>'+E(f.SCOPE)+'</span>';
 const sites=k?chip(k==='APPS'?'apps':'sites',f[k],'data-key="'+k+'"',b.holes?.includes(k)):'';
 return '<div class="modBody">'+label+'<div class="modScope">'+scope+sites+'</div></div>'
}
function modWords(b){
 const f=b.fields,definition=spec(b).mod;
 const where=f.SCOPE==='Whole device'?'across your entire screen':f.SCOPE==='Social media'?'on supported social media sites':
  (f.SCOPE==='Apps'?'in ':'on ')+storyNames(f[modScopeKey(f.SCOPE)],'and');
 return 'Leko will '+storyMark(definition.effect)+' '+where+'.'
}

add('leko_always','schedule','Always on','time',AFTER_TIME);
add('leko_once','schedule','One-time schedule','time',AFTER_TIME,['from',text('START','Today 9 AM'),'to',text('END','Today 5 PM')]);
add('leko_routine','schedule','Routine','time',AFTER_TIME,[text('DAYS','Mon\u{2013}Fri'),text('START','9:00 AM'),'to',text('END','5:00 PM')]);
add('leko_pomodoro','schedule','Pomodoro','time',AFTER_TIME,[...timeField('WORK',25,'WORK_UNIT','Minutes',1),...timeField('BREAK',5,'BREAK_UNIT','Minutes',1),num('CYCLES',4,1,12)]);
add('leko_time_limit','schedule','Time limit','usage',POST,[...timeField('LIMIT_AMOUNT',30,'LIMIT_UNIT','Minutes'),...resetFields,opt('SHARING',['Shared','Separate'])]);
add('leko_session_limit','schedule','Session limit','usage',POST,[num('MAX',3,0),'sessions',...resetFields]);
add('leko_close','penalty','Force close','penalty',['pass','seal']);
add('leko_minimize','penalty','Force minimize','penalty',['pass','seal']);
