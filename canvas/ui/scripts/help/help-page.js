// The Help page: a switch between Q&A and Troubleshooting, and answers that open when their question is clicked.
// The search looks through both lists at once, so nobody has to know which one an answer is in.
const helpView=$('helpView'),helpSearch=$('helpSearch');
const smallWords=new Set('a an the i my me is are am do does can how what why when to of in on it and or'.split(' '));
function helpMatches(query){
 const words=query.toLowerCase().replaceAll('’',"'").split(/[\s?.,!]+/).filter(Boolean),telling=words.filter(word=>!smallWords.has(word));
 return ([question,answer])=>{
  const text=(question+' '+answer.replace(/<[^>]*>/g,'')).toLowerCase().replaceAll('’',"'");
  return (telling.length?telling:words).every(word=>text.includes(word))
 }
}
function drawHelp(shelf,answers,note){
 for(const button of all('[data-help-shelf]',helpView))button.setAttribute('aria-pressed',String(button.dataset.helpShelf===shelf));
 $('helpBody').innerHTML='<div class="helpContent">'+
  (answers.map(([question,answer])=>'<details class="helpItem"><summary><span>'+E(question)+'</span>'+ico('ChevronDown',16)+'</summary><p>'+answer+'</p></details>').join('')||'<div class="communityEmpty">No matching answers</div>')+
  '<button type="button" class="quietButton helpMore" data-action="feedback" data-kind-of-note="'+note+'">'+E(feedbackKinds[note].title)+'</button></div>';
 $('helpBody').scrollTop=0
}
let helpShelf='questions';
function showHelpShelf(name){
 helpShelf=name;helpSearch.value='';
 drawHelp(name,helpShelves[name].answers,helpShelves[name].note)
}
const startHelp=()=>showHelpShelf('questions');
helpView.querySelector('.catalogSwitch').innerHTML=Object.entries(helpShelves).map(([name,{label}])=>'<button type="button" data-help-shelf="'+name+'" aria-pressed="false">'+E(label)+'</button>').join('');
helpView.addEventListener('click',e=>{
 const shelf=e.target.closest('[data-help-shelf]');
 if(shelf)showHelpShelf(shelf.dataset.helpShelf)
});
// Results come from both lists, so neither side of the switch is marked until the search is empty again.
helpSearch.oninput=()=>{
 const query=helpSearch.value.trim();
 if(!query){showHelpShelf(helpShelf);return}
 drawHelp(null,Object.values(helpShelves).flatMap(({answers})=>answers).filter(helpMatches(query)),helpShelves[helpShelf].note)
};
