#!/usr/bin/env python3
"""Read-only CUIMS grade panels using locally intercepted synthetic structures.
Evidence pinned in qa/fixtures/academic-panels/README.md. No live CUIMS request.
"""
import argparse, html, json, subprocess
from pathlib import Path
from playwright.sync_api import sync_playwright
BASE=Path(__file__).resolve().parents[1]
ORIGIN='https://students.cuchd.in'
UID='<dl><dt>Student UID</dt><dd>TEST001</dd></dl>'
CHROME='/workspace/shared/cuims-login-repair-7011f8a-tools/chrome-headless-shell-linux64/chrome-headless-shell'

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--chromium',default=CHROME)
    parser.add_argument('--baseline',action='store_true')
    parser.add_argument('--wire-dir',type=Path)
    args=parser.parse_args()
    asset=BASE/'android/src/main/assets/cuims_visible_section.js'
    script=subprocess.check_output(['git','show','HEAD:rust-app/android/src/main/assets/cuims_visible_section.js'],cwd=BASE).decode() if args.baseline else asset.read_text()
    fixtures={s:(BASE/f'qa/fixtures/academic-panels/{s}.html').read_text() for s in ('marks','result')}
    passed=[]; requests=[]
    with sync_playwright() as pw:
        browser=pw.chromium.launch(executable_path=args.chromium,headless=True,args=['--no-sandbox'])
        ctx=browser.new_context(service_workers='block')
        source={}; unexpected=[]
        def serve(route):
            requests.append(route.request.url)
            if route.request.url not in source:
                unexpected.append(route.request.url);route.abort()
            else:route.fulfill(status=200,content_type='text/html',body=source[route.request.url])
        ctx.route('**/*',serve); tab=ctx.new_page()
        def run(name,section,body=None,identity=UID,route=None,origin=ORIGIN,action='capture'):
            path=route or '/Student/'+('frmStudentMarksView.aspx' if section=='marks' else 'result.aspx')
            source[origin+path]=(fixtures[section] if body is None else body)+identity
            tab.goto(origin+path,wait_until='load')
            result=json.loads(tab.evaluate('args => ('+script+')(...args)',[action,section,origin]))
            assert 'DO-NOT-READ' not in json.dumps(result),(name,result)
            passed.append(name)
            return result
        def rows(result):return [dict(zip(t['headers'],r)) for t in result.get('tables',[]) for r in t['rows']]
        for section in ('marks','result'):
            result=run('faithful_'+section,section)
            if args.baseline:
                assert result=={'ok':False,'error':'wrong_section'},result
            else:
                assert result['ok'] and len(rows(result))==2 and not result['truncated'],result
                if section=='marks':
                    assert rows(result)[0]=={'Exam Name':'Test-1','Max Marks':'20','Marks Obtained':'13','Subject':'Synthetic Theory','Course Code':'99TST-101'},result
                    assert result['selectedSemester'] is None and result['officialCgpa'] is None,result
                else:
                    assert [r['Semester'] for r in rows(result)]==['1','2'],result
                    assert result['officialCgpa']=='7.25' and result['selectedSemester'] is None,result
                    assert all('Grade Point' not in r for r in rows(result)),result
                if args.wire_dir:
                    args.wire_dir.mkdir(parents=True,exist_ok=True)
                    (args.wire_dir/f'{section}.json').write_text(json.dumps(result))
        if args.baseline:
            assert not unexpected; print(json.dumps({'baseline_reproduced':passed,'live':False}));return
        for section in ('marks','result'):
            staged=run('staged_no_uid_'+section,section,identity='',action='staged-capture')
            assert staged['ok'] and staged['identityStatus']=='not-visible' and 'studentUid' not in staged,staged
            assert len(rows(staged))==2,staged
            ordinary=run('ordinary_no_uid_'+section,section,identity='')
            assert ordinary=={'ok':False,'error':'missing_student_uid'},ordinary
            conflict=run('conflicting_uid_'+section,section,identity=UID+'<p>Student UID: TEST002</p>')
            assert conflict=={'ok':False,'error':'ambiguous_student_uid'},conflict
            for extra in ('<input type=password>','<input name=captcha>'):
                active=run('active_login_'+section+extra,section,fixtures[section]+extra)
                assert active=={'ok':False,'error':'sign_in'},active
            for route in ('/Student/other.aspx','/Student/'+('frmStudentMarksView.aspx' if section=='marks' else 'result.aspx')+'?x=1','/bad/result.aspx'):
                out=run('route_scope_'+section+route,section,route=route)
                assert out=={'ok':False,'error':'wrong_section'},out
            out=run('foreign_'+section,section,origin='https://untrusted.invalid')
            assert out=={'ok':False,'error':'wrong_origin'},out
            out=run('contradictory_heading_'+section,section,'<h1>Fees</h1>'+fixtures[section])
            assert out=={'ok':False,'error':'wrong_section'},out
            out=run('busy_'+section,section,fixtures[section].replace('<form ','<form aria-busy="true" ',1))
            assert out=={'ok':False,'error':'not_ready'},out
        marks=fixtures['marks']; result=fixtures['result']
        for attr in ('hidden','inert','aria-hidden="true"','style="display:none"','contenteditable="true"'):
            out=run('hidden_marks_heading_'+attr,'marks',marks.replace('<h3>',f'<h3 {attr}>',1))
            assert len(rows(out))==1 and rows(out)[0]['Subject']=='Synthetic Lab',out
            out=run('hidden_result_sem_'+attr,'result',result.replace('id="ContentPlaceHolder1_wucResult1_dlResult_lblSem_0"',f'{attr} id="ContentPlaceHolder1_wucResult1_dlResult_lblSem_0"'))
            assert len(rows(out))==1 and rows(out)[0]['Semester']=='2',out
            out=run('hidden_result_cgpa_'+attr,'result',result.replace('id="ContentPlaceHolder1_wucResult1_lblCGPA"',f'{attr} id="ContentPlaceHolder1_wucResult1_lblCGPA"'))
            assert out['officialCgpa'] is None and len(rows(out))==2,out
        for bad in ('<input value="13">','<span aria-hidden="true">13</span>','<a href="#">13</a>'):
            out=run('unsafe_marks_value_'+bad,'marks',marks.replace('<td>13</td>',f'<td>{bad}</td>'))
            assert len(rows(out))==1 and out['rejectedRows']==1,out
        for bad in ('','0','13','one','1 2','<input value="1">','<span hidden>1</span>'):
            out=run('invalid_sem_'+bad,'result',result.replace('lblSem_0">1</span>',f'lblSem_0">{bad}</span>'))
            assert len(rows(out))==1 and rows(out)[0]['Semester']=='2',out
        for bad in ('','11','NaN','<input value="7.25">','<span aria-hidden="true">7.25</span>'):
            out=run('invalid_cgpa_'+bad,'result',result.replace('lblCGPA">7.25</span>',f'lblCGPA">{bad}</span>'))
            assert out['officialCgpa'] is None,out
        for bad in ('Subject without code','Another (LAB)','<button>Synthetic Theory (99TST-101)</button>'):
            out=run('unqualified_course_'+bad,'marks',marks.replace('Synthetic Theory (99TST-101)',bad))
            assert len(rows(out))==1 and rows(out)[0]['Subject']=='Synthetic Lab',out
        out=run('collapsed_course_is_partial','marks',marks.replace('</h3><div>','</h3><div style="display:none">',1))
        assert len(rows(out))==1 and out['truncated'] and rows(out)[0]['Subject']=='Synthetic Lab',out
        out=run('collapsed_semester_is_partial','result',result.replace('<div><table id="ContentPlaceHolder1_wucResult1_dlResult_Repeater1_0"','<div style="display:none"><table id="ContentPlaceHolder1_wucResult1_dlResult_Repeater1_0"'))
        assert len(rows(out))==1 and out['truncated'] and rows(out)[0]['Semester']=='2',out
        out=run('ambiguous_sem_direct_text','result',result.replace('div_sticky_0">','div_sticky_0">Semester: 9 '))
        assert len(rows(out))==1 and rows(out)[0]['Semester']=='2' and out['truncated'],out
        out=run('ambiguous_cgpa_direct_text','result',result.replace('class="from-control">','class="from-control">CGPA: 9 '))
        assert out['officialCgpa'] is None,out
        out=run('mismatched_sem_index','result',result.replace('lblSem_0','lblSem_9'))
        assert len(rows(out))==1 and rows(out)[0]['Semester']=='2',out
        out=run('mismatched_table_index','result',result.replace('Repeater1_0','Repeater1_9'))
        assert len(rows(out))==1 and rows(out)[0]['Semester']=='2',out
        out=run('duplicate_sem_id','result',result.replace('lblSem_1','lblSem_0'))
        assert not rows(out),out
        out=run('duplicate_container','marks',marks+marks)
        assert out=={'ok':False,'error':'wrong_section'},out
        out=run('course_panel_gap','marks',marks.replace('</h3><div>','</h3><aside>Different owner</aside><div>',1))
        assert len(rows(out))==1 and rows(out)[0]['Subject']=='Synthetic Lab',out
        out=run('cgpa_not_sgpa','result',result.replace('<label>CGPA :</label>','<label>SGPA :</label>'))
        assert out['officialCgpa'] is None,out
        panel='<h3>Fixture {n} (99TST-{n})</h3><div><table><tr><th>Exam Description</th><th>Max. Marks</th><th>Marks Obtd.</th></tr><tr><td>Quiz</td><td>10</td><td>0</td></tr></table></div>'
        out=run('eight_owned_panels_not_four_limit','marks','<div id=accordion>'+''.join(panel.format(n=i) for i in range(8))+'</div>')
        assert len(rows(out))==8 and not out['truncated'] and len(out['tables'])==1,out
        generic='<h1>Internal Marks</h1><table><tr><th>Subject</th><th>Exam</th><th>Obtained</th><th>Max Marks</th></tr><tr><td>Generic Subject</td><td>Quiz</td><td>0</td><td>10</td></tr></table>'
        out=run('existing_generic_path','marks',generic,route='/fixtures/generic')
        assert len(rows(out))==1 and rows(out)[0]['Subject']=='Generic Subject',out
        assert not unexpected,unexpected
        print(json.dumps({'passed':len(passed),'cases':passed,'intercepted_requests':len(requests),'unexpected_requests':unexpected,'live':False}))
        browser.close()
if __name__=='__main__':main()
