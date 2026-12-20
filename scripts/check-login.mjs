// Execute the app's embedded scripts against synthetic DOM objects only.
import assert from "node:assert/strict";
import fs from "node:fs";
import vm from "node:vm";
const source = name => fs.readFileSync(new URL("../app/src/main/java/com/aryan/custudentportal/domain/"+name+".kt",import.meta.url),"utf8");
const script = name => source(name).split('"""')[1];
const password = script("PasswordFill").replace('${JSONObject.quote(password)}',JSON.stringify("fixture"));
const probe = script("LoginDetect");
const origin = "https://students.cuchd.in";
let count=0;
for (const site of [origin,"https://uims.cuchd.in","https://example.invalid","http://students.cuchd.in"]) {
  for (const state of ["ready","hidden","disabled","existing","readonly","foreign","get","multiple","none","new"]) {
    const field={value:state==="existing"?"existing":"",disabled:state==="disabled",readOnly:state==="readonly",
      autocomplete:state==="new"?"new-password":"current-password",getClientRects:()=>state==="hidden"?[]:[{}],
      form:{action:state==="foreign"?"https://example.invalid/login":site+"/login",method:state==="get"?"get":"post"},
      dispatchEvent(){}};
    const window={};window.top=window;
    const context={window,location:{origin:site,href:site+"/login"},URL,Event,
      document:{querySelectorAll:()=>state==="none"?[]:state==="multiple"?[field,field]:[field],body:{innerText:"Sample"}},
      getComputedStyle:()=>({visibility:"visible"})};
    const allowed=state==="ready" && [origin,"https://uims.cuchd.in"].includes(site);
    assert.equal(vm.runInNewContext(password,context),allowed);
    assert.equal(field.value,allowed?"fixture":state==="existing"?"existing":"");
    assert.equal(JSON.parse(vm.runInNewContext(probe,context)).pw,!["none","hidden"].includes(state));
    count++;
  }
}
console.log(count+" synthetic password-fill and visibility cases passed");
