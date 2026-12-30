const examples={detox:'Digital detox',study:'Study time',limit:'Daily website limit',pomodoro:'Pomodoro focus',sealed:'Focus with a pass',device:'Evening lock'};
const actions={canvasNav:()=>{hideMobile();if(tool)showTool('');closePop();},communityNav:openCommunity,side:()=>setSide(document.body.classList.contains('closed')),settings:()=>{hideMobile();showTool('settings')},help:()=>{markNavigation('help');hideMobile();dialogBox('Using the canvas','<p>Use the space name at the top to switch canvases or create a blank one. The three dots beside New space let you delete a space. Each space has its own rules and connections. Export JSON saves all spaces.</p><p>Under Rule, drag Target rule or Mod rule onto the canvas. Each new rule gets a number when you place it on the canvas. Target rules use a target and a penalty. Each mod rule has one Mod slot. Drop another mod there to replace it. Undo restores the previous mod and its settings. Use Linked to run a second mod while the first rule is active. A pass pauses the mod and a seal protects the rule. Add one activation. Manual uses the switch next to the rule name. Scheduled follows a schedule or limit. Linked runs while another rule in the same space is active or inactive, whichever you choose. Triggered waits for an Activate rule penalty. Drag a condition onto a rule name to add a requirement.</p><p>Drop targets, schedules and penalties into their labeled openings. Use the puzzle icon to add community targets or mods to the sidebar. Drag each part into its matching opening. Force close and Force minimize replace each other. Other penalties stack. Activate rule starts either type of rule for a set time. Choose a second rule from its menu. Loops are disabled.</p><p>Select a rule to highlight its connections and read how it works in the sidebar. The status below its name shows whether the rule is off, needs setup, or is waiting for another rule. The numbered explanation updates as you change the parts. Hover over a phrase to highlight its piece or tap it to find the piece on the canvas. Use JSON to inspect the selected rule’s configuration. Copy takes the current description or JSON. Use the panel button in the top right to show or hide the explanation. This canvas is for designing rules. It does not change your screen, apps or websites.</p><p>Drop in up to three alternative passes; OR means the user chooses one. Each pass has its own access duration and use interval. You can combine up to three penalties. An empty Pass means no pass. Time fields let you select seconds, minutes, hours or days. Right-click or hold the composer model bar to open settings. A whole device uses an Action. Passwords are discarded. Click round values to edit or drag to replace them. Use the bin to remove parts.</p><p>Drag a rule by its name. Pan the background, use Fit to see all rules, or press ⌘K or Ctrl+K to find one. The menu on each rule lets you rename it. Open Settings → Workspace for templates, undo, redo, and importing or exporting rules.</p>')},
new:makeRule,
undo:()=>historyMove(past,future),redo:()=>historyMove(future,past),rules:chooseRule,in:()=>zoom(scale*1.15),out:()=>zoom(scale/1.15),fit:()=>center(),reset:()=>zoom(1)};
document.addEventListener('click',e=>{
const stack=e.target.closest('.stack.contains');if(stack&&+stack.dataset.idx!==active)selectRule(+stack.dataset.idx);
const ref=e.target.closest('.linkChoice');if(ref){linkPicker(ref);return}
const password=e.target.closest('.passwordPreview');if(password){previewPassword(password);return}
let token=e.target.closest('.chip'),dd=e.target.closest('.choice');if(token){if(!token.hasAttribute('data-bank')||e.detail===0)clickChip(token);return}
if(dd){let b=stacks[+dd.closest('.stack').dataset.idx].a[+dd.closest('.piece').dataset.row],k=dd.dataset.choice;pop(dd,spec(b).fields.find(f=>f.name===k).values.map(v=>[b.fields[k]===v?'Check':'Circle',v,()=>applyChoice(b,k,v)]));return}
let btn=e.target.closest('[data-action]'),part=e.target.closest('.part'),piece=e.target.closest('.piece');
if(btn)actions[btn.dataset.action](btn);
else if(part){if(e.detail===0){hideMobile();keyDrop(part)}}
else if(piece)pieceClick(e,piece)
});
document.addEventListener('keydown',e=>{if(!catalog.hidden){if(e.key==='Escape'){e.preventDefault();closeCommunity()}return}if(dialog.open)return;if(e.target.matches('[data-free]')&&['Backspace','Delete'].includes(e.key)){e.preventDefault();let d=locationOf(e.target);commit(()=>unplug(d));return}
if(e.key==='Escape'){if(drawerQuery.matches&&!detailPanel.hidden){detailsLayout(false);return}cleanCarry();cleanup();if(!menu.hidden){let anchor=activeMenu;closePop();anchor?.focus?.();return}if(tiny()&&!document.body.classList.contains('closed')){hideMobile();return}if(tool)showTool('');else $('feedback').hidden=true;return}if(e.target.closest('input,textarea,select'))return;if((e.metaKey||e.ctrlKey)&&e.key.toLowerCase()==='k'){e.preventDefault();if(drawerQuery.matches&&!detailPanel.hidden)detailsLayout(false);chooseRule();return}
if((e.metaKey||e.ctrlKey)&&e.key.toLowerCase()==='n'&&e.altKey){e.preventDefault();makeRule();return}
if((e.metaKey||e.ctrlKey)&&e.key.toLowerCase()==='z'){e.preventDefault();e.shiftKey?actions.redo():actions.undo()}if(e.target.matches('.piece:not(.missing):not(.deviceAction)')){if(['Backspace','Delete'].includes(e.key)&&e.target.dataset.row!=null){e.preventDefault();remove(+e.target.closest('.stack').dataset.idx,+e.target.dataset.row)}}});
function row(title,mark,op,tail='',cl='',disabled=false){return '<button '+(disabled?'disabled ':'')+'class="mrow '+cl+'" data-op="'+E(op)+'">'+mark+'<span>'+E(title)+'</span>'+tail+'</button>'}
// General commands live in Settings. Per-rule menus stay on the canvas.
const workspaceTools={
 rules:['All rules','SquareStack',chooseRule],
 create:['New rule','Plus',makeRule],
 templates:['New from template','LayoutTemplate',()=>showTool('templates')],
 undo:['Undo','Undo2',actions.undo],
 redo:['Redo','Redo2',actions.redo],
 open:['Open workspace','FolderOpen',()=>$('file').click()],
 export:['Export JSON','Download',exportFile]
};
function workspaceRows(){
 return Object.entries(workspaceTools).map(([key,[title,icon]])=>{
  const disabled=(key==='undo'&&!past.length)||(key==='redo'&&!future.length);
  const tail=key==='templates'?'<span class="hint">'+ico('ChevronRight',16)+'</span>':'';
  return (['undo','open'].includes(key)?'<hr>':'')+row(title,ico(icon,16),'board:'+key,tail,'',disabled)
 }).join('')
}
