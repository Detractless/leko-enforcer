// Home: the first page after opening the app. What Leko is for, beside one finished rule.
const homeView=$('homeView');
const asks=()=>['feature','feedback'].map(key=>{
 const {icon,title}=feedbackKinds[key];
 return '<button type="button" data-action="feedback" data-kind-of-note="'+key+'" title="'+E(title)+'">'+ico(icon,16)+E(title)+'</button>'
}).join('');
function drawWelcome(){
 homeView.innerHTML='<header class="welcomeTop"><span class="lekoMark" role="img" aria-label="Leko"></span><nav class="askRow" aria-label="Feedback">'+asks()+'</nav></header>'+
  '<div class="ruleHero"><div class="ruleWords"><h1 id="homeTitle">Rules that fit<br>your life.</h1><p>Any app, any website, any hour. You set the limit, and you set the price of breaking it.</p><button type="button" class="openCanvas" data-action="canvasNav">Open canvas'+ico('ArrowRight',18)+'</button></div>'+
  '<div class="ruleArt"></div></div>';
 exampleRule.draw(homeView.querySelector('.ruleArt'))
}