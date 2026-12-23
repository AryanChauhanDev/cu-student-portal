// Synthetic data only. Profile DOM shape derives from public implementation
// references in README; these values do not belong to any real student.
import fs from 'node:fs';
export const ORIGIN = 'https://students.cuchd.in';
export const PROFILE = '/student/frmStudentProfile.aspx';
export const DASH = '/student/StudentHome.aspx';
export const UID = 'TEST001';
export const routes = {
  attendance:'/student/frmStudentCourseWiseAttendanceSummary.aspx',
  timetable:'/student/frmMyTimeTable.aspx', marks:'/student/frmStudentMarksView.aspx',
  syllabus:'/student/frmMyCourse.aspx', result:'/student/Result.aspx',
  'date-sheet':'/student/frmStudentDatesheet.aspx', notices:'/student/Notices.aspx',
  messages:'/student/Messages.aspx', fees:'/student/FeeDetails.aspx',
  leaves:'/student/LeaveHistory.aspx', 'hostel-mess':'/student/HostelDetails.aspx',
};
const labels = {attendance:'Attendance',timetable:'My Time Table',marks:'Marks View',
  syllabus:'Course Content',result:'Semester Grade Card','date-sheet':'Exam Schedule',
  notices:'Announcements',messages:'Inbox',fees:'Fee Details',leaves:'Leave Status','hostel-mess':'Hostel and Mess'};
const esc = s => String(s).replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;').replaceAll('"','&quot;');
const menu = () => '<nav><a href="'+PROFILE+'">My Profile</a> '+Object.entries(routes)
  .map(([key,path])=>`<a href="${path}">${labels[key]}</a>`).join(' ')+'</nav>';
const css = `<style>body{font:16px sans-serif;padding:18px;color:#111;background:white} a,button{display:inline-block;padding:12px;border:1px solid #777;margin:4px} .row{display:block;min-height:26px}.col-sm-4,.col-sm-8{display:inline-block;min-width:150px;vertical-align:top}table{border-collapse:collapse}td,th{border:1px solid;padding:5px}</style>`;
const page = body => '<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Synthetic CUIMS fixture</title><link rel="icon" href="data:,">'+css+body;
const profile = (uid=UID) => `<div class="stuProfileData"><div class="row"><div class="col-md-5 col-xs-6">${[['UID:',uid],['Name:','Fixture Student'],['Programme:','Bachelor of Fixture Studies'],['Class Section:','QA-1']].map(([l,v])=>`<div class="row"><div class="col-sm-4"><span><b>${l}</b></span></div><div class="col-sm-8"><b><span>${v}</span></b></div></div>`).join('')}</div></div></div>`;
const table = rows => '<table><thead><tr>'+rows[0].map(x=>`<th>${esc(x)}</th>`).join('')+'</tr></thead><tbody>'+rows.slice(1).map(row=>'<tr>'+row.map(x=>`<td>${esc(x)}</td>`).join('')+'</tr>').join('')+'</tbody></table>';
export function scenario(name, repo) {
  const allowed = ['bootstrap','delayed-profile','same-document','wrong-final-uid','missing-profile-uid'];
  if (!allowed.includes(name)) throw Error('Unknown scenario');
  const raw=JSON.parse(fs.readFileSync(repo+'/app/src/test/resources/portal-pages.json','utf8'));
  const visited=[]; let profileGets=0;
  const dashboard='<h1>Student Home</h1>'+menu();
  const signIn=name==='same-document'
    ? '<input type="password" aria-label="Synthetic credential control"><button id="fixture-login" onclick="document.body.innerHTML='+esc(JSON.stringify(dashboard))+'">Complete synthetic sign-in</button>'
    : '<input type="password" aria-label="Synthetic credential control"><a id="fixture-login" href="'+DASH+'">Complete synthetic sign-in</a>';
  function response(url, method='GET') {
    if (method !== 'GET') return null;
    let parsed; try {parsed=new URL(url)} catch {return null}
    if(parsed.origin!==ORIGIN || parsed.search || parsed.hash) return null;
    const path=parsed.pathname;
    if(path==='/') return {body:page(signIn), kind:'login'};
    if(path===DASH) {visited.push('dashboard'); return {body:page(dashboard), kind:'dashboard'};}
    if(path===PROFILE) {
      profileGets++; visited.push('profile');
      const uid = name==='missing-profile-uid' ? '' : name==='wrong-final-uid'&&profileGets>1 ? 'OTHER002' : UID;
      let body=profile(uid);
      if(name==='delayed-profile'&&profileGets===1) {
        body='<h2>My Profile</h2><main id="late">Loading profile…</main><script>setTimeout(()=>document.getElementById("late").innerHTML='+JSON.stringify(profile(uid)).replaceAll('</','<\/')+',1500)</script>';
      }
      return {body:page(body+menu()),kind:'profile',final:profileGets>1};
    }
    const key=Object.keys(routes).find(k=>routes[k]===path);
    if(!key)return null;
    visited.push(key);
    const alias={'date-sheet':'datesheet','hostel-mess':'hostel'}[key]||key;
    const identity='';
    // All academic pages are UID-less in the bootstrap chain.
    return {body:page('<h1>'+labels[key]+'</h1>'+identity+table(raw[alias])+(key==='result'?'<p>CGPA: 8.25</p>':'')+menu()),kind:key};
  }
  return {name,response,visited,expectedSave:!['wrong-final-uid','missing-profile-uid'].includes(name),get profileGets(){return profileGets}};
}
