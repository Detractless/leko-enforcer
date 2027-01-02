// The only link between the page and Leko. The page asks, the window answers; the page never
// touches a file itself. Opened in a plain browser, it falls back to the browser's own storage.
window.lekoBridge=(()=>{
 const start=window.lekoStart||{},inWindow=!!window.lekoStart&&!!window.ipc?.postMessage;
 const names={'leko.spaces.1':'workspace','leko.preferences.2':'preferences'};
 const waiting=new Map(),unsaved=new Map();
 // Starting from the clock, a late answer to a page that was reloaded never fits a new request.
 let next=Date.now(),timer=0,refused=!!start.savesRefused;
 document.body.classList.toggle('inWindow',inWindow);

 function request(ask,data={}){
  if(!inWindow)return Promise.reject(Error('This works in the Leko window only.'));
  const id=next++;
  return new Promise((done,failed)=>{
   waiting.set(id,{done,failed});
   window.ipc.postMessage(JSON.stringify({id,ask,...data}))
  })
 }
 // The window calls this once for each request.
 function answer(id,ok,value){
  const ask=waiting.get(id);if(!ask)return;
  waiting.delete(id);
  if(ok)ask.done(value);else ask.failed(Error(value))
 }

 function read(key){
  if(inWindow)return start[names[key]]??null;
  try{return JSON.parse(localStorage.getItem(key))}catch{return null}
 }
 // Returns false once saving has failed, so the page can warn. Saves are gathered for a moment
 // because dragging and scrolling ask for many in a row.
 function keep(key,value){
  if(!inWindow){
   try{localStorage.setItem(key,JSON.stringify(value));return true}catch{return false}
  }
  if(names[key]){
   unsaved.set(names[key],value);
   if(!timer)timer=setTimeout(saveNow,250)
  }
  return !refused
 }
 function saveNow(){
  clearTimeout(timer);timer=0;
  const saves=[...unsaved].map(([key,value])=>request('save-canvas',{key,value}).then(()=>{refused=false},()=>{refused=true}));
  unsaved.clear();
  return Promise.all(saves)
 }
 // Before a reload or a close the window waits for this.
 function flush(reason){
  return saveNow().then(()=>request('flush-done',{reason}))
 }

 function report(text){
  if(inWindow)request('page-error',{text:String(text).slice(0,2000)}).catch(()=>{})
 }
 window.addEventListener('error',e=>report(e.message?e.message+' ('+(e.filename||'')+':'+(e.lineno||0)+')':'Could not load '+(e.target?.src||e.target?.href||'a file')),true);
 window.addEventListener('unhandledrejection',e=>report('Unhandled: '+(e.reason?.message||e.reason)));
 document.addEventListener('securitypolicyviolation',e=>report('Blocked by the page rules: '+e.violatedDirective+' '+e.blockedURI));
 window.addEventListener('pagehide',()=>{if(unsaved.size)saveNow()});

 return {inWindow,practice:!!start.practice,notice:start.notice||'',enforced:start.enforced||[],request,answer,read,keep,flush}
})();
