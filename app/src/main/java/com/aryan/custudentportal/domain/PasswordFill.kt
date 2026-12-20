package com.aryan.custudentportal.domain

import org.json.JSONObject

/** Probe without a secret, then recheck the identical origin, form and UID before filling. */
object PasswordFill {
    private const val FORM = """
(function(uid,expected,password){
  if(window.top!==window || !uid || !['https://students.cuchd.in','https://uims.cuchd.in'].includes(location.origin)) return false;
  const visible=e=>e.getClientRects().length && getComputedStyle(e).visibility==='visible';
  const passwords=Array.from(document.querySelectorAll('input[type=password]')).filter(visible);
  if(passwords.length!==1)return false;
  const field=passwords[0], form=field.form;
  if(!form || field.disabled || field.readOnly || field.value || field.autocomplete==='new-password')return false;
  const action=new URL(form.action,location.href);
  if(form.method!=='post'||action.origin!==location.origin||action.username||action.password)return false;
  const buttons=Array.from(form.querySelectorAll('button,input[type=submit]')).filter(visible);
  if(!buttons.some(b=>/^(log\s*in|sign\s*in)$/i.test((b.innerText||b.value||'').trim())))return false;
  if(buttons.some(b=>b.formAction && b.hasAttribute('formaction') && new URL(b.formAction,location.href).origin!==location.origin))return false;
  const users=Array.from(form.querySelectorAll('input')).filter(e=>
    /^(text|email|hidden)$/.test(e.type) && (visible(e)||e.type==='hidden') &&
    /^(uid|userid|username|loginid|txtuserid|txtuid|txtusername)$/i.test((e.id||e.name||e.placeholder||'').replace(/[\s_-]/g,'')));
  if(users.length>1 || users.some(e=>e.value && e.value.trim()!==uid))return false;
  const scope=JSON.stringify([location.origin,location.pathname,action.pathname,form.id,field.name,field.id]);
  if(expected===null)return scope;
  if(expected!==scope || !password)return false;
  if(users.length && !users[0].value){
    const user=users[0];
    if(user.disabled||user.readOnly||user.type==='hidden')return false;
    user.value=uid;
    user.dispatchEvent(new Event('input',{bubbles:true}));
    user.dispatchEvent(new Event('change',{bubbles:true}));
    if(!field.isConnected || field.form!==form || form.method!=='post' || form.action!==action.href || user.value!==uid)return false;
  }
  field.value=password;
  field.dispatchEvent(new Event('input',{bubbles:true}));
  field.dispatchEvent(new Event('change',{bubbles:true}));
  return true;
})
"""
    fun probe(uid: String) = FORM + "(" + JSONObject.quote(uid) + ",null,null)"
    fun script(uid: String, scope: String, password: String) =
        FORM + listOf(uid,scope,password).joinToString(",", "(", ")") { JSONObject.quote(it) }
}
