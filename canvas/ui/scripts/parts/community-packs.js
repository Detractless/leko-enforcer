// Built-in examples for the community catalog. No remote feeds or detection
// service are connected in this canvas prototype. Packs use pinned local configuration references.
const communityPacks=[
 {id:'leko_community_adult_topics',label:'Adult content',scope:'topics',icon:'ShieldBan',initial:true,description:'Goes by topic, so it also catches sites I’d never heard of.',value:'sexually explicit images, videos and adult entertainment',keywords:'porn adult nsfw explicit'},
 {id:'leko_community_streaming_sites',label:'Movie night sites',scope:'sites',icon:'VideoTask',initial:true,description:'Every place I end up when I say “just one episode”.',value:'netflix.com, hulu.com, disneyplus.com, primevideo.com, max.com, peacocktv.com',keywords:'television tv films movies entertainment'},
 {id:'leko_community_browser_apps',label:'Backup browsers',scope:'apps',icon:'Globe',initial:true,description:'I kept switching browsers to get around my own rules. Not anymore.',value:'Google Chrome, Firefox, Brave Browser, Opera, Vivaldi, Microsoft Edge, Tor Browser',keywords:'browser bypass alternatives'},
 {id:'leko_community_streaming_apps',label:'Couch apps',scope:'apps',icon:'VideoTask',description:'The apps I watch movies and shows with.',value:'TV, Plex, Kodi, VLC media player',keywords:'tv movies video media'},
 {id:'leko_community_social_sites',label:'Doomscroll sites',scope:'sites',icon:'LayoutGrid',description:'The six feeds that used to eat my whole morning.',value:'reddit.com, instagram.com, facebook.com, x.com, threads.net, pinterest.com',keywords:'social networking doomscroll'},
 {id:'leko_community_shortvideo_sites',label:'Endless short videos',scope:'sites',icon:'Play',description:'Opened one video, looked up, and it was 2 AM.',value:'tiktok.com, youtube.com, instagram.com',keywords:'shorts reels videos'},
 {id:'leko_community_messaging_apps',label:'Group chats',scope:'apps',icon:'MessageCircle',description:'For deep work. They can wait an hour.',value:'Discord, Telegram, WhatsApp, Slack, Messages',keywords:'social chats messaging'},
 {id:'leko_community_games_apps',label:'Game launchers',scope:'apps',icon:'Gamepad2',description:'If the launcher won’t open, I don’t start a game. Simple as that.',value:'Steam, Epic Games Launcher, Battle.net, GOG Galaxy, Roblox',keywords:'games gaming'},
 {id:'leko_community_network_apps',label:'VPN loopholes',scope:'apps',icon:'ShieldCheck',description:'How I used to sneak past my own blocks. Skip it if you need a VPN for work.',value:'WireGuard, OpenVPN Connect, Tunnelblick',keywords:'vpn proxy network bypass'},
 {id:'leko_community_shopping_sites',label:'Impulse buy sites',scope:'sites',icon:'ShoppingBag',description:'My bank account asked me to share this one.',value:'amazon.com, ebay.com, etsy.com, walmart.com, temu.com',keywords:'impulse purchases shopping storefronts'},
 {id:'leko_community_news_sites',label:'Headline sites',scope:'sites',icon:'Globe',description:'I still read the news, just not forty times a day.',value:'cnn.com, bbc.com, news.google.com, news.yahoo.com, reuters.com',keywords:'news politics headlines'},
 {id:'leko_community_video_topics',label:'Binge watching',scope:'topics',icon:'VideoTask',description:'Finds shows and movies by topic, even on sites nobody put on a list.',value:'movie streaming, TV episodes, entertainment video',keywords:'tv movies entertainment streaming'}
];
const communityById=Object.fromEntries(communityPacks.map(p=>[p.id,p]));
const communityKey=p=>({apps:'APPS',sites:'SITES',topics:'TOPICS'})[p.scope];
const communityScope=p=>({apps:'Apps',sites:'Websites',topics:'Website topics'})[p.scope];
for(const p of communityPacks){
 p.config=p.id.replace('leko_community_','').replaceAll('_','-')+'.json';p.version='1.0.0';
 add(p.id,'community',p.label,'target',T,[text('LIBRARY_ID',p.id),text('VERSION',p.version),text('CONFIG',p.config),text(communityKey(p),p.value)]);
 specs[p.id].communityPack=p
}
const initialCommunity=communityPacks.filter(p=>p.initial).map(p=>p.id);
