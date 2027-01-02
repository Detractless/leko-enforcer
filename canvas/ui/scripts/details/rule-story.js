function ruleStory(o,sources=incomingTriggers(o)){
 const a=o.a,mode=modeOf(a),h=a[0];
 const start=[],timing=[],effect=[],notes=[],other=[],needed=[];
 const say=(b,words)=>storySpan(o,b,words);
 // What isn't set yet, with the part or the opening on the canvas where it belongs.
 const need=(words,spot)=>{if(!needed.some(n=>n.words===words))needed.push({words,spot})};
 const missing=b=>b.holes?.length;
 const ready=b=>!missing(b)&&spec(b).group!=='legacy'&&!needsActivity(b);
 const getPart=k=>a.find(b=>kind(b)===k&&ready(b));
 const target=getPart('target'),act=activation(a),time=getPart('time'),limit=getPart('usage');
 const penalties=a.filter(b=>kind(b)==='penalty'&&ready(b)),direct=penalties.find(immediate);
 const passes=a.filter(b=>isPass(b)&&ready(b)),seal=getPart('seal');
 const device=target?.type==='leko_device',apps=target?.type.endsWith('_apps');
 const named=r=>storyMark(nameOf(r.a));
 const readyRule=r=>!switchedOff(r.a)&&!issues(r.a).length;
 if(mode==='none')need('how it starts','activation');
 const hours=time?.type==='leko_once'?'once, '+storyWindow(time.fields):
  time?.type==='leko_routine'?dayPhrase(time.fields.DAYS)+' '+storyWindow(time.fields):'';
 if(mode==='manual')start.push(say(act,'Starts when you turn it on.'));
 if(mode==='scheduled'){
  const always=time?.type==='leko_always';
  if(hours)start.push(say(act,'Runs by itself')+' '+say(time,hours)+'.');
  else start.push(say(act,limit&&(!time||always)?'Starts when you reach your limit.':always?'Runs all the time.':'Runs by itself.'));
  if(!a.some(b=>['time','usage'].includes(kind(b))))need('when it runs','schedule')
 }
 if(mode==='linked'){
  const r=findRule(act.fields.RULE);
  if(r)start.push(say(act,'Runs while '+named(r)+' is '+act.fields.STATE.toLowerCase()+'.'));
  else need('which rule to follow',act)
 }
 if(mode==='triggered'&&!sources.length){
  start.push(say(act,'Runs when another rule triggers it.'));
  notes.push(say(act,'No other rule has an “Activate rule” penalty for this one yet.'))
 }
 for(const {from:r,b} of sources){
  const src=r.a.find(item=>kind(item)==='target'&&ready(item));
  const simple=src&&src.type!=='leko_device'&&!r.a.some(item=>kind(item)==='usage')&&!r.a[0].test;
  const origin=mode==='triggered'?say(act,named(r)):storySpan(r,r.a[0],named(r));
  const trigger=readyRule(r)?(mode==='triggered'?' triggers this rule':' can also trigger this rule'):' would trigger this rule';
  const duration=missing(b)?'':' for '+wholeLength(b.fields);
  const event=simple?' when you '+storySpan(r,src,targetWords(src)):' if you break that rule';
  start.push(origin+storySpan(r,b,trigger+duration)+event+'.')
 }
 if(time){
  const f=time.fields;
  if(hours&&mode!=='scheduled')timing.push(say(time,'Only applies '+hours+'.'));
  if(time.type==='leko_pomodoro')timing.push(say(time,counted(f.CYCLES,'focus session')+' of '+durationWords(f.WORK,f.WORK_UNIT)+(f.CYCLES===1?', then a break of ':', with a break of ')+durationWords(f.BREAK,f.BREAK_UNIT)+(f.CYCLES===1?'.':' after each.')))
 }
 if(h.test){
  const clauses=new Map([['Focus is on','while Focus is on'],['Limit reached','once you reach your limit'],['Pass is active','while a pass is active'],['After 9 PM','after 9 PM']]);
  timing.push(say(h,'Only applies '+(clauses.get(h.test)||'when “'+E(h.test)+'” is true')+'.'))
 }
 if(limit){
  const f=limit.fields,period=periodWords(f);
  const amount=limit.type==='leko_session_limit'?counted(f.MAX,'session'):durationWords(f.LIMIT_AMOUNT,f.LIMIT_UNIT);
  const multiple=target?.fields.SITES?.includes(',')||target?.fields.APPS?.includes(',');
  const sharing=f.SHARING==='Separate'?' per website':f.SHARING==='Shared'&&multiple?' in total':'';
  timing.push(say(limit,'You get '+E(amount)+sharing+(f.PERIOD==='Custom interval'?' every ':' each ')+period+'.'))
 }
 const modPart=modRules(a)&&a.find(b=>kind(b)==='modification');
 if(modRules(a)){
  if(!modPart)need('which mod to use','modification')
 }else if(!a.some(b=>kind(b)==='target'))need('what it applies to','target');
 if(!modRules(a)&&device){
  if(direct)effect.push('When the rule starts, '+say(direct,devicePenalties[direct.type][1])+'.');
  else need('what happens when it starts','penalty')
 }else if(!modRules(a)){
  const actions=[];
  if(direct&&target){
   if(onDevice(direct))actions.push(say(direct,devicePenalties[direct.type][1]));
   else if(direct.type==='leko_close')actions.push(say(direct,apps?'the app force-closes':'the tab closes'));
   else if(apps)actions.push(say(direct,'the app minimizes'));
   else notes.push(say(direct,'Force minimize only works on apps.'))
  }
  for(const b of penalties){
   const f=b.fields;
   if(b.type==='leko_activate'){
    const r=findRule(f.RULE);
    if(!r){need('which rule to activate',b);continue}
    if(readyRule(r))actions.push(say(b,named(r)+' starts for '+wholeLength(f)))
    else{
     const state=switchedOff(r.a)?'off':'incomplete';
     other.push(say(b,named(r)+' would '+(direct?'also ':'')+'start for '+wholeLength(f)+', but it’s '+state+'.'))
    }
   }
   if(b.type==='leko_extend')actions.push(say(b,'this restriction lasts '+penaltyLength(f)+' longer'));
   if(b.type==='leko_mute'){
    if(passes.length)actions.push(say(b,'passes are disabled for '+penaltyLength(f)));
    else notes.push(say(b,'There is no pass to disable yet.'))
   }
  }
  if(!a.some(b=>kind(b)==='penalty'))need('what happens when you break it','penalty');
  if(target){
   const when=limit?' after that':time?.type==='leko_pomodoro'?' while it’s active':'';
   const event='If you '+say(target,targetWords(target))+when;
   if(actions.length){
    const split=actions.length>2;
    effect.push(event+', '+(split?actions[0]:inWords(actions))+'.');
    if(split)effect.push('Also, '+inWords(actions.slice(1))+'.')
   }else effect.push('Applies when you '+say(target,targetWords(target))+'.')
  }
 }
 const lone=needed.length===1?' isn’t set yet.':'';
 if(needed.length)notes.unshift(inWords(needed.map(({words,spot},i)=>say(spot,(i?words:words[0].toUpperCase()+words.slice(1))+lone)))+(lone?'':' aren’t set yet.'));
 const blanks=new Map(a.flatMap(b=>(b.holes||[]).map(k=>[(fieldLabels[k]||k).toLowerCase(),b])));
 if(blanks.size)notes.push('Still empty: '+inWords([...blanks].map(([label,b])=>say(b,E(label))))+'.');
 const idle=a.find(needsActivity);
 if(idle)notes.push(say(idle,'The activity that earns a pass isn’t set yet.'));
 for(const b of a)if(spec(b).group==='legacy'&&['pass','seal'].includes(kind(b)))notes.push(say(b,'This rule can’t start with a retired '+kind(b)+'.'));
 // One too many: point at the first part that is over.
 const extraPass=a.filter(isPass)[3],extraPenalty=a.filter(b=>kind(b)==='penalty')[3],extraMod=a.filter(b=>kind(b)==='modification')[1];
 if(extraPass)notes.push(say(extraPass,'A rule can have at most three passes.'));
 if(extraPenalty)notes.push(say(extraPenalty,'A rule can have at most three penalties.'));
 if(issues(a).includes('Separate limits need multiple websites'))notes.push(say(a.find(b=>b.fields.SHARING==='Separate'),'Separate limits need at least two websites.'));
 if(modRules(a)&&extraMod)notes.push(say(extraMod,'A rule can have only one mod.'));
 if(issues(a).length&&!notes.length)notes.push(E(issues(a)[0].replace(/\.$/,''))+'.');
 // A rule that waits for another one does nothing until that one is activated too, so name it.
 const starters=mode==='linked'?[findRule(act.fields.RULE)].filter(Boolean):mode==='triggered'?[...new Set(sources.map(s=>s.from))]:[];
 if(lekoBridge.inWindow&&starters.length&&!starters.some(r=>enforcement.holds(idOf(r)))){
  const [r]=starters,until=starters.length>1?
   'until one of the rules that trigger it, '+inWords(starters.map(s=>storySpan(s,s.a[0],named(s))),'or')+', is activated.':
   storySpan(r,r.a[0],'until the rule '+(mode==='linked'?'it follows':'that triggers it')+', '+named(r)+', is activated.');
  notes.push(say(act,'This rule can’t start')+' '+until)
 }
 // Gold is for what the person can fix. A part the app itself can't do yet only gets a plain
 // sentence, never a reason that sounds like a mistake in the rule.
 const stops=enforcement.missingParts(o).map(m=>m.part==='condition'?say(h,'This condition isn’t available yet.'):
  say(a.find(b=>b.type===m.part),/ yet\.$/.test(m.why)?storyMark(m.name)+' isn’t available yet.':storyMark(m.name)+' '+E(m.why)));
 const sections=[
  ['activation',start.join(' ')],
  ['timing',timing.join(' ')],
  ['effect',[...effect,...other].join(' ')],
  ['modification',modPart&&ready(modPart)&&say(modPart,modWords(modPart))],
  ['pass',passes.length===1?say(passes[0],passWords(passes[0],modRules(a))):passes.length?'Any one of these passes is enough:'+passes.map(p=>'<span class="storyPassOption">'+say(p,passWords(p,modRules(a)))+'</span>').join(''):''],
  ['seal',seal&&say(seal,sealWords(seal))],
  ['setup',notes.join(' ')],
  ['blocked',stops.join(' ')]
 ].filter(([,text])=>text);
 const steps=sections.map(([section,words],i)=>
  '<li data-section="'+section+'"><span class="stepNumber" aria-hidden="true">'+(i+1)+'</span><div class="stepWords">'+words+'</div></li>'
 ).join('');
 return steps?'<ol class="storySteps" role="list">'+steps+'</ol>':''
}

function updateDetails(){
 const o=chosen(),id=idOf(o),a=o?.a||[],name=id?nameOf(a):'Rule details';
 const switched=detailKey!==id;
 if(switched){
  detailKey=id;detailScroll.scrollTop=0;clearTrace()
 }
 const title=$('detailName');
 if(title.textContent!==name){title.textContent=name;title.title=name}
 drawRuleSwitch(o,switched);
 const status=$('ruleStatus'),story=$('ruleStory');
 const sources=id?incomingTriggers(o):[];
 const content=id?ruleStory(o,sources):'<p>Select a rule to see how it works.</p>';
 if(content!==detailContent){
  clearTrace();story.innerHTML=content;detailContent=content
 }
 enforcement.changed();markStates();minimap.refresh();
 if(!id){status.hidden=true;return}
 writeRuleState(status,o)
}
