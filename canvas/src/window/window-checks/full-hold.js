// Draws three plain rules and hands each one over with a full hold: by mouse, by Space and by Enter.
// Before that, every shorter press has to leave the rule alone.
const ok=(right,text)=>expect('hold',right,text),bar=el('holdBar');
const FULL=3500,held=uid=>enforcement.holds(uid);
await go('canvasNav');
if(el('ruleDetails').hidden){el('detailsButton').click();await settle()}
const ids=['mouse','space','enter'].map(way=>'check-'+way);
commit(()=>{
 ids.forEach((id,i)=>stacks.push({x:i*480,y:900,a:[{...make('leko_rule',{NAME:'Check '+id.slice(6)}),uid:id},make('leko_manual'),make('leko_specific_sites',{SITES:'example-'+i+'.com'}),make('leko_close')]}))
});
const mouse=(type,more={})=>{
 const r=bar.getBoundingClientRect();
 bar.dispatchEvent(new PointerEvent(type,{bubbles:true,cancelable:true,button:0,buttons:1,pointerId:1,pointerType:'mouse',isPrimary:true,clientX:r.left+r.width/2,clientY:r.top+r.height/2,...more}))
};
const key=(type,name,repeat=false)=>bar.dispatchEvent(new KeyboardEvent(type,{key:name,repeat,bubbles:true,cancelable:true}));
// A made-up pointer can not be captured.
bar.setPointerCapture=()=>{};
const ways={
 mouse:{down:()=>mouse('pointerdown'),up:()=>mouse('pointerup')},
 space:{down:()=>key('keydown',' '),up:()=>key('keyup',' ')},
 enter:{down:()=>key('keydown','Enter'),up:()=>key('keyup','Enter')}
};
const ready=async uid=>{
 selectRule(stacks.indexOf(findRule(uid)));
 for(let i=0;i<40&&(bar.hidden||bar.disabled);i++)await pause(100);
 bar.focus();await pause(40)
};
for(const uid of ids){
 const way=uid.slice(6),{down,up}=ways[way];
 await ready(uid);
 ok(!bar.hidden&&!bar.disabled,'The hold bar is not ready for the '+way+' rule: '+(enforcement.missingParts(findRule(uid)).map(m=>m.name).join(', ')||issues(findRule(uid).a).join(', ')||'no reason given')+'.');
 ok(bar.textContent.includes('Hold to activate'),'The bar does not say what to do.');
 down();await pause(80);up();await pause(250);
 ok(!held(uid),'A short press by '+way+' handed the rule over.');
 if(way==='mouse'){
  bar.click();await pause(200);ok(!held(uid),'A click handed the rule over.');
  down();await pause(FULL-450);up();await pause(700);ok(!held(uid),'Letting go at the last moment handed the rule over.');
  down();await pause(300);mouse('pointermove',{clientX:0,clientY:0});await pause(FULL);ok(!held(uid),'Leaving the bar did not end the hold.');up()
 }
 if(way==='space'){
  key('keydown',' ',true);await pause(FULL+300);ok(!held(uid),'A repeated key handed the rule over.');up()
 }
 if(way==='enter'){
  down();await pause(300);window.dispatchEvent(new Event('blur'));await pause(FULL);ok(!held(uid),'The hold went on after the window lost the focus.');up()
 }
 await ready(uid);
 const since=performance.now();
 down();
 while(!held(uid)&&performance.now()-since<FULL+2500)await pause(50);
 const took=performance.now()-since;up();
 ok(held(uid),'A full hold by '+way+' did not hand the rule over.');
 ok(took>=FULL-20,'The rule was handed over after '+Math.round(took)+' ms.');
 await pause(200)
}
