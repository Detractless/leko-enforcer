// The word over the bump of every rule on the canvas: On or Off, the same as in Rule Details.
// The state is also kept on the rule itself, where the styles use it for the lines of a rule that is off.
function showState(root,state){
 const label=root.querySelector(':scope > .stateLabel');
 if(!label||root.dataset.state===state)return;
 root.dataset.state=state;label.textContent=state==='on'?'On':'Off'
}
// Called after every change to the rules, and whenever Leko answers.
function markStates(){
 for(const root of all('.stack.contains',world)){
  const o=stacks[+root.dataset.idx];
  if(o)showState(root,isOn(o)?'on':'off')
 }
}
// A rule keeps its word while it is dragged.
function copyState(from,to){
 if(from.dataset.state)showState(to,from.dataset.state)
}
