// Execute the actual embedded JS with synthetic DOMs. No network or real credentials.
import assert from "node:assert/strict";
import fs from "node:fs";
import vm from "node:vm";
const source = name => fs.readFileSync(new URL("../app/src/main/java/com/aryan/custudentportal/domain/"+name+".kt",import.meta.url),"utf8");
const script = name => source(name).split('"""')[1];
const password = script("PasswordFill");
const probe = script("LoginDetect");
const origin = "https://students.cuchd.in";
let count=0;
const visible=()=>[{}];
function page(site,state){
  const window={};window.top=state==="frame"?{}:window;
  const login={innerText:state==="reset"?"Reset":"Login",getClientRects:visible,click(){assert.fail("submit")}};
  const user={type:"text",id:"uid",value:state==="mismatch"?"other":"",getClientRects:visible,dispatchEvent(){}};
  const captcha={type:"text",id:"captcha",value:"manual",getClientRects:visible,dispatchEvent(){assert.fail("captcha")}};
  const form={id:"login",action:state==="foreign"?"https://example.invalid/login":site+"/login",
    method:state==="get"?"get":"post",querySelectorAll:s=>s==="input"?[user,captcha]:[login],submit(){assert.fail("submit")}};
  const field={type:"password",name:"password",id:"password",isConnected:true,value:state==="existing"?"existing":"",
    disabled:state==="disabled",readOnly:state==="readonly",autocomplete:state==="new"?"new-password":"current-password",
    getClientRects:()=>state==="hidden"?[]:[{}],form:state==="unbound"?null:form,dispatchEvent(){}};
  const context={window,location:{origin:site,pathname:"/login",href:site+"/login"},URL,Event,
      document:{querySelectorAll:()=>state==="none"?[]:state==="multiple"?[field,field]:[field],body:{innerText:"Sample"}},
      getComputedStyle:()=>({visibility:"visible"})};
  return {field,user,captcha,context,run:(...args)=>vm.runInNewContext(password,context)(...args)};
}
for(const site of [origin,"https://uims.cuchd.in","https://example.invalid","http://students.cuchd.in","https://students.cuchd.in.example.invalid"]){
  for(const state of ["ready","hidden","disabled","existing","readonly","foreign","get","multiple","none","new","unbound","frame","reset","mismatch"]){
    const p=page(site,state);
    const binding=p.run("sample",null,null);
    const allowed=state==="ready" && [origin,"https://uims.cuchd.in"].includes(site);
    assert.equal(!!binding,allowed);
    assert.equal(p.run("sample",binding,"fixture"),allowed);
    assert.equal(p.field.value,allowed?"fixture":state==="existing"?"existing":"");
    assert.equal(p.captcha.value,"manual");
    assert.equal(JSON.parse(vm.runInNewContext(probe,p.context)).pw,!["none","hidden"].includes(state));
    count++;
  }
}
const binding=page(origin,"ready").run("sample",null,null);
for (const scenario of ["expired then relogin","empty password","empty uid","other portal","changed path","changed action","changed field"]) {
  const p=page(scenario==="other portal"?"https://uims.cuchd.in":origin,"ready");
  if(scenario==="changed path")p.context.location.pathname="/other";
  if(scenario==="changed action")p.field.form.action=origin+"/reset";
  if(scenario==="changed field")p.field.id="newPassword";
  const ok=scenario==="expired then relogin";
  assert.equal(p.run(scenario==="empty uid"?"":"sample",binding,scenario==="empty password"?"":"fixture"),ok);
  assert.equal(p.user.value,ok?"sample":"");
  assert.equal(p.field.value,ok?"fixture":"");
  assert.equal(p.captcha.value,"manual");
  count++;
}
for (const label of ["Internal Marks","Subject-wise Attendance","Semester Result","Submit Marks","Apply for Leave"]) {
  let clicks=0;
  const item={innerText:label,getClientRects:visible,getAttribute:()=>null,click(){clicks++}};
  const p=page(origin,"none");
  p.context.document.querySelectorAll=s=>s.startsWith('a,button')?[item]:[];
  const actual=vm.runInNewContext(script("PortalMenu"),p.context)(["internal marks","subject wise attendance","semester result","leave"]);
  assert.equal(clicks,/Submit|Apply/.test(label)?0:1);
  assert.equal(actual,clicks?"clicked":"notfound");
  count++;
}
for (const [href,allowed] of [
  ["https://students.cuchd.in/attendance",true],
  ["https://uims.cuchd.in/attendance",true],
  ["https://example.invalid/attendance",false],
  ["https://students.cuchd.in.example.invalid/attendance",false],
  ["https://someone@students.cuchd.in/attendance",false],
  ["https://students.cuchd.in/submitAttendance",false],
  ["javascript:alert(1)",false],
  ["javascript:__doPostBack('Attendance','')",true]
]) {
  let clicks=0;
  const item={innerText:"Attendance",getClientRects:visible,getAttribute:key=>key==="href"?href:null,click(){clicks++}};
  const p=page(origin,"none");
  p.context.document.querySelectorAll=s=>s.startsWith('a,button')?[item]:[];
  const actual=vm.runInNewContext(script("PortalMenu"),p.context)(["attendance"]);
  assert.equal(actual,allowed?"clicked":"notfound");
  assert.equal(clicks,allowed?1:0);
  count++;
}
for(const scenario of ["next","submit","captcha","untrusted","foreign","mismatch","empty","hidden","other field"]){
  class Input {
    getAttribute(){return null}
    get value(){return this.text||""}
    set value(v){this.text=v}
    getClientRects(){return this.hidden?[]:[{}]}
    dispatchEvent(){}
  }
  let clicks=0;
  const p=page(scenario==="untrusted"?"https://example.invalid":origin,"none");
  const form={action:scenario==="foreign"?"https://example.invalid":origin+"/login",querySelectorAll:()=>[button]};
  const button={innerText:"Next",form,type:scenario==="submit"?"submit":"button",getClientRects:visible,click(){clicks++}};
  const user=Object.assign(new Input(),{type:"text",id:scenario==="other field"?"searchUser":"uid",form,hidden:scenario==="hidden"});
  if(scenario==="mismatch")user.value="other";
  const inputs=[user];
  if(scenario==="captcha")inputs.push(Object.assign(new Input(),{type:"text",id:"captcha",form}));
  p.context.window.HTMLInputElement=Input;
  p.context.KeyboardEvent=Event;
  p.context.document.querySelectorAll=()=>inputs;
  const js=script("UidAutofill").replace("$quoted",JSON.stringify(scenario==="empty"?"":"sample"));
  vm.runInNewContext(js,p.context);
  vm.runInNewContext(js,p.context);
  assert.equal(user.value,["next","captcha","submit"].includes(scenario)?"sample":scenario==="mismatch"?"other":"");
  assert.equal(clicks,scenario==="next"?1:0);
  if(inputs.length===2)assert.equal(inputs[1].value,"");
  count++;
}
console.log(count+" browser fixtures passed");
import "./check-extractor.mjs";
