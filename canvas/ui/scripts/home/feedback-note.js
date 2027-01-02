// The notes a person can send: two from Home, two from Help. Sending isn't connected to anything yet, and the page says so.
const feedbackKinds={
 feature:{icon:'Sparkles',title:'Feature request',ask:'What would you like to be able to do?'},
 question:{title:'Ask a question',ask:'What would you like to know?'},
 trouble:{title:'Report a problem',ask:'What happened, and what did you expect?'},
 feedback:{icon:'Pencil',title:'Feedback',ask:'What’s working, and what isn’t?'}
};
function openFeedback(key){
 const {title,ask}=feedbackKinds[key];
 dialogBox(title,'<label>'+E(ask)+'<textarea name="note" rows="5" required maxlength="4000"></textarea></label>',data=>{
  if(!data.get('note').trim())return false;
  toast('Sending isn’t ready yet, so nothing was sent.')
 },'Send');
 dialog.querySelector('textarea').focus()
}