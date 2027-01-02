function isPass(b){return !!b&&!!spec(b).passPart}
// The sidebar names the type. On the canvas, the first line is the task.
const mentalGoal=f=>f.ACTIVITY==='Flashcards'?'CARDS':f.ACTIVITY==='Read'&&f.READ_UNIT==='Pages'?'PAGES':'TASK_AMOUNT';
const needsActivity=b=>b.type==='leko_mental'&&b.fields.ACTIVITY==='Choose activity';
function passUnit(b,key){
 const f=b.fields,n=f[key],one=n===1&&!b.holes?.includes(key);
 if(key==='REPS'){
  const exercise=f.EXERCISE.toLowerCase();
  return one?exercise.replace(/s$/,''):exercise
 }
 const base={PAGES:'page',CARDS:'flashcard',TASK_AMOUNT:unitWord(f.ACTIVITY==='Read'&&f.READ_UNIT!=='Pages'?f.READ_UNIT:f.TASK_UNIT||'Minutes'),ACCESS_AMOUNT:f.DURATION==='Rest of day'?'minute':unitWord(f.DURATION||'Minutes'),COUNT:'use',INTERVAL:f.FREQUENCY==='Unlimited'?'day':intervalUnit(f),CHARACTERS:'character',WAIT_AMOUNT:unitWord(f.WAIT_UNIT||'Seconds')}[key];
 return base+(one?'':'s')
}
function passTask(b){
 const f=b.fields;
 switch(b.type){
  case 'leko_physical':return 'Do '+f.REPS+' '+passUnit(b,'REPS');
  case 'leko_mental':{
   if(needsActivity(b))return 'Choose a new activity';
   const goal=mentalGoal(f),amount=f[goal]+' '+passUnit(b,goal);
   if(goal==='CARDS')return 'Review '+amount;
   return f.ACTIVITY+(goal==='TASK_AMOUNT'?' for ':' ')+amount
  }
  case 'leko_countdown_pass':return 'Wait '+durationWords(f.WAIT_AMOUNT,f.WAIT_UNIT);
  case 'leko_typing_pass':return 'Type '+f.CHARACTERS+' '+passUnit(b,'CHARACTERS');
  case 'leko_engagement':return 'Use '+f.TARGETS+' for '+durationWords(f.WAIT_AMOUNT,f.WAIT_UNIT)
 }
}
function passLabel(b){
 const f=b.fields;
 return passTask(b)+' · Access for '+accessWords(f)+' · '+(f.FREQUENCY==='Unlimited'?'Unlimited uses':useWords(f))
}
function passHTML(b,mod=false){
 const f=b.fields;
 const value=k=>{
  const type=ft(spec(b).fields.find(x=>x.name===k));
  return chip(type,f[k],'data-key="'+k+'"',b.holes?.includes(k))
 };
 const option=(k,body)=>'<button class="choice" aria-haspopup="menu" aria-label="'+E(fieldLabels[k]+': '+f[k])+'" title="'+E(fieldLabels[k])+'" data-choice="'+k+'">'+body+ico('ChevronDown',12)+'</button>';
 const unit=k=>'<span data-unit="'+k+'">'+E(passUnit(b,k))+'</span>';
 const amount=k=>value(k)+unit(k);
 const line=body=>'<div class="passLine">'+body+'</div>';
 let task='',icon=glyph(b.type,'pass');
 switch(b.type){
  case 'leko_physical':
   task='Do '+value('REPS')+option('EXERCISE',unit('REPS'));
   break;
  case 'leko_mental':{
   icon=({Listen:'AudioTask',Watch:'VideoTask',Flashcards:'Flashcards'})[f.ACTIVITY]||'ReadTask';
   const activity=option('ACTIVITY',E(f.ACTIVITY)),key=mentalGoal(f);
   if(needsActivity(b))task=activity;
   else if(key==='CARDS')task=activity+'<span class="times" aria-label="Count">×</span>'+value(key);
   else task=activity+(key==='TASK_AMOUNT'?' for ':' ')+value(key)+(f.ACTIVITY==='Read'?option('READ_UNIT',unit(key)):option('TASK_UNIT',unit(key)));
   break
  }
  case 'leko_countdown_pass':task='Wait '+value('WAIT_AMOUNT')+option('WAIT_UNIT',unit('WAIT_AMOUNT'));break;
  case 'leko_typing_pass':task='Type '+amount('CHARACTERS');break;
  case 'leko_engagement':task='Use '+value('TARGETS')+' for '+value('WAIT_AMOUNT')+option('WAIT_UNIT',unit('WAIT_AMOUNT'));break
 }
 const first='<div class="passTitle passLine">'+ico(icon,17)+'<div class="taskWords">'+task+'</div></div>';
 const reward=line((mod?'Pause mod for ':'Allow access for ')+(f.DURATION==='Rest of day'?option('DURATION','the rest of today'):value('ACCESS_AMOUNT')+option('DURATION',unit('ACCESS_AMOUNT'))));
 const frequency=line(f.FREQUENCY==='Unlimited'?option('FREQUENCY','Unlimited')+' uses':'Up to '+amount('COUNT')+' per '+value('INTERVAL')+option('FREQUENCY',unit('INTERVAL')));
 return '<div class="passBody">'+first+reward+frequency+'</div>'
}
function hiddenPassFields(b){
 const f=b.fields,hidden=[];
 if(f.DURATION==='Rest of day')hidden.push('ACCESS_AMOUNT');
 if(f.FREQUENCY==='Unlimited')hidden.push('COUNT','INTERVAL');
 if(b.type==='leko_mental')for(const key of ['PAGES','TASK_AMOUNT','CARDS']){
  if(needsActivity(b)||key!==mentalGoal(f))hidden.push(key)
 }
 return hidden
}
function applyChoice(b,key,v){
 commit(()=>{
  if(key==='SCOPE'&&spec(b).mod){
   if(v!==b.fields.SCOPE){
    b.fields=make(b.type,{SCOPE:v}).fields;
    delete b.holes
   }
  }else b.fields[key]=v;
  if(key==='ACTIVITY')delete b.fields.PRACTICE;
  if(b.holes){
   const hidden=isPass(b)?hiddenPassFields(b):kind(b)==='usage'&&b.fields.PERIOD!=='Custom interval'?['RESET_AMOUNT']:[];
   b.holes=b.holes.filter(k=>!hidden.includes(k));
   if(!b.holes.length)delete b.holes
  }
 });
 if(isPass(b)||spec(b).mod)revealStack(stacks.findIndex(s=>s.a.includes(b)))
}

function upgrade(a){
 for(let j=a.length-1;j>=0;j--)if(removedParts.includes(a[j].type))a.splice(j,1);
 const h=a[0];
 if(isRule(a))normalizeModTitle(h.fields);
 if(isRule(a)&&a[1]?.type==='leko_if'){const old=a.splice(1,1)[0];if(old.test)h.test=old.test}
 // Populate new time units and migrate numeric fields from previous workspaces.
 for(const b of a){
  if(spec(b).mod){
   // Most mods used to ask where they apply.
   if(b.fields.SCOPE&&!spec(b).mod.scopes)b.fields=make(b.type,b.fields).fields;
   if(b.holes)b.holes=b.holes.filter(k=>k===modScopeKey(b.fields.SCOPE));
   if(!b.holes?.length)delete b.holes;
   continue
  }
  // Exercises used to have a typed name. make() drops it and picks a listed exercise.
  if(Object.hasOwn(b.fields,'MOVEMENT')){
   b.fields=make(b.type,b.fields).fields;
   if(b.holes)b.holes=b.holes.filter(k=>k!=='MOVEMENT')
  }
  if(spec(b).fields.some(f=>f.name&&!Object.hasOwn(b.fields,f.name))||Object.keys(fieldAliases(b.type)).some(k=>Object.hasOwn(b.fields,k))){
   b.fields=make(b.type,b.fields).fields
  }
  if(b.holes?.length){b.holes=migrateHoles(b.type,b.holes);if(isPass(b))b.holes=b.holes.filter(k=>!hiddenPassFields(b).includes(k));if(!b.holes.length)delete b.holes}
 }
 if(isRule(a))for(let j=a.length-1;j>0;j--)if(legacyEmpty(a[j].type))a.splice(j,1);
 // Whole device used to hold its own action, which is now a penalty.
 const whole=a.find(b=>b.type==='leko_device'&&b.fields.ACTION);
 if(whole){
  const type={'Lock screen':'leko_lock','Log off':'leko_logout',Restart:'leko_restart','Shut down':'leko_shutdown'}[whole.fields.ACTION];
  delete whole.fields.ACTION;
  if(type&&!a.some(b=>kind(b)==='penalty')){a.push(make(type));a.sort((x,y)=>order.indexOf(kind(x))-order.indexOf(kind(y)))}
 }
 // Import old Earn + task + duration + cap sequences; new passes are flat.
 for(let i=0;i<a.length;i++){
  const wrapper=a[i].type==='leko_earn';
  const trigger=wrapper?a[i+1]:a[i];
  const hasTrigger=isPass(trigger)||trigger?.type==='leko_verifier_pass';
  if(!hasTrigger){
   if(wrapper&&isRule(a)){a.splice(i,1);i--}
   continue
  }
  let end=i+(wrapper?2:1);
  while(end<a.length&&sub(a[end]))end++;
  if(!wrapper&&end===i+1)continue;
  const fields={...trigger.fields},holes=new Set(trigger.holes||[]);
  for(const p of a.slice(i,end)){
   if(p.type==='leko_rest_day')fields.DURATION='Rest of day';
   if(p.type==='leko_unlimited')fields.FREQUENCY='Unlimited';
   if(p.type==='leko_timed'){fields.DURATION='Minutes';fields[isPass(trigger)?'ACCESS_AMOUNT':'MINUTES']=p.fields.MINUTES}
   if(p.type==='leko_limited'){fields.FREQUENCY='Per day';fields.COUNT=p.fields.COUNT}
   for(const k of migrateHoles(trigger.type,p.holes))holes.add(k)
  }
  const result=make(trigger.type,fields);
  if(isPass(result))for(const k of hiddenPassFields(result))holes.delete(k);
  if(holes.size)result.holes=[...holes];
  a.splice(i,end-i,result)
 }
 return a
}
