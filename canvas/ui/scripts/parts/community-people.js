// Invented people and numbers, only here to show how a filled community looks. Real ones have to replace them before release.
// A person has a profile picture (face) or, like many real accounts, just a letter on a color (tone).
const communityPeople={
 junebug:{face:'junebug'},
 bexley:{face:'bexley'},
 'old.oak':{face:'oak'},
 Wes:{face:'wes'},
 halfpastnine:{face:'halfpast'},
 nightowl_ana:{face:'ana'},
 'quiet.mornings':{face:'mornings'},
 'Kofi A.':{face:'kofi'},
 'Tomasz K.':{tone:1},
 'Priya N.':{tone:5},
 Marisol:{tone:2},
 'Jonah R.':{tone:3}
};
// Who shared which pack, how many people added it, and the icon they gave it. A solid icon is a white sign on a full color.
const packSharing={
 leko_community_adult_topics:{by:'Tomasz K.',adds:'21k',art:'no-one-under-eighteen',tone:8},
 leko_community_streaming_sites:{by:'junebug',adds:'12.4k',art:'popcorn',tone:4},
 leko_community_browser_apps:{by:'halfpastnine',adds:'3,206',art:'compass',tone:1},
 leko_community_streaming_apps:{by:'Wes',adds:'947',art:'television',tone:3},
 leko_community_social_sites:{by:'nightowl_ana',adds:'15.3k',art:'infinity-bold',tone:7,solid:true},
 leko_community_shortvideo_sites:{by:'bexley',adds:'8.1k',art:'lightning-fill',tone:5,solid:true},
 leko_community_messaging_apps:{by:'Priya N.',adds:'1,812',art:'chats-circle-fill',tone:6,solid:true},
 leko_community_games_apps:{by:'Kofi A.',adds:'5.7k',art:'joystick',tone:7},
 leko_community_network_apps:{by:'halfpastnine',adds:'388',art:'hole',tone:1},
 leko_community_shopping_sites:{by:'Marisol',adds:'2,054',art:'money-with-wings',tone:3},
 leko_community_news_sites:{by:'old.oak',adds:'640',art:'newspaper',tone:2},
 leko_community_video_topics:{by:'Jonah R.',adds:'71',art:'couch-and-lamp',tone:4},
 leko_mod_shorts:{by:'bexley',adds:'9.8k',art:'scissors-fill',tone:2,solid:true},
 leko_mod_followers:{by:'quiet.mornings',adds:'4.3k',art:'users-three-fill',tone:1,solid:true},
 leko_mod_autoplay:{by:'Jonah R.',adds:'6.6k',art:'pause-circle-fill',tone:8,solid:true},
 leko_mod_dim:{by:'nightowl_ana',adds:'1,120',art:'crescent-moon',tone:7},
 leko_mod_badges:{by:'Priya N.',adds:'2.9k',art:'bell-with-slash',tone:4}
};
function packIcon(id){
 const {art,tone,solid}=packSharing[id];
 return '<span class="packIcon'+(solid?' solidIcon':'')+'" style="--tone:var(--slice'+tone+')"><img src="assets/community-art.svg#'+art+'" alt=""></span>'
}
// The same icon, small, on the block itself. It must not start the browser's own picture dragging.
const packStamp=id=>'<img class="packStamp" src="assets/community-art.svg#'+packSharing[id].art+'" alt="" draggable="false" decoding="sync">';
// Someone without an entry above gets a letter too, always on the same color.
function personFace(name){
 const {face,tone=[...name].reduce((sum,sign)=>sum+sign.codePointAt(0),0)%8+1}=communityPeople[name]||{};
 return face?'<img class="authorFace" src="assets/community-art.svg#face-'+face+'" alt="">':
  '<span class="authorFace" style="--tone:var(--slice'+tone+')" aria-hidden="true">'+E(name[0].toUpperCase())+'</span>'
}
function packAuthor(id){
 const {by,adds}=packSharing[id];
 return '<span class="packAuthor">'+personFace(by)+'<span class="authorName">'+E(by)+'</span><span class="packAdds">'+adds+' adds</span></span>'
}
