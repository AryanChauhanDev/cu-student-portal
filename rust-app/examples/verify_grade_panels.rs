//! Native replay of synthetic intercepted browser grade-panel captures.
use cu_portal::sync::{wire::{capture_from_wire,WireError},Capture,Context,Record,Section,StudentScope};
use std::{env,fs,path::PathBuf};
const ORIGIN:&str="https://students.cuchd.in";
fn main(){
    let dir=PathBuf::from(env::args_os().nth(1).expect("synthetic wire directory required"));
    let context=Context::new(ORIGIN,ORIGIN,StudentScope::from_local_binding([42;16]).unwrap(),1).unwrap();
    for section in [Section::Marks,Section::Result]{
        let raw=fs::read_to_string(dir.join(format!("{}.json",section.capture_key()))).unwrap();
        assert!(matches!(capture_from_wire(context,section,ORIGIN,"OTHER001",&raw),Err(WireError::WrongAccount)));
        let observed=capture_from_wire(context,section,ORIGIN,"TEST001",&raw).unwrap();
        let Capture::Rows{rows,rejected_rows,limited}=observed.capture else{panic!("uncertain synthetic capture")};
        assert_eq!(rows.len(),2);assert_eq!(rejected_rows,0);assert!(!limited);
        if section==Section::Marks{
            assert_eq!(observed.official_cgpa,None);
            for (row,(code,title,earned,maximum)) in rows.iter().zip([
                ("99TST-101","Synthetic Theory",13.0,20.0),("99TSP-102","Synthetic Lab",6.0,10.0)]){
                let Record::Mark{subject,exam,assessment_id,earned:e,maximum:m,semester}= &row.record else{panic!("not mark")};
                assert_eq!(subject.code.as_deref(),Some(code));assert_eq!(subject.title,title);
                assert_eq!(exam,"Test-1");assert_eq!(*e,earned);assert_eq!(*m,maximum);
                assert!(assessment_id.is_none());assert!(semester.is_none());
            }
        }else{
            assert_eq!(observed.official_cgpa,Some(7.25));
            for (row,(code,title,sem,grade,credits)) in rows.iter().zip([
                ("99TST-101","Synthetic Theory","1","B",3.0),("99TSP-102","Synthetic Lab","2","B+",2.0)]){
                let Record::Result{subject,semester,grade:g,points,credits:c}= &row.record else{panic!("not result")};
                assert_eq!(subject.code.as_deref(),Some(code));assert_eq!(subject.title,title);
                assert_eq!(semester,sem);assert_eq!(g.as_deref(),Some(grade));
                assert_eq!(*c,Some(credits));assert!(points.is_none(),"never infer grade points");
            }
        }
    }
    println!("Native grade-panel replay passed: exact 2 marks + 2 semester results, explicit CGPA, no inferred grade points/semester, wrong account rejected. Synthetic only; no persistence or live-CUIMS claim.");
}
