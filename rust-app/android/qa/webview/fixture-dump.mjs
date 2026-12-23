import {scenario,ORIGIN,PROFILE,DASH,routes} from './fixtures.mjs';
const result={ORIGIN,PROFILE,DASH,routes,cases:{}};
for(const name of ['bootstrap','delayed-profile','same-document','wrong-final-uid','missing-profile-uid']){
  const s=scenario(name,process.argv[2]);
  const pages={'/':s.response(ORIGIN+'/').body,[DASH]:s.response(ORIGIN+DASH).body};
  pages[PROFILE]=s.response(ORIGIN+PROFILE).body;
  const final=s.response(ORIGIN+PROFILE).body;
  for(const route of Object.values(routes))pages[route]=s.response(ORIGIN+route).body;
  result.cases[name]={pages,final};
}
console.log(JSON.stringify(result));
