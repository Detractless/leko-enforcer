const modScopeKey=scope=>scope==='Apps'?'APPS':scope==='Websites'?'SITES':null;
// A mod with scopes lets people choose where it applies. The others already know, so they have no settings;
// social adds "on social media" to the part, and reach only tells the community library which filter they belong to.
const modDefinitions=[
 {id:'leko_grayscale',label:'Grayscale',icon:'Grayscale',effect:'Content is shown in grayscale',scopes:['Whole device','Apps','Websites'],keywords:'greyscale screen color colour monochrome'},
 {id:'leko_hide_likes',label:'Hide likes & hearts',icon:'LikeOff',effect:'Likes and hearts are hidden',social:true,keywords:'reactions social media counts'},
 {id:'leko_hide_comments',label:'Hide comments',icon:'MessageCircle',effect:'Comments are hidden',social:true,keywords:'replies discussion social media'},
 {id:'leko_hide_recommendations',label:'Hide recommendations',icon:'EyeClosed',effect:'Recommended posts and videos are hidden',social:true,keywords:'suggestions feed recommended videos social media'},
 {id:'leko_mod_shorts',label:'Hide short videos',icon:'VideoTask',effect:'Short video feeds are hidden',social:true,reach:['Websites'],keywords:'shorts reels short-form social media tiktok youtube',pack:'hide-short-videos',description:'Cuts out the short videos and leaves the rest alone.',initial:true},
 {id:'leko_mod_followers',label:'Hide follower counts',icon:'EyeClosed',effect:'Follower counts are hidden',social:true,reach:['Websites'],keywords:'metrics subscriptions social media',pack:'hide-follower-counts',description:'I enjoy posting more when I can’t see the numbers.',initial:true},
 {id:'leko_mod_autoplay',label:'Disable autoplay',icon:'Play',effect:'Videos don’t play automatically',reach:['Websites'],keywords:'autoplay playback social media',pack:'disable-autoplay',description:'The next video waits for a click. That little pause is all I needed.'},
 {id:'leko_mod_dim',label:'Dim bright colors',icon:'Sun',effect:'Bright colors are dimmed',scopes:['Apps','Websites','Whole device'],keywords:'brightness glare',pack:'dim-bright-colors',description:'Made this for late nights. Much easier on the eyes.'},
 {id:'leko_mod_badges',label:'Hide notification badges',icon:'CircleSlash',effect:'Notification badges are hidden',reach:['Apps','Websites'],keywords:'unread dots badges',pack:'hide-notification-badges',description:'No more little red dots begging for attention.'}
];
// Parts that no longer exist. Older rules open without them.
const removedParts=['leko_mod_read'];
const modPacks=modDefinitions.filter(d=>d.pack);
const modById=Object.fromEntries(modDefinitions.map(d=>[d.id,d]));
for(const d of modDefinitions){
 const defs=d.scopes?[opt('SCOPE',d.scopes),text('APPS','Discord, Steam'),text('SITES','youtube.com, reddit.com')]:[];
 if(d.pack){
  d.config=d.pack+'.json';d.version='1.0.0';
  d.reach??=d.scopes;d.value=d.social?'Social media':d.reach.join(' · ')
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
 const label='<span class="modName" title="'+E(m.label)+'">'+(m.pack?packStamp(m.id):ico(m.icon,15))+E(m.label)+(m.social?' on social media':'')+'</span>';
 if(!m.scopes)return '<div class="modBody">'+label+'</div>';
 const scope='<button type="button" class="choice" data-choice="SCOPE" aria-haspopup="menu" aria-label="'+E(m.label+' scope, '+f.SCOPE)+'" title="Where this mod applies">'+E(f.SCOPE)+ico('ChevronDown',12)+'</button>';
 const sites=k?chip(k==='APPS'?'apps':'sites',f[k],'data-key="'+k+'"',b.holes?.includes(k)):'';
 return '<div class="modBody">'+label+'<div class="modScope">'+scope+sites+'</div></div>'
}
function modWords(b){
 const f=b.fields,definition=spec(b).mod;
 if(!definition.scopes)return E(definition.effect)+(definition.social?' on social media.':'.');
 const where=f.SCOPE==='Whole device'?'across your entire screen':
  (f.SCOPE==='Apps'?'in ':'on ')+storyNames(f[modScopeKey(f.SCOPE)],'and');
 return E(definition.effect)+' '+where+'.'
}

add('leko_always','schedule','Always on','time',AFTER_TIME);
add('leko_once','schedule','One-time schedule','time',AFTER_TIME,['from',text('START','Today 9 AM'),'to',text('END','Today 5 PM')]);
add('leko_routine','schedule','Routine','time',AFTER_TIME,[text('DAYS','Mon\u{2013}Fri'),text('START','9:00 AM'),'to',text('END','5:00 PM')]);
add('leko_pomodoro','schedule','Pomodoro','time',AFTER_TIME,[...timeField('WORK',25,'WORK_UNIT','Minutes',1),...timeField('BREAK',5,'BREAK_UNIT','Minutes',1),num('CYCLES',4,1,12)]);
add('leko_time_limit','schedule','Time limit','usage',POST,[...timeField('LIMIT_AMOUNT',30,'LIMIT_UNIT','Minutes'),...resetFields,opt('SHARING',['Shared','Separate'])]);
add('leko_session_limit','schedule','Session limit','usage',POST,[num('MAX',3,0),'sessions',...resetFields]);
add('leko_close','penalty','Force close','penalty',['pass','seal']);
add('leko_minimize','penalty','Force minimize','penalty',['pass','seal']);
// Penalties for the computer itself: the name of the part, then what the details say happens.
const devicePenalties={
 leko_lock:['Lock screen','your screen locks'],
 leko_logout:['Log out','you are logged out'],
 leko_restart:['Restart','your computer restarts'],
 leko_shutdown:['Shut down','your computer shuts down']
};
for(const [id,[label]] of Object.entries(devicePenalties))add(id,'penalty',label,'penalty',['pass','seal']);
const onDevice=b=>Object.hasOwn(devicePenalties,b.type);
