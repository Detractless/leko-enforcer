// One rule as a file of its own. An imported rule is always added as a new one and replaces nothing.
const RULE_FILE='leko-rule';
function exportRule(a){
 const name=nameOf(a).replace(/[^\p{L}\p{N} _-]+/gu,' ').trim().slice(0,60)||'Rule';
 saveText(JSON.stringify({format:RULE_FILE,version:1,rule:encode(a)},null,2),name+'.json')
}
function readRule(data){
 if(data.version!==1)throw Error('It was made by a newer Leko.');
 if(!data.rule||typeof data.rule!=='object')throw Error('There is no rule in it.');
 const a=decode(data.rule);
 if(!isRule(a)||!valid(a,true))throw Error('The rule in it is not complete.');
 // A link to a rule that isn't on this canvas can't work, so it goes back to "Choose rule".
 for(const b of a)if(referral(b)&&!findRule(b.fields.RULE))b.fields.RULE='';
 // Keep the parts as they were saved, without adding a starter activation.
 a[0].start='blank';
 return a
}
function importRule(data){
 openRule(readRule(data));
 toast('Added '+nameOf(chosen().a)+'.')
}
