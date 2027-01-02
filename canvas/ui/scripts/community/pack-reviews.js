// Invented ratings and reviews, only here to show how a filled community looks. Real ones have to replace them before release.
// ratings: how many people gave 5, 4, 3, 2 and 1 stars. reviews: who, stars, when, what they wrote.
const packReviews={
 leko_community_adult_topics:{ratings:[1312,304,96,41,58],reviews:[
  ['Renata',5,'2 weeks ago','Site lists never worked for me because there was always another site. This one goes by what’s on the page.'],
  ['old.oak',5,'1 month ago','Set it up for myself in January. I don’t think about it anymore, which is the point.'],
  ['dev_marcus',3,'2 months ago','Works, but it also caught a sex education article I needed for class.'],
  ['Hana L.',4,'3 months ago','Does what it says. I paired it with a partner password and that made the difference.']]},
 leko_community_streaming_sites:{ratings:[604,188,71,22,19],reviews:[
  ['Wes',5,'5 days ago','I use this on weeknights only. I’m finally asleep before midnight.'],
  ['Carla P.',4,'3 weeks ago','All the big ones are in here. I had to block Crunchyroll separately.'],
  ['tinyorbit',5,'1 month ago','“Just one episode” is exactly my problem too. Thank you for this.'],
  ['Greg',3,'2 months ago','Good list, but my family watches on the same computer, so I turn it off on Fridays.']]},
 leko_community_browser_apps:{ratings:[171,39,14,6,8],reviews:[
  ['nightowl_ana',5,'1 week ago','Called me out. I had three browsers installed just for cheating.'],
  ['Felix',4,'1 month ago','Remember that it includes Chrome, so don’t add it if that’s your main one.'],
  ['moss.and.rain',5,'2 months ago','Pairs really well with any website block. Closes the back door.']]},
 leko_community_streaming_apps:{ratings:[48,17,9,2,1],reviews:[
  ['Priya N.',5,'2 weeks ago','Small list, but it’s everything I use. Plex was the one that got me.'],
  ['Owen T.',4,'1 month ago','Nice and simple. VLC being in there surprised me, since I use it for lectures.'],
  ['junebug',4,'3 months ago','Goes well with my movie night list if you want sites and apps covered.']]},
 leko_community_social_sites:{ratings:[901,233,64,30,27],reviews:[
  ['Marisol',5,'3 days ago','My mornings are mine again. I made coffee AND drank it hot.'],
  ['Theo',5,'2 weeks ago','Two weeks in and I stopped typing “r” in the address bar without thinking.'],
  ['quiet.mornings',4,'1 month ago','I only run it until noon. All day was too much for me.'],
  ['Kofi A.',3,'2 months ago','Half of my hobby questions are answered on Reddit, so I need a pass now and then.']]},
 leko_community_shortvideo_sites:{ratings:[388,121,77,52,40],reviews:[
  ['Lena',5,'4 days ago','Opened this page at 1:40 AM. Added it. Went to bed.'],
  ['dev_marcus',2,'3 weeks ago','Heads up, it blocks all of YouTube and not only Shorts. Look at the short videos mod instead.'],
  ['Jonah R.',4,'1 month ago','The first three days were rough. Now I barely notice it.'],
  ['tinyorbit',5,'2 months ago','I got about an hour a day back.']]},
 leko_community_messaging_apps:{ratings:[96,41,18,5,4],reviews:[
  ['old.oak',5,'1 week ago','On from nine to eleven. Nobody has complained yet.'],
  ['Carla P.',3,'1 month ago','I had to leave it off at work because my team lives in Slack.'],
  ['Renata',5,'2 months ago','Turns out nothing in the group chat was ever urgent.']]},
 leko_community_games_apps:{ratings:[297,84,31,12,9],reviews:[
  ['halfpastnine',5,'6 days ago','Simple and it works. One extra step is all it takes for me to do something else.'],
  ['Theo',4,'3 weeks ago','Covers the launchers. Games you start straight from the desktop still open.'],
  ['bexley',5,'1 month ago','Used it through exam season and passed everything.'],
  ['Greg',4,'3 months ago','Happy with it. I let myself play on weekends.']]},
 leko_community_network_apps:{ratings:[21,6,5,3,2],reviews:[
  ['Felix',5,'2 weeks ago','If you know, you know.'],
  ['Hana L.',2,'1 month ago','My company needs a VPN, so this isn’t for me. At least the description warns you.'],
  ['Wes',4,'2 months ago','The last loophole I had left.']]},
 leko_community_shopping_sites:{ratings:[133,42,15,4,6],reviews:[
  ['Lena',5,'1 week ago','I saved more this month than in the whole spring.'],
  ['moss.and.rain',4,'3 weeks ago','If I still want it after a day, I go and get it. Usually I don’t.'],
  ['Tomasz K.',4,'2 months ago','Works well. I’d love a version with clothing stores.']]},
 leko_community_news_sites:{ratings:[37,18,8,2,3],reviews:[
  ['quiet.mornings',5,'2 weeks ago','I read the paper once in the evening now. Much calmer.'],
  ['Owen T.',3,'1 month ago','Mostly US and UK sites. I added the local ones myself.'],
  ['Marisol',4,'3 months ago','Helped a lot during election season.']]},
 leko_community_video_topics:{ratings:[5,3,2,1,0],reviews:[
  ['junebug',5,'1 week ago','Caught a site I had never even heard of.'],
  ['Felix',3,'3 weeks ago','A bit eager. It stopped me on a movie review once.']]},
 leko_mod_shorts:{ratings:[566,142,47,19,16],reviews:[
  ['nightowl_ana',5,'3 days ago','I keep the videos I follow and lose the endless feed. Perfect.'],
  ['Carla P.',5,'2 weeks ago','I didn’t want to block whole sites. This is the middle ground I was after.'],
  ['dev_marcus',4,'1 month ago','Much better for me than blocking all of YouTube.'],
  ['Greg',4,'2 months ago','The page looks a little empty at first. You get used to it.']]},
 leko_mod_followers:{ratings:[241,58,22,7,5],reviews:[
  ['Renata',5,'1 week ago','I didn’t know how often I checked until the number was gone.'],
  ['Priya N.',5,'1 month ago','Posting feels like it did ten years ago.'],
  ['Theo',3,'2 months ago','Nice idea, but I run a shop page and need the count sometimes.']]},
 leko_mod_autoplay:{ratings:[402,109,28,9,11],reviews:[
  ['tinyorbit',5,'5 days ago','Such a small thing and it changed my evenings.'],
  ['halfpastnine',5,'3 weeks ago','The episode ends, it’s quiet, and I notice I’m tired.'],
  ['Hana L.',4,'1 month ago','Great for video. I wish there was one for podcasts.']]},
 leko_mod_dim:{ratings:[78,31,12,4,1],reviews:[
  ['Owen T.',5,'2 weeks ago','I get headaches from white pages at night. This helps.'],
  ['bexley',4,'1 month ago','Lovely in the evening. Turn it off before you edit photos.'],
  ['Lena',4,'3 months ago','Soft without making everything look yellow.']]},
 leko_mod_badges:{ratings:[169,47,16,6,3],reviews:[
  ['Kofi A.',5,'1 week ago','No red dots, no urge to open anything.'],
  ['moss.and.rain',5,'1 month ago','I check my messages when I decide to. Feels good.'],
  ['Jonah R.',3,'2 months ago','I missed a message from my landlord, so now I only use it in the mornings.']]}
};
const ratingCount=id=>packReviews[id].ratings.reduce((sum,n)=>sum+n,0);
const ratingAverage=id=>packReviews[id].ratings.reduce((sum,n,i)=>sum+n*(5-i),0)/ratingCount(id);
