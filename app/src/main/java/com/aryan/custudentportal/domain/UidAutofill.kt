package com.aryan.custudentportal.domain

import org.json.JSONObject

/**
 * Builds the JS that fills ONLY the UID/User Id field on the official CUIMS
 * page and, once filled, clicks the NEXT button exactly once so the user
 * lands directly on the password + captcha step.
 *
 * Safety: password/captcha fields are never read or written, the final
 * login/submit button is never clicked, and nothing runs unless the user
 * saved a UID in-app and tapped "Login with CUIMS" himself.
 *
 * Returns one of: "password" (already on password step), "next" (UID filled
 * and NEXT clicked), "filled" (UID filled, no NEXT button found yet),
 * "already" (UID field already had a value, NEXT clicked if present),
 * "notfound" (UID field not rendered yet — caller should retry).
 */
object UidAutofill {
    fun script(uid: String): String {
        val quoted = JSONObject.quote(uid.trim())
        return """
        (function(){
          if(!['https://students.cuchd.in','https://uims.cuchd.in'].includes(location.origin))return 'notfound';
          var uidValue=$quoted;
          function visible(e){return !!(e.offsetWidth||e.offsetHeight||e.getClientRects().length);}
          var els=document.querySelectorAll('input');
          for(var i=0;i<els.length;i++){
            if((els[i].type||'').toLowerCase()==='password'&&visible(els[i]))return 'password';
          }
          var target=null;
          for(var i=0;i<els.length;i++){
            var e=els[i];var t=(e.type||'text').toLowerCase();
            if(t==='password'||t==='hidden'||t==='submit'||t==='button'||t==='checkbox'||t==='radio'||t==='file')continue;
            var hay=((e.id||'')+' '+(e.name||'')+' '+(e.placeholder||'')+' '+(e.getAttribute('aria-label')||'')).toLowerCase();
            if(/captcha|password|otp/.test(hay))continue;
            if(/user|uid|login/.test(hay)){target=e;break;}
          }
          if(!target)return 'notfound';
          var already=!!target.value;
          if(!already){
            var setter=Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype,'value').set;
            setter.call(target,uidValue);
            target.dispatchEvent(new Event('input',{bubbles:true}));
            target.dispatchEvent(new Event('change',{bubbles:true}));
            target.dispatchEvent(new KeyboardEvent('keyup',{bubbles:true}));
            if(target.value!==uidValue)return 'notfound';
          }
          if(window.__cuNextClicked)return already?'already':'filled';
          var btns=document.querySelectorAll('button,input[type=submit],input[type=button],a');
          for(var j=0;j<btns.length;j++){
            var b=btns[j];
            var label=((b.innerText||b.textContent||b.value||'')+'').trim().toUpperCase();
            if(label==='NEXT'&&visible(b)&&!b.disabled){
              window.__cuNextClicked=true;
              b.click();
              return 'next';
            }
          }
          return already?'already':'filled';
        })()
        """.trimIndent()
    }
}
