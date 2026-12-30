// Built-in examples for the community catalog. No remote feeds or detection
// service are connected in this canvas prototype. Packs use pinned local configuration references.
const communityPacks=[
 {id:'leko_community_adult_topics',label:'Adult content',scope:'topics',icon:'ShieldBan',initial:true,description:'Topic-based adult content restriction.',value:'sexually explicit images, videos and adult entertainment',keywords:'porn adult nsfw explicit'},
 {id:'leko_community_streaming_sites',label:'Streaming sites',scope:'sites',icon:'VideoTask',initial:true,description:'A starting list of TV and movie streaming sites.',value:'netflix.com, hulu.com, disneyplus.com, primevideo.com, max.com, peacocktv.com',keywords:'television tv films movies entertainment'},
 {id:'leko_community_browser_apps',label:'Alternate browsers',scope:'apps',icon:'Globe',initial:true,description:'Browsers you may want to restrict alongside your primary browser.',value:'Google Chrome, Firefox, Brave Browser, Opera, Vivaldi, Microsoft Edge, Tor Browser',keywords:'browser bypass alternatives'},
 {id:'leko_community_streaming_apps',label:'Streaming apps',scope:'apps',icon:'VideoTask',description:'Media and streaming applications on your device.',value:'TV, Plex, Kodi, VLC media player',keywords:'tv movies video media'},
 {id:'leko_community_social_sites',label:'Social feeds',scope:'sites',icon:'LayoutGrid',description:'Social media and endless scrolling sites.',value:'reddit.com, instagram.com, facebook.com, x.com, threads.net, pinterest.com',keywords:'social networking doomscroll'},
 {id:'leko_community_shortvideo_sites',label:'Short-form video',scope:'sites',icon:'Play',description:'Popular video feeds and video platforms. Included in the versioned example pack.',value:'tiktok.com, youtube.com, instagram.com',keywords:'shorts reels videos'},
 {id:'leko_community_messaging_apps',label:'Messaging & chat',scope:'apps',icon:'MessageCircle',description:'Chat and messaging applications.',value:'Discord, Telegram, WhatsApp, Slack, Messages',keywords:'social chats messaging'},
 {id:'leko_community_games_apps',label:'Game launchers',scope:'apps',icon:'Gamepad2',description:'Game launchers and storefront applications.',value:'Steam, Epic Games Launcher, Battle.net, GOG Galaxy, Roblox',keywords:'games gaming'},
 {id:'leko_community_network_apps',label:'Network utilities',scope:'apps',icon:'ShieldCheck',description:'Optional restrictions on VPN and network utilities. Review before applying.',value:'WireGuard, OpenVPN Connect, Tunnelblick',keywords:'vpn proxy network bypass'},
 {id:'leko_community_shopping_sites',label:'Shopping sites',scope:'sites',icon:'ShoppingBag',description:'Online stores and shopping marketplaces.',value:'amazon.com, ebay.com, etsy.com, walmart.com, temu.com',keywords:'impulse purchases shopping storefronts'},
 {id:'leko_community_news_sites',label:'News & headlines',scope:'sites',icon:'Globe',description:'A starting list for taking a break from news browsing.',value:'cnn.com, bbc.com, news.google.com, news.yahoo.com, reuters.com',keywords:'news politics headlines'},
 {id:'leko_community_video_topics',label:'Entertainment content',scope:'topics',icon:'VideoTask',description:'Topic-based detection for entertainment pages, including unfamiliar sites.',value:'movie streaming, TV episodes, entertainment video',keywords:'tv movies entertainment streaming'}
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
