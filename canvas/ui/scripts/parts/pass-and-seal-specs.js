const durationFields=(n,hours=false)=>[num('DELAY',n,1),opt('UNIT',unitsFrom(hours?'Hours':'Minutes'))];
add('leko_activate','penalty','Activate rule','penalty',POST,[text('RULE',''),...durationFields(30)]);
add('leko_extend','penalty','Extend restriction','penalty',POST,durationFields(15));
add('leko_mute','penalty','Disable passes','penalty',POST,durationFields(2,true));
add('leko_no_pass','pass','No pass','pass','seal');
// One pass carries its condition, duration and daily use limit together.
function passPart(suffix,label,condition=[]){
 const d='leko_'+suffix;
 add(d,'pass',label,'pass','seal',[
  ...condition,opt('DURATION',[...unitsFrom('Minutes'),'Rest of day']),num('ACCESS_AMOUNT',10,1),
  opt('FREQUENCY',['Per day','Per hour','Per minute','Per second','Unlimited']),num('COUNT',2,1),num('INTERVAL',1,1)
 ]);
 specs[d].passPart=true
}
passPart('physical','Physical pass',[
 opt('EXERCISE',['Push-ups','Pull-ups','Squats','Sit-ups','Lunges','Jumping jacks','Custom exercise']),
 num('REPS',10,1),text('MOVEMENT','calf raises')
]);
passPart('mental','Mental pass',[
 opt('ACTIVITY',['Read','Listen','Watch','Flashcards']),
 opt('READ_UNIT',['Pages',...unitsFrom('Minutes')]),num('PAGES',5,1),...timeField('TASK_AMOUNT',15,'TASK_UNIT','Minutes',1),num('CARDS',20,1)
]);
passPart('countdown_pass','Countdown pass',timeField('WAIT_AMOUNT',60,'WAIT_UNIT','Seconds',1));
passPart('typing_pass','Typing pass',[num('CHARACTERS',100,1)]);
passPart('engagement','Engagement pass',[text('TARGETS','Study app'),...timeField('WAIT_AMOUNT',600,'WAIT_UNIT','Seconds',1)]);
// Read old workspaces without offering the retired parts in the library.
add('leko_earn','legacy','Incomplete pass','pass','seal');
add('leko_verifier_pass','legacy','Retired pass','pass','seal',[text('VERIFIER','Add-on name'),opt('DURATION',['Minutes','Rest of day']),num('MINUTES',10,1),opt('FREQUENCY',['Per day','Unlimited']),num('COUNT',2,1)]);
add('leko_timed','legacy','Pass duration','length','cap',[num('MINUTES',10,1)]);
add('leko_rest_day','legacy','Rest of day','length','cap');
add('leko_limited','legacy','Daily limit','cap',null,[num('COUNT',2,1)]);
add('leko_unlimited','legacy','Unlimited','cap',null);

const seal=(id,label,fields=[])=>add('leko_'+id,'seal',label,'seal',null,fields);
seal('no_seal','No seal');seal('countdown_seal','Countdown seal',timeField('WAIT_AMOUNT',3600,'WAIT_UNIT','Seconds'));seal('queued','Queued delay seal',timeField('WAIT_AMOUNT',3600,'WAIT_UNIT','Seconds'));seal('typing_seal','Typing seal',[opt('MODE',['Random text','Exact text']),num('LENGTH',100,1),'chars']);seal('window_seal','Edit window seal',[text('DAYS','Sunday'),text('START','9 AM'),'to',text('END','10 AM')]);seal('active_seal','Active schedule seal',timeField('BUFFER',15,'BUFFER_UNIT','Minutes'));
seal('partner','Partner password seal',[opt('PREVIEW',['Unset','Set'])]);
seal('restart_seal','Restart seal',[num('RESTARTS',1,1)]);
// Keep existing drafts readable and flag obsolete seals for replacement.
add('leko_task_seal','legacy','Retired seal','seal',null,[text('TASK','')]);
add('leko_verifier_seal','legacy','Retired seal','seal',null,[text('VERIFIER','')]);
const node=(type,fields={},next=null,body=null)=>({type,fields,...(next?{next:{block:next}}:{}),...(body?{inputs:{BODY:{block:body}}}:{})});
function chain(...blocks){return blocks.reduceRight((next,x)=>({...x,...(next?{next:{block:next}}:{})}),null)}
function rule(name,blocks){return node('leko_rule',{NAME:name,ENABLED:'On'},null,chain(...blocks))}
function example(name){switch(name){case 'detox':return node('leko_rule',{NAME:'Digital detox',RULE_TYPE:'Mod'},null,chain(node('leko_manual'),node('leko_grayscale')));case 'study':return rule('Study time',[node('leko_specific_sites',{SITES:'youtube.com, reddit.com'}),node('leko_routine',{DAYS:'Mon\u{2013}Fri',START:'9 AM',END:'5 PM'}),node('leko_close'),node('leko_no_pass'),node('leko_no_seal')]);case 'limit':return rule('Daily website limit',[node('leko_specific_sites',{SITES:'youtube.com, reddit.com'}),node('leko_always'),node('leko_time_limit',{MINUTES:30,PERIOD:'Daily',SHARING:'Shared'}),node('leko_close'),node('leko_no_pass'),node('leko_no_seal')]);case 'pomodoro':return rule('Pomodoro focus',[node('leko_allow_apps',{APPS:'Notes, Books'}),node('leko_pomodoro',{WORK:25,BREAK:5,CYCLES:4}),node('leko_close'),node('leko_no_pass'),node('leko_no_seal')]);case 'sealed':return rule('Focus with a pass',[node('leko_topic_sites',{TOPICS:'Social media'}),node('leko_always'),node('leko_close'),node('leko_earn',{},null,chain(node('leko_countdown_pass',{SECONDS:120}),node('leko_timed',{MINUTES:10}),node('leko_limited',{COUNT:2}))),node('leko_countdown_seal',{SECONDS:3600})]);case 'device':return rule('Evening lock',[node('leko_device',{ACTION:'Lock screen'}),node('leko_routine',{DAYS:'Every day',START:'11 PM',END:'6 AM'}),node('leko_no_pass'),node('leko_no_seal')]);default:return node('leko_rule',{NAME:defaultRuleName(false),ENABLED:'On'})}}
