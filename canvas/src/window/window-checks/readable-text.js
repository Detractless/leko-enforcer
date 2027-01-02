// Works out the contrast of every visible word, with a pure white and a pure black desktop behind the
// glass. Everything painted under a word is laid on the tinted desktop, one layer after the other.
// The blur of the Mac turns white into 177 and black into 25, as measured on macOS 15. The numbers
// here are a little wider than that.
const NEED=4.5,SEE=SEE_THROUGH,TINT=[40,30,24],BLURRED=[[182,182,182],[20,20,20]];
const pen=Object.assign(document.createElement('canvas'),{width:1,height:1}).getContext('2d',{willReadFrequently:true});
// The browser itself reads any way of writing a color; only the see-through part is read by hand.
function color(text){
 const plain=/^rgba?\(([\d.]+),\s*([\d.]+),\s*([\d.]+)(?:,\s*([\d.]+))?\)$/.exec(text);
 if(plain)return [+plain[1],+plain[2],+plain[3],plain[4]==null?1:+plain[4]];
 pen.clearRect(0,0,1,1);pen.fillStyle='#010203';pen.fillStyle=text;
 if(pen.fillStyle==='#010203')throw Error('The color '+text+' can not be read.');
 pen.fillRect(0,0,1,1);
 const [r,g,b,a]=pen.getImageData(0,0,1,1).data;return [r,g,b,a/255]
}
const over=(top,ground,strength=1)=>{const a=top[3]*strength;return [0,1,2].map(i=>top[i]*a+ground[i]*(1-a))};
const light=c=>{const [r,g,b]=c.map(v=>{v/=255;return v<=.04045?v/12.92:((v+.055)/1.055)**2.4});return .2126*r+.7152*g+.0722*b};
const contrast=(a,b)=>{const [x,y]=[light(a),light(b)].sort((m,n)=>n-m);return (x+.05)/(y+.05)};
// Every color named in a gradient; the worst of them counts.
const stops=image=>image==='none'||image.includes('url(')?[]:(image.match(/(?:rgba?|color|oklab|color-mix)\((?:[^()]|\([^()]*\))*\)/g)||[]).map(color);

// What is painted behind `e`: lists of layers, from the back to the front.
function layers(e){
 const line=[];for(let up=e;up;up=up.parentElement)line.unshift(up);
 const found=[];
 for(const up of line){
  const look=getComputedStyle(up),back=color(look.backgroundColor);
  if(back[3])found.push([back]);
  const shades=stops(look.backgroundImage);
  // A pattern of dots is not a ground for words.
  if(shades.length&&!look.backgroundImage.startsWith('radial'))found.push(shades);
  const shape=up.querySelector(':scope > .form path');
  if(shape){const fill=getComputedStyle(shape).fill;if(!/none|url/.test(fill))found.push([color(fill)])}
  if(up.matches('.slideSwitch'))if(e.closest('[aria-pressed=true]'))found.push([color(getComputedStyle(up,'::before').backgroundColor)])
 }
 return found
}
function strengthOf(e){let all=1;for(let up=e;up;up=up.parentElement)all*=+getComputedStyle(up).opacity;return all}
// A white word may lie on the lightest or the darkest shade of a gradient, so both ends are kept.
function worst(e,ink){
 let low=Infinity;
 for(const desktop of BLURRED){
  let grounds=[desktop.map((v,i)=>v*SEE+TINT[i]*(1-SEE))];
  for(const shades of layers(e)){
   const next=grounds.flatMap(ground=>shades.map(shade=>over(shade,ground)));
   next.sort((a,b)=>light(a)-light(b));grounds=[next[0],next.at(-1)]
  }
  for(const ground of grounds)low=Math.min(low,contrast(over(ink,ground,strengthOf(e)),ground))
 }
 return low
}
let counted=0;
function readAll(where,root){
 const words=document.createTreeWalker(root,NodeFilter.SHOW_TEXT),done=new Set();
 for(let node;node=words.nextNode();){
  const e=node.parentElement;
  if(!node.data.trim()||done.has(e)||!seen(e)||e.closest('script,style,svg,select,:disabled,[aria-disabled=true]'))continue;
  // Home is drawn without a picture text here; a word on a picture has its own shade.
  done.add(e);counted++;
  const got=worst(e,color(getComputedStyle(e).color));
  expect('readable',got>=NEED,where+': "'+node.data.trim().slice(0,30)+'" has '+got.toFixed(2)+' to 1.')
 }
 for(const input of root.querySelectorAll('input[placeholder],textarea'))if(seen(input)){
  counted++;
  const got=Math.min(...[getComputedStyle(input).color,...(input.placeholder?[getComputedStyle(input,'::placeholder').color]:[])].map(ink=>worst(input,color(ink))));
  expect('readable',got>=NEED,where+': the field "'+(input.placeholder||input.name)+'" has '+got.toFixed(2)+' to 1.')
 }
}
for(const [name,id] of Object.entries(PAGES)){
 await go(name);
 if(name!=='canvasNav'){readAll(name,el(id));continue}
 if(el('ruleDetails').hidden){el('detailsButton').click();await settle()}
 for(const button of document.querySelectorAll('#library .groupbtn[aria-expanded=false]')){document.querySelector('#library [data-group="'+button.dataset.group+'"]').click();await settle()}
 readAll('Canvas',document.querySelector('#frame main'));readAll('Parts',document.querySelector('#frame aside'));readAll('Rule Details',el('ruleDetails'));
 for(const id of ['spacePicker','optionsButton']){el(id).click();await settle();readAll('The menu of '+id,el('menu'));closePop()}
}
await go('communityNav');
el('communityCatalog').querySelector('[data-shelf=mods]').click();await settle();readAll('Mods',el('communityCatalog'));
el('communityList').querySelector('[data-view-pack]').click();await settle();readAll('A pack',el('packPage'));
await go('helpNav');
el('helpView').querySelectorAll('[data-help-shelf]')[1].click();await settle();
el('helpBody').querySelectorAll('summary').forEach(s=>s.click());await settle();readAll('Troubleshooting',el('helpView'));
el('helpBody').querySelector('.helpMore').click();await settle();readAll('The note form',el('modal'));el('modal').close();
expect('readable',counted>150,'Only '+counted+' words were found.')
