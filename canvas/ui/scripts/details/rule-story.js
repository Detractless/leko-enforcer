function ruleStory(o,sources=incomingTriggers(o)){
 const a=o.a,mode=modeOf(a),h=a[0];
 const start=[],timing=[],effect=[],notes=[],other=[],needed=[];
 const say=(b,words)=>storySpan(o,b,words);
 const missing=b=>b.holes?.length;
 const ready=b=>!missing(b)&&spec(b).group!=='legacy'&&!needsActivity(b);
 const getPart=k=>a.find(b=>kind(b)===k&&ready(b));
 const target=getPart('target'),act=activation(a),time=getPart('time'),limit=getPart('usage');
 const penalties=a.filter(b=>kind(b)==='penalty'&&ready(b)),direct=penalties.find(immediate);
 const passes=a.filter(b=>isPass(b)&&ready(b)),seal=getPart('seal');
 const device=target?.type==='leko_device',apps=target?.type.endsWith('_apps');
 const named=r=>storyMark(nameOf(r.a));
 const readyRule=r=>r.a[0].fields.ENABLED!=='Off'&&!issues(r.a).length;
 if(mode==='none')needed.push('how it starts');
 if(mode==='manual')start.push(say(act,'You start this rule manually.'));
 if(mode==='scheduled'){
  const always=time?.type==='leko_always';
  const automatic=limit&&(!time||always)?'This rule starts automatically when you reach your limit.':
   always?'This rule runs continuously.':'This rule starts automatically.';
  start.push(say(act,automatic));
  if(!a.some(b=>['time','usage'].includes(kind(b))))needed.push('when it runs')
 }
 if(mode==='linked'){
  const r=findRule(act.fields.RULE);
  if(r)start.push(say(act,'This rule runs while '+named(r)+' is '+act.fields.STATE.toLowerCase()+'.'));
  else needed.push('which rule to follow')
 }
 if(mode==='triggered'&&!sources.length){
  start.push(say(act,'Another rule must trigger this one.'));
  notes.push('To connect a trigger, add “Activate rule” to another rule’s penalties and choose '+named(o)+'.')
 }
 for(const {from:r,b} of sources){
  const src=r.a.find(item=>kind(item)==='target'&&ready(item));
  const simple=src&&src.type!=='leko_device'&&!r.a.some(item=>kind(item)==='usage')&&!r.a[0].test;
  const origin=mode==='triggered'?say(act,named(r)):storySpan(r,r.a[0],named(r));
  const trigger=readyRule(r)?(mode==='triggered'?' triggers this rule':' can also trigger this rule'):' would trigger this rule';
  const duration=missing(b)?'':' for '+markedLength(b.fields);
  const event=simple?' when you '+storySpan(r,src,targetWords(src)):' if you break that rule';
  start.push(origin+storySpan(r,b,trigger+duration)+event+'.')
 }
 if(time){
  const f=time.fields;
  if(time.type==='leko_once')timing.push(say(time,'It applies once, '+storyWindow(f)+'.'));
  if(time.type==='leko_routine')timing.push(say(time,'It applies '+dayPhrase(f.DAYS)+' '+storyWindow(f)+'.'));
  if(time.type==='leko_pomodoro')timing.push(say(time,'You’ll have '+counted(f.CYCLES,'focus session')+' of '+durationWords(f.WORK,f.WORK_UNIT)+', with a break of '+durationWords(f.BREAK,f.BREAK_UNIT)+' after '+(f.CYCLES===1?'it.':'each one.')))
 }
 if(h.test){
  const clauses=new Map([['Focus is on','while Focus is on'],['Limit reached','once you reach your limit'],['Pass is active','while a pass is active'],['After 9 PM','after 9 PM']]);
  timing.push(say(h,'The rule only applies '+(clauses.get(h.test)||'when “'+E(h.test)+'” is true')+'.'))
 }
 if(limit){
  const f=limit.fields,period=periodWords(f);
  const amount=limit.type==='leko_session_limit'?counted(f.MAX,'session'):durationWords(f.LIMIT_AMOUNT,f.LIMIT_UNIT);
  const multiple=target?.fields.SITES?.includes(',')||target?.fields.APPS?.includes(',');
  const sharing=f.SHARING==='Separate'?' per website':f.SHARING==='Shared'&&multiple?' in total':'';
  timing.push(say(limit,'You get '+storyMark(amount)+sharing+(f.PERIOD==='Custom interval'?' every ':' each ')+period+'.'))
 }
 const modPart=modRules(a)&&a.find(b=>kind(b)==='modification');
 if(modRules(a)){
  if(!modPart)needed.push('which mod to use')
 }else if(!a.some(b=>kind(b)==='target'))needed.push('what it applies to');
 if(!modRules(a)&&device){
  const action={'Lock screen':'lock your screen','Log off':'log you off','Restart':'restart your computer','Shut down':'shut down your computer'}[target.fields.ACTION];
  effect.push(say(target,'When the rule starts, Leko will '+action+'.'))
 }else if(!modRules(a)){
  const actions=[];
  if(direct&&target){
   if(direct.type==='leko_close')actions.push(say(direct,apps?'force-close the app':'close the tab'));
   else if(apps)actions.push(say(direct,'minimize the app so it keeps running in the background'));
   else notes.push('Choose an app to use Force minimize.')
  }
  for(const b of penalties){
   const f=b.fields;
   if(b.type==='leko_activate'){
    const r=findRule(f.RULE);
    if(!r){needed.push('which rule to activate');continue}
    if(readyRule(r))actions.push(say(b,'start '+named(r)+' for '+markedLength(f)))
    else{
     const state=r.a[0].fields.ENABLED!=='Off'?'incomplete':'off';
     other.push(say(b,'This would '+(direct?'also ':'')+'start '+named(r)+' for '+markedLength(f)+', but that rule is '+state+'.'))
    }
   }
   if(b.type==='leko_extend')actions.push(say(b,'extend this restriction by '+penaltyLength(f)));
   if(b.type==='leko_mute'){
    if(passes.length)actions.push(say(b,'disable passes for '+penaltyLength(f)));
    else notes.push('Add a pass before you can pause it.')
   }
  }
  if(!a.some(b=>kind(b)==='penalty'))needed.push('what happens when you break it');
  if(target){
   const when=limit?' after you reach that limit':mode==='manual'&&!time&&!h.test?' while it’s active':time&&mode==='scheduled'&&time.type!=='leko_pomodoro'?'':' while this rule is active';
   const event='If you '+say(target,targetWords(target))+when;
   if(actions.length){
    const split=actions.length>2||direct?.type==='leko_minimize'&&actions.length>1;
    effect.push(event+', Leko will '+(split?actions[0]:inWords(actions))+'.');
    if(split)effect.push('It will also '+inWords(actions.slice(1))+'.')
   }else effect.push('This rule applies when you '+say(target,targetWords(target))+'.')
  }
 }
 if(needed.length)notes.unshift('To finish this rule, choose '+inWords([...new Set(needed)])+'.');
 const blanks=a.flatMap(b=>b.holes||[]).map(k=>(fieldLabels[k]||k).toLowerCase());
 if(blanks.length)notes.push('Fill in the missing '+E(inWords([...new Set(blanks)]))+'.');
 if(a.some(needsActivity))notes.push('Choose an activity to earn a pass.');
 for(const b of a)if(spec(b).group==='legacy'&&['pass','seal'].includes(kind(b)))notes.push('Replace the retired '+kind(b)+' to finish this rule.');
 if(a.filter(isPass).length>3)notes.push('Remove a pass to leave at most three alternatives.');
 if(a.filter(b=>kind(b)==='penalty').length>3)notes.push('Remove a penalty to leave at most three.');
 if(issues(a).includes('Separate limits need multiple websites'))notes.push('Separate limits need at least two websites.');
 const sections=[
  ['activation',start.join(' ')],
  ['timing',timing.join(' ')],
  ['effect',[...effect,...other].join(' ')],
  ['modification',modPart&&ready(modPart)&&say(modPart,modWords(modPart))],
  ['pass',passes.length===1?say(passes[0],passWords(passes[0],modRules(a))):passes.length?'Choose any one of these passes. Each has its own limit.'+passes.map(p=>'<span class="storyPassOption">'+say(p,passWords(p,modRules(a)))+'</span>').join(''):''],
  ['seal',seal&&say(seal,sealWords(seal))],
  ['setup',notes.join(' ')]
 ].filter(([,text])=>text);
 const steps=sections.map(([section,words],i)=>
  '<li data-section="'+section+'"><span class="stepNumber" aria-hidden="true">'+(i+1)+'</span><div class="stepWords">'+words+'</div></li>'
 ).join('');
 return steps?'<ol class="storySteps" role="list">'+steps+'</ol>':''
}

switchReadout(false);
function updateDetails(){
 const o=chosen(),id=idOf(o),a=o?.a||[],h=a[0],name=id?nameOf(a):'Rule details';
 const switched=detailKey!==id;
 if(switched){
  detailKey=id;storyScroll=codeScroll=detailScroll.scrollTop=0;
  clearTrace();resetCopy()
 }
 $('detailTools').hidden=!id;
 if(!id&&showingSource)switchReadout(false);
 const title=$('detailName'),on=!!id&&h.fields.ENABLED==='On';
 if(title.textContent!==name){title.textContent=name;title.title=name}
 ruleSwitch.hidden=!id||modeOf(a)!=='manual';
 if(ruleSwitch.hidden){
  ruleSwitch.removeAttribute('aria-label');ruleSwitch.removeAttribute('title');ruleSwitch.removeAttribute('aria-checked')
 }else{
  ruleSwitch.setAttribute('aria-checked',String(on));
  ruleSwitch.title=(on?'Disable ':'Enable ')+name;
  ruleSwitch.setAttribute('aria-label',ruleSwitch.title)
 }
 const status=$('ruleStatus'),story=$('ruleStory');
 const sources=id?incomingTriggers(o):[];
 const content=id?ruleStory(o,sources):'<p>Select a rule on the canvas to see how it works.</p>';
 if(content!==detailContent){
  clearTrace();if(!showingSource)resetCopy();
  story.innerHTML=content;detailContent=content
 }
 if(showingSource)refreshCode(o);
 enforcement.changed();
 if(!id){status.hidden=true;return}
 writeRuleState(status,o,sources)
}
