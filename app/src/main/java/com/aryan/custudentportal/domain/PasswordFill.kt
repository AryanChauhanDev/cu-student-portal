package com.aryan.custudentportal.domain

import org.json.JSONObject

object PasswordFill {
    // Only invoked on a user tap. Never submit or interact with CAPTCHA.
    fun script(password: String) = """
        (function(){
          if(window.top!==window || !['https://students.cuchd.in','https://uims.cuchd.in'].includes(location.origin))return false;
          const inputs=Array.from(document.querySelectorAll('input[type=password]')).filter(
            e=>e.getClientRects().length && getComputedStyle(e).visibility==='visible');
          if(inputs.length!==1)return false;
          const field=inputs[0];
          if(field.disabled||field.readOnly||field.value||field.autocomplete==='new-password')return false;
          if(field.form && (field.form.method!=='post'||new URL(field.form.action,location.href).origin!==location.origin))return false;
          field.value=${JSONObject.quote(password)};
          field.dispatchEvent(new Event('input',{bubbles:true}));
          field.dispatchEvent(new Event('change',{bubbles:true}));
          return true;
        })()
    """.trimIndent()
}
