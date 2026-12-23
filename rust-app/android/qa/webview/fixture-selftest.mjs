import assert from 'node:assert/strict';
import {scenario,ORIGIN,PROFILE,DASH,routes} from './fixtures.mjs';
const repo=process.argv[2];let checks=0;
for(const name of ['bootstrap','delayed-profile','same-document','wrong-final-uid','missing-profile-uid']){
  const s=scenario(name,repo);
  for(const url of ['https://attacker.invalid/',ORIGIN+'/unknown',ORIGIN+PROFILE+'?uid=X',ORIGIN+PROFILE+'#x']){assert.equal(s.response(url),null);checks++;}
  assert.equal(s.response(ORIGIN+PROFILE,'POST'),null);checks++;
  assert.match(s.response(ORIGIN+'/').body,/fixture-login/);checks++;
  assert.equal(s.response(ORIGIN+DASH).kind,'dashboard');checks++;
  const first=s.response(ORIGIN+PROFILE);assert.equal(first.final,false);checks++;
  const last=s.response(ORIGIN+PROFILE);assert.equal(last.final,true);checks++;
  if(name==='wrong-final-uid'){assert.match(last.body,/OTHER002/);checks++;}
  for(const [key,route]of Object.entries(routes)){assert.equal(s.response(ORIGIN+route).kind,key);checks++;}
}
console.log(JSON.stringify({fixtureAssertions:checks,androidExecuted:false,networkRequests:0}));
