// A modification belongs to a rule. Its scope is local to the part.
const modRules=a=>a?.[0]?.type==='leko_rule'&&a[0].fields.RULE_TYPE==='Mod';
let ruleNumbers={target:0,mod:0};
const ruleTypeKey=mod=>mod?'mod':'target';
const nextNumber=(mod,counts=ruleNumbers)=>String(counts[ruleTypeKey(mod)]+1).padStart(3,'0');
const defaultRuleName=(mod,counts=ruleNumbers)=>(mod?'Mod rule ':'Target rule ')+nextNumber(mod,counts);
const numericTitle=/^(Target|Mod) rule ([0-9]{3,12})$/i;
function noteNumber(title,counts=ruleNumbers){
 const m=numericTitle.exec(title);
 if(!m)return;
 const key=m[1].toLowerCase();
 counts[key]=Math.max(counts[key],Number(m[2]))
}
function prepareNames(board){
 const previous=board.ruleNumbers;
 const counts={target:0,mod:0};
 for(const key of Object.keys(counts)){
  const n=previous?.[key];
  if(Number.isSafeInteger(n)&&n>=0&&n<1e12)counts[key]=n
 }
 const entries=board.stacks.filter(s=>isRule(s.a));
 for(const {a} of entries)noteNumber(nameOf(a),counts);
 for(const {a} of entries){
  const name=nameOf(a);
  if(!name?.trim()||(!previous&&/^Untitled (?:mod )?rule(?: [0-9]+)?$/.test(name))){
   a[0].fields.NAME=defaultRuleName(modRules(a),counts);
   noteNumber(nameOf(a),counts)
  }
 }
 board.ruleNumbers=counts
}
function normalizeModTitle(fields){
 if(fields.RULE_TYPE!=='Modification')return;
 fields.RULE_TYPE='Mod';
 if(/^New modification(?: [0-9]+)?$/.test(fields.NAME))fields.NAME=fields.NAME.replace('New modification','Untitled mod rule')
}
