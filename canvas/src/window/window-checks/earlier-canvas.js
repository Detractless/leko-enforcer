// Runs twice. First it saves a canvas just as the earlier page did, with one rule Leko already has.
// After the reload it looks for every rule, and for that one rule to be active and unchanged.
const part=(type,fields={})=>({type:'leko_'+type,fields}),spaceNames=['Weekdays','Earlier'];
const parts=[
 {...part('rule',{NAME:'Earlier websites'}),uid:'earlier-live'},part('scheduled'),part('specific_sites',{SITES:'example.org'}),
 part('routine',{DAYS:['Mon','Fri'].join(String.fromCharCode(8211)),START:'9:00 AM',END:'5:00 PM'}),part('close')
];
const ok=(right,text)=>expect('earlier canvas',right,text);
if(window.lekoStart.workspace?.spaces?.[0]?.name!==spaceNames[0]){
 const published=await window.lekoBridge.request('publish',{uid:'earlier-live',parts:parts.map(p=>({...p,label:p.type}))});
 if(published.outcome!=='saved')ok(false,'The earlier rule could not be set up: '+published.text);
 const rule=(NAME,uid,...rest)=>[{...part('rule',{NAME}),uid},...rest];
 const board=(stacks,more={})=>({shape:7,stacks,loose:[],focus:0,active:0,ruleNumbers:{},px:0,py:0,scale:1,w:800,h:700,...more});
 const boards=[
  board([
   {x:0,y:0,a:parts},
   // The earlier page kept the action of a whole-device rule inside its target.
   {x:480,y:0,a:rule('Earlier device','earlier-device',part('manual'),part('device',{ACTION:'Lock screen'}))},
   // Waits were once saved in seconds, and a closed rule was kept out of sight.
   {x:960,y:0,hidden:true,a:rule('Earlier seal','earlier-seal',part('triggered'),part('specific_apps',{APPS:'Steam'}),part('close'),part('countdown_seal',{SECONDS:600}))}
  ]),
  board([{x:0,y:0,a:rule('Earlier mod','earlier-mod',part('manual'),part('mod_read'),part('grayscale'))}],{loose:[{type:'text',value:'example.net',x:20,y:500}]})
 ];
 await pause(400);
 await window.lekoBridge.request('save-canvas',{key:'workspace',value:{shape:8,current:0,spaces:spaceNames.map((name,i)=>({name,board:boards[i]}))}})
}else{
 await go('canvasNav');await pause(600);
 const uids=()=>stacks.map(idOf);
 ok(spaces.map(s=>s.name).join()===spaceNames.join(),'The spaces are '+spaces.map(s=>s.name).join(', ')+'.');
 for(const uid of ['earlier-live','earlier-device','earlier-seal'])ok(uids().includes(uid),uid+' is gone.');
 ok(document.querySelectorAll('#world .stack.contains').length===3,'Not every rule is drawn.');
 ok(enforcement.holds('earlier-live'),'The active rule is no longer active.');
 const live=findRule('earlier-live');
 const answer=live&&await window.lekoBridge.request('rule-status',{rules:[{uid:'earlier-live',parts:live.a.map(b=>({...b,label:spec(b).label}))}]});
 ok(answer?.rules['earlier-live'].enforced,'Leko does not have the active rule any more.');
 ok(answer&&!answer.rules['earlier-live'].changed,'The active rule counts as changed.');
 const device=findRule('earlier-device')?.a??[];
 ok(device.some(b=>b.type==='leko_device')&&JSON.stringify(device).includes('leko_lock'),'The device rule lost its action: '+device.map(b=>b.type).join(', ')+'.');
 switchSpace(1);await settle();
 ok(uids().includes('earlier-mod'),'The mod rule of the second space is gone.');
 ok(loose.length===1,'The loose word of the second space is gone.');
 switchSpace(0);await settle()
}
