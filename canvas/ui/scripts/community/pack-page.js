// The page of one community add-on: who made it, what is inside, and what people say about it. It is added from here.
const packPage=$('packPage'),packListArea=catalogList.parentElement;
let viewedPack=null,listScroll=0;
const starShape='<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M12 2.6l2.9 5.9 6.5.95-4.7 4.6 1.1 6.5L12 17.5l-5.8 3.05 1.1-6.5-4.7-4.6 6.5-.95z"/></svg>';
// Five faint stars with the earned part of five bright ones on top, so 4.6 really looks like 4.6.
function starRow(stars){
 const five=starShape.repeat(5),words=Number.isInteger(stars)?stars:stars.toFixed(1);
 return '<span class="starRow" role="img" aria-label="'+words+' out of 5 stars"><span>'+five+'</span><span class="earnedStars" style="width:'+stars*20+'%">'+five+'</span></span>'
}
function packInside(p){
 const names=p.pack?p.value.split(' · '):p.scope==='topics'?null:namesIn(p.value);
 return '<section class="packInside"><h3>'+(p.pack?'Works on':communityScope(p))+'</h3>'+
  (names?'<ul>'+names.map(name=>'<li>'+E(name)+'</li>').join('')+'</ul>':'<p>'+E(p.value)+'</p>')+'</section>'
}
function ratingSummary(id){
 const {ratings}=packReviews[id],most=Math.max(...ratings),total=ratingCount(id),average=ratingAverage(id);
 return '<div class="ratingSummary"><b>'+average.toFixed(1)+'</b>'+starRow(average)+'<span class="ratingTotal">'+total.toLocaleString('en-US')+' ratings</span>'+
  '<ol>'+ratings.map((n,i)=>'<li aria-label="'+(5-i)+' stars: '+n+'"><span>'+(5-i)+'</span><i><i style="width:'+n/most*100+'%"></i></i></li>').join('')+'</ol></div>'
}
function reviewItem([who,stars,when,words]){
 return '<li class="packReview">'+personFace(who)+'<div><div class="reviewTop"><strong>'+E(who)+'</strong>'+starRow(stars)+'<span class="reviewWhen">'+E(when)+'</span></div><p>'+E(words)+'</p></div></li>'
}
function packAddButton(p){
 const has=installedCommunity(!!p.pack).includes(p.id);
 return '<button type="button" class="packAdd" data-pack-id="'+p.id+'" aria-pressed="'+has+'" aria-label="'+(has?'Remove ':'Add ')+E(p.label)+(has?' from parts':' to parts')+'">'+ico(has?'Check':'Plus',16)+'<span>'+(has?'Added':'Add')+'</span></button>'
}
function openPack(id){
 const p=communityById[id]||modById[id],body=$('communityBody');
 if(!p||!packReviews[id])return;
 listScroll=body.scrollTop;viewedPack=id;
 packPage.innerHTML='<button type="button" class="packBack" data-close-pack>'+ico('ChevronLeft',16)+'<span>Back</span></button>'+
  '<header class="packHead">'+packIcon(id)+'<div class="packName"><h2>'+E(p.label)+'</h2>'+packAuthor(id)+'</div>'+packAddButton(p)+'</header>'+
  '<p class="packAbout">'+E(p.description)+'</p>'+packInside(p)+
  '<section class="packReviews"><h3>Reviews</h3>'+ratingSummary(id)+'<ul>'+packReviews[id].reviews.map(reviewItem).join('')+'</ul></section>';
 packListArea.hidden=true;packPage.hidden=false;body.scrollTop=0;
 packPage.querySelector('[data-close-pack]').focus({preventScroll:true})
}
// Going back shows the list just as it was left.
function closePack(toList=false){
 if(!viewedPack)return;
 const id=viewedPack;
 viewedPack=null;
 packPage.hidden=true;packPage.replaceChildren();packListArea.hidden=false;
 if(!toList)return;
 $('communityBody').scrollTop=listScroll;
 catalogList.querySelector('[data-view-pack="'+id+'"]')?.focus({preventScroll:true})
}
function refreshPackAdd(){
 const old=packPage.querySelector('.packAdd');
 if(!old)return;
 old.outerHTML=packAddButton(communityById[viewedPack]||modById[viewedPack]);
 packPage.querySelector('.packAdd').focus({preventScroll:true})
}
// Escape goes back to the list first. Only from the list does it leave Community.
catalog.addEventListener('keydown',e=>{
 if(e.key!=='Escape'||!viewedPack)return;
 e.preventDefault();e.stopPropagation();closePack(true)
});
