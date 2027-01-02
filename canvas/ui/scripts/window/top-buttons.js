// The buttons at the top right: undo, redo, and one menu for the rest.
const templateIcons={detox:'Grayscale',study:'CalendarDays',limit:'Timer',pomodoro:'Clock3',sealed:'Ticket',device:'Monitor'};
function refreshTopButtons(){
 $('undoButton').disabled=!past.length;
 $('redoButton').disabled=!future.length
}
const templateRows=()=>[
 ['Branch','Two connected rules',addDemo],
 ...Object.entries(examples).map(([key,label])=>[templateIcons[key]||'LayoutTemplate',label,()=>addStack(decode(example(key)))])
];
// Ready-made rules are offered on an empty canvas only.
function openTemplateMenu(button){pop(button,templateRows())}
// The second step of Export rule: every rule in this space, by name.
function openExportMenu(button){
 const short=name=>name.length>40?name.slice(0,39).trimEnd()+'…':name;
 pop(button,['Choose a rule to export',...rules().map(({a})=>[modRules(a)?'SlidersHorizontal':'SquareStack',short(nameOf(a)),()=>exportRule(a)])])
}
// Everything used now and then: moving spaces between computers, and the clock.
const clockStyles={'Same as my Mac':'Same as my Mac','12-hour':'12-hour','24-hour':'24-hour'};
function openOptionsMenu(button){
 pop(button,[
  ['Upload','Import rule',()=>$('file').click()],
  ['Download','Export rule',()=>openExportMenu(button),'',!rules().length],
  null,
  ['Upload','Import spaces',()=>$('file').click()],
  ['Download','Export spaces',exportFile],
  null,
  'Clock',
  ...Object.entries(clockStyles).map(([style,label])=>[prefs.style===style?'Check':'Circle',label,()=>{prefs.style=style;pref();library();render()}])
 ])
}
