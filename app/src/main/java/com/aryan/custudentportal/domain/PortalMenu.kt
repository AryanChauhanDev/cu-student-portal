package com.aryan.custudentportal.domain

import org.json.JSONArray

object PortalMenu {
    enum class Action { OPENED, EXPANDED, RETRY, UNAVAILABLE, BLOCKED }

    fun decode(raw: String?): Action = when (raw) {
        "\"clicked\"" -> Action.OPENED
        "\"expanded\"" -> Action.EXPANDED
        "\"blocked\"" -> Action.BLOCKED
        else -> Action.UNAVAILABLE
    }

    /** Navigate via existing read-only portal links or disclose their menu. Never submit forms. */
    fun click(keywords: List<String>) = """
(function(keys){
  if(window.top!==window || !['https://students.cuchd.in','https://uims.cuchd.in'].includes(location.origin))return 'blocked';
  const visible=e=>{
    if(!e.getClientRects().length||getComputedStyle(e).visibility!=='visible')return false;
    const closed=e.closest?.('details:not([open])');
    return !closed || closed.querySelector('summary')?.contains(e);
  };
  const docs=[document];
  for(let i=0;i<docs.length && docs.length<12;i++){
    for(const frame of docs[i].querySelectorAll('iframe,frame')){
      if(!visible(frame))continue;
      try{
        if(frame.contentWindow && (frame.contentWindow.location.origin===location.origin || ['about:blank','about:srcdoc'].includes(frame.contentWindow.location.href)) && frame.contentDocument)
          docs.push(frame.contentDocument);
      }catch(_){}
      if(docs.length>=12)break;
    }
  }
  for(const doc of docs){
    if(Array.from(doc.querySelectorAll('input[type=password]')).some(visible) ||
       /\b(enter\s+(user\s*id|uid|captcha)|session\s+expired|sign\s+in\s+again)\b/i.test(doc.body?.innerText||''))return 'blocked';
  }
  const norm=s=>(s||'').toLowerCase().replace(/\(\s*\d+\s*\)\s*$/,'')
    .replace(/[^a-z0-9]+/g,' ').trim().replace(/\s+/g,' ');
  const labels=e=>[e.innerText,e.textContent,e.getAttribute('aria-label'),e.getAttribute('title')].map(norm).filter(Boolean);
  const matches=e=>labels(e).some(text=>keys.some(key=>{
    const k=norm(key);
    return [k,'my '+k,k+' details',k+' report','view '+k,'student '+k,k+' status'].includes(text);
  }));
  const safe=e=>{
    if(e.disabled||e.type==='submit'||e.type==='reset'||e.getAttribute('aria-disabled')==='true')return false;
    const href=e.getAttribute('href');
    if(!href||href.startsWith('#'))return true;
    if(/^javascript:\s*void\s*\(\s*0\s*\)\s*;?$/i.test(href))return true;
    // ASP.NET links can navigate by a named postback. Only the exact allowed section label
    // may activate one, never an arbitrary javascript URL.
    if(/^javascript:__doPostBack\('[\w$:.]+',''\);?$/i.test(href))return matches(e);
    try{
      const u=new URL(href,e.ownerDocument?.baseURI||location.href);
      return ['https://students.cuchd.in','https://uims.cuchd.in'].includes(u.origin) &&
        !u.username && !u.password && !/(?:logout|signout|delete|submit|apply|paynow|reset)/i.test(u.pathname);
    }catch(_){return false;}
  };
  const selector='a,button,[role=link],[role=menuitem],[role=button],li[onclick],span[onclick],div[onclick]';
  const hiddenTargets=[];
  for(const doc of docs){
    for(const e of doc.querySelectorAll(selector)){
      if(!matches(e)||!safe(e))continue;
      if(visible(e)){
        e.click();
        return 'clicked';
      }
      hiddenTargets.push(e);
    }
  }
  // Prefer a disclosure associated with the hidden target. This leaves other menus alone.
  const toggleSelector='summary,[aria-expanded=false],[data-bs-toggle=collapse],[data-toggle=collapse],[data-bs-toggle=dropdown],[data-toggle=dropdown],.dropdown-toggle';
  for(const target of hiddenTargets){
    for(let parent=target.parentElement;parent && parent!==target.ownerDocument.body;parent=parent.parentElement){
      for(const toggle of parent.querySelectorAll(toggleSelector)){
        if(toggle===target||!visible(toggle)||!safe(toggle)||toggle.getAttribute('aria-expanded')==='true')continue;
        const id=toggle.getAttribute('aria-controls');
        if(id && !target.ownerDocument.getElementById(id)?.contains(target))continue;
        if(!id && !toggle.parentElement?.contains(target))continue;
        if(toggle.tagName==='SUMMARY' && !toggle.parentElement.contains(target))continue;
        toggle.click();
        return 'expanded';
      }
    }
  }
  // Responsive navigation may not mount its links until the menu is opened.
  const menuLabels=['menu','open menu','toggle menu','navigation','toggle navigation','open navigation','student menu','main menu','academics','academic','student services','academic services','examination','student facilitation','reports'];
  for(const doc of docs){
    const toggles=doc.querySelectorAll('[aria-expanded=false],[aria-haspopup=menu],[data-bs-toggle=collapse],[data-toggle=collapse],.navbar-toggler,.menu-toggle,.sidebar-toggle,.hamburger,.nav-toggle,#sidebarCollapse,button[aria-label],a[aria-label],[role=button][aria-label]');
    for(const toggle of toggles){
      if(!visible(toggle)||!safe(toggle)||toggle.getAttribute('aria-expanded')==='true')continue;
      const controlled=toggle.getAttribute('aria-controls');
      if(controlled && doc.getElementById(controlled) && visible(doc.getElementById(controlled)))continue;
      if(!labels(toggle).some(text=>menuLabels.includes(text)) &&
         !toggle.matches('.navbar-toggler,.menu-toggle,.sidebar-toggle,.hamburger,.nav-toggle,#sidebarCollapse'))continue;
      toggle.click();
      return 'expanded';
    }
  }
  return 'notfound';
})
""" + "(" + JSONArray(keywords) + ")"
}
