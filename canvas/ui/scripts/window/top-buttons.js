// The buttons at the top right: undo, redo, new rule and templates, import and export, settings.
const templateIcons={detox:'Grayscale',study:'CalendarDays',limit:'Timer',pomodoro:'Clock3',sealed:'Ticket',device:'Monitor'};
function refreshTopButtons(){
 $('undoButton').disabled=!past.length;
 $('redoButton').disabled=!future.length
}
function openNewMenu(button){
 pop(button,[
  ['Plus','New rule',makeRule],
  null,
  ['Branch','Connected rules',addDemo],
  ...Object.entries(examples).map(([key,label])=>[templateIcons[key]||'LayoutTemplate',label,()=>addStack(decode(example(key)))])
 ])
}
function openFileMenu(button){
 pop(button,[
  ['FolderOpen','Import JSON',()=>$('file').click()],
  ['Download','Export JSON',exportFile]
 ])
}
function openSettingsMenu(button){
 const styles=['Same as my Mac','12-hour','24-hour'];
 pop(button,styles.map(style=>[prefs.style===style?'Check':'Circle','Time style: '+style,()=>{prefs.style=style;pref();library();render()}]))
}
