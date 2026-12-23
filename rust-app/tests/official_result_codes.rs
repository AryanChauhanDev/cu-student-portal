//! Exact official letter codes, never a letter -> numeric grade-point mapping.
//! Source checked 2026-12-23: https://www.cuchd.in/academics/system-of-evaluation.php
//! All records below are synthetic; this is not live-CUIMS/Android evidence.
use cu_portal::{account_alias::existing_binding,account_view::read_current,
    section_review::SectionReviewSession,sync::{parse_structured_table,Capture,Record,Section,StudentScope}};
use cu_store::ScopedStore;
use cu_ui_model::{Route,SecuritySettings,Shell};
use std::{path::PathBuf,time::{Instant,SystemTime,UNIX_EPOCH}};
#[path="support/reviewed_cuims.rs"] mod reviewed_cuims;
use reviewed_cuims::{visible_fixture,ORIGIN,STUDENT};
const CODES:[(&str,&str);13]=[("A⁺","A+"),("A","A"),("B⁺","B+"),("B","B"),("C⁺","C+"),("C","C"),("D","D"),("E","E"),("F","F"),("I","I"),("O","O"),("P","P"),("c+","C+")];
#[test]
fn official_result_codes_are_not_discarded_or_given_inferred_points(){
    for (shown,normalized) in CODES {
        let capture=parse_structured_table(Section::Result,Some(Section::Result),Some("2"),
            &["Subject","Grade","Credits"],&[&["Synthetic course",shown,"3"]]);
        let Capture::Rows{rows,rejected_rows,limited}=capture else{panic!("missing grade capture")};
        assert_eq!(rows.len(),1,"{shown}");assert_eq!(rejected_rows,0);assert!(!limited);
        assert!(matches!(&rows[0].record,Record::Result{grade:Some(g),points:None,credits:Some(c),..} if g==normalized && *c==3.0));
    }
}
#[test]
fn unknown_codes_and_unobserved_points_remain_rejected_or_missing(){
    for shown in ["A++","D+","D⁺","E+","I+","PASS","Q","8","C +","C\u{200b}+",""] {
        let Capture::Rows{rows,rejected_rows,..}=parse_structured_table(Section::Result,Some(Section::Result),Some("2"),
            &["Subject","Grade","Credits"],&[&["Synthetic course",shown,"3"]]) else{panic!("unknown shape")};
        assert!(rows.is_empty(),"{shown}");assert_eq!(rejected_rows,1,"{shown}");
    }
    let Capture::Rows{rows,..}=parse_structured_table(Section::Result,Some(Section::Result),Some("2"),
        &["Subject","Grade","Grade Point","Credits"],&[&["Synthetic course","E","0","3"]]) else{panic!("unknown shape")};
    assert!(matches!(&rows[0].record,Record::Result{grade:Some(g),points:Some(p),..} if g=="E" && *p==0.));
}
struct Temp(PathBuf);
impl Drop for Temp{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
#[test]
fn official_codes_save_reopen_and_reach_ui_without_cgpa_inference(){
    let temp=Temp(std::env::temp_dir().join(format!("cu-official-codes-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos())));
    std::fs::create_dir(&temp.0).unwrap();
    let data:Vec<Vec<String>>=CODES.iter().enumerate().map(|(n,(code,_))|vec![format!("Synthetic {n:02}"),format!("TEST{n:02}"),(*code).into(),"3".into()]).collect();
    let refs:Vec<Vec<&str>>=data.iter().map(|row|row.iter().map(String::as_str).collect()).collect();
    let rows:Vec<&[&str]>=refs.iter().map(Vec::as_slice).collect();
    let raw=visible_fixture(Section::Result,&["Subject","Course Code","Grade","Credits"],&rows,Some("2"));
    let now=Instant::now();let mut session=SectionReviewSession::default();
    let preview=session.begin(Section::Result,ORIGIN,1,&raw,now).unwrap();assert_eq!(preview.lines.len(),CODES.len());
    let receipt=session.confirm(Section::Result,ORIGIN,1,&raw,&temp.0,100,now).unwrap();
    assert_eq!(receipt.saved,CODES.len());assert_eq!(receipt.withheld,0);
    let binding=existing_binding(&temp.0,STUDENT).unwrap().unwrap();
    let store=ScopedStore::open_cuims_read_only(&temp.0,binding).unwrap();
    let saved=store.results(binding).unwrap();assert_eq!(saved.len(),CODES.len());
    for (row,(_,grade)) in saved.iter().zip(CODES){assert_eq!(row.grade.as_deref(),Some(grade));assert_eq!(row.points,None);assert_eq!(row.credits,Some(3));}
    let mut shell=Shell::new();shell.set_rooted(false);shell.hydrate(SecuritySettings{setup_prompted:true,..Default::default()},true);
    assert!(shell.go(Route::Result));
    let visible=read_current(&store,&shell,StudentScope::from_local_binding(binding).unwrap()).unwrap();
    assert!(visible.cgpa.is_none());
    for(row,(_,grade)) in visible.results.unwrap().iter().zip(CODES){assert_eq!(row.grade,grade);assert_eq!(row.points,None);}
}
