function workspaceSnapshot(){
 spaces[currentSpace].board=boardState();
 return {format:'leko-rule-workspace',version:2,current:currentSpace,
  spaces:spaces.map(s=>({name:s.name,...snapshot(s.board)}))}
}
function exportFile(){saveText(JSON.stringify(workspaceSnapshot(),null,2),'Leko-rules.json')}
// The window picks the file name itself; a browser uses the one given here.
function saveText(text,name){
 if(lekoBridge.inWindow){
  lekoBridge.request('export',{text})
   .then(saved=>toast('Saved '+saved+' in your Downloads folder.'),err=>toast('Could not export. '+err.message));
  return
 }
 const url=URL.createObjectURL(new Blob([text],{type:'application/json'}));
 const a=document.createElement('a');a.href=url;a.download=name;a.click();setTimeout(()=>URL.revokeObjectURL(url),1000)
}
function readBoard(data){
 const list=read(data),pieces=data.loose||[];
 if(!Array.isArray(pieces)||pieces.length>2000||!pieces.every(t=>validToken(t)&&Number.isFinite(t.x)&&Number.isFinite(t.y)))throw Error('Invalid loose inputs');
 return prepareBoard(importTabs(data,list,pieces.map(({x,y,type,value})=>({x,y,type,value}))))
}
$('file').onchange=async e=>{
 const file=e.target.files[0];e.target.value='';if(!file)return;
 try{
  const data=JSON.parse(await file.text());
  if(data?.format===RULE_FILE)importRule(data);
  else if(data?.format==='leko-rule-workspace'&&data.version===2){
   if(!Array.isArray(data.spaces)||!Number.isInteger(data.current)||!data.spaces[data.current])throw Error('Invalid space list');
   const names=new Set();
   // Validate every space before offering to replace the current workspace.
   const incoming=data.spaces.map(s=>{
    if(typeof s?.name!=='string'||!s.name.trim()||s.name.length>80||names.has(s.name.trim().toLowerCase()))throw Error('Invalid or duplicate space name');
    const name=s.name.trim();names.add(name.toLowerCase());
    return {name,board:readBoard(s)}
   });
   spaces[currentSpace].board=boardState();
   if(enforcement.wouldLose(spaces.flatMap(s=>s.board.stacks||[]),incoming.flatMap(s=>s.board.stacks)))return;
   const n=incoming.length;
   dialogBox('Open workspace?','<p>Open '+n+' saved '+(n===1?'space':'spaces')+'? This will replace all your current spaces and their rules. Export your workspace first to keep a copy.</p>',()=>{
    spaces=incoming;mountSpace(data.current)
   },'Open')
  }else{
   const incoming=readBoard(data);
   if(enforcement.wouldLose(stacks,incoming.stacks))return;
   dialogBox('Open workspace?','<p>This file will replace the rules in '+E(spaces[currentSpace].name)+' only. Export your workspace first to keep a copy.</p>',()=>{
    spaces[currentSpace]={name:spaces[currentSpace].name,board:incoming};mountSpace(currentSpace)
   },'Open')
  }
 }catch(err){toast('Could not open that file. '+(err instanceof SyntaxError?'It is not a Leko file.':err.message))}
};
