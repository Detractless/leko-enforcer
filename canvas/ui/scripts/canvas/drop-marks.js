// While a part is dragged, the spots that can take it are dashed. They look the same until it is let go, also while it
// is over the rule. An opening has no shape of its own, so its part of the rule's outline is what turns dashed.
function markSpot(spot){
 if(!spot)return;
 spot.classList.add('possible');
 if(!spot.matches('.opening'))return;
 const form=spot.parentElement.querySelector('.head>.form'),line=form.querySelector('.bayLine[data-line="'+spot.dataset.bay+'"]');
 line.classList.add('possible');
 // The solid outline underneath would show between the dashes, so it is left out there for now.
 const id='openLine'+spot.parentElement.dataset.idx,{width,height}=form.viewBox.baseVal;
 form.insertAdjacentHTML('beforeend','<mask id="'+id+'" maskUnits="userSpaceOnUse" x="-9" y="-9" width="'+(width+18)+'" height="'+(height+18)+'"><rect x="-9" y="-9" width="'+(width+18)+'" height="'+(height+18)+'" fill="#fff"/><path class="lineGap" d="'+line.getAttribute('d')+'"/></mask>');
 form.firstElementChild.style.mask='url(#'+id+')'
}
function unmarkSpots(){
 for(const e of all('.possible',world))e.classList.remove('possible');
 for(const mask of all('.form>mask',world)){mask.parentElement.firstElementChild.style.mask='';mask.remove()}
}
