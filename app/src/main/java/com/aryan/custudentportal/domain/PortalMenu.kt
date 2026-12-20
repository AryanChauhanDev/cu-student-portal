package com.aryan.custudentportal.domain

import org.json.JSONArray

object PortalMenu {
    fun click(keywords: List<String>) = """
(function(keys){
  if(window.top!==window || !['https://students.cuchd.in','https://uims.cuchd.in'].includes(location.origin))return 'blocked';
  const visible=e=>e.getClientRects().length && getComputedStyle(e).visibility==='visible';
  if(Array.from(document.querySelectorAll('input[type=password]')).some(visible))return 'blocked';
  const buttons=document.querySelectorAll('a,button,[role=link],[role=menuitem],[role=button],li[onclick],span[onclick],div[onclick]');
  for(const e of buttons){
    if(!visible(e)||e.disabled||e.type==='submit'||e.getAttribute('aria-disabled')==='true')continue;
    const href=e.getAttribute('href');
    if(href && new URL(href,location.href).origin!==location.origin)continue;
    const text=(e.innerText||e.getAttribute('aria-label')||'').trim().toLowerCase()
      .replace(/[-_\s]+/g,' ').replace(/\s*\(\d+\)$/,'').trim();
    if(keys.some(k=>[k,'my '+k,k+' details',k+' report','view '+k,'student '+k].includes(text))){
      e.click();
      return 'clicked';
    }
  }
  return 'notfound';
})
""" + "(" + JSONArray(keywords) + ")"
}
