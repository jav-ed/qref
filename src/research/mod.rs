mod related;
mod people;
mod compare;
mod notes;
mod chain;
mod display;
mod svg;

use crate::{cli::Command,query};
const CREDIT:&str="open-hadith-data 0.13.0 · See qref sources for individual attributions and reuse terms.";
use anyhow::{Context,Result,bail,ensure};
use rusqlite::{Connection,Params,params};
use serde_json::{Value,json};
use std::collections::BTreeSet;

pub fn available(db:&Connection)->Result<bool>{
    Ok(db.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name='report' AND type='table')",[],|r|r.get(0))?)
}

fn rows(db:&Connection,sql:&str,params:impl Params)->Result<Vec<Value>>{
    let mut stmt=db.prepare_cached(sql)?;
    let records=stmt.query_map(params,|row|row.get::<_,String>(0))?;
    records.map(|s|Ok(serde_json::from_str(&s?)?)).collect()
}

fn label(v:&Value)->String{
    match v {
        Value::String(s)=>s.clone(),Value::Number(n)=>n.to_string(),
        _=>"—".into()
    }
}

fn lookup(db:&Connection,book:&str,number:&str)->Result<Vec<Value>>{
    ensure!(query::known(book),"Unknown book {book}. Run qref status for available collections.");
    let mut found=if let Some(source)=number.strip_prefix('@') {
        rows(db,"SELECT body FROM report WHERE id=?",[format!("{book}:{source}")])?
    } else {
        let (scheme,n)=match number.strip_prefix("seq:"){Some(n)=>("sequence",n),None=>("arabic",number)};
        ensure!(query::valid_number(n),"Invalid reference {book}:{number}. Use a number, seq:ID or @SOURCE_SUFFIX.");
        rows(db,"SELECT body FROM report WHERE id IN (SELECT id FROM crosswalk
            WHERE book=? AND scheme=? AND number=?) ORDER BY rowid",params![book,scheme,n])?
    };
    ensure!(!found.is_empty(),"No research mapping for {book}:{number}. Check the edition or use @SOURCE_SUFFIX. Never infer an ID from another numbering.");
    for r in &mut found {
        r["citation"]=json!(citation(r));
        r["companion_note"]=notes::identification(&label(&r["id"]))?;
        r["mapping"]=if number.starts_with('@') {json!("source_id")}
            else if r["refs"]["fawazahmed0"].is_array() {json!("grouped_crosswalk")}
            else {json!("edition_reference")};
    }
    Ok(found)
}

fn one(db:&Connection,reference:&str)->Result<Value>{
    let (book,num)=reference.split_once(':').context("Expected BOOK:NUMBER, e.g. muslim:2109.01")?;
    let mut records=lookup(db,book,num)?;
    if records.len()!=1 {
        let ids=records.iter().map(|r|format!("{book}:@{}",label(&r["id"]).split_once(':').unwrap().1)).collect::<Vec<_>>();
        bail!("{reference} maps to several variants. Choose one of {}",ids.join(", "))
    }
    Ok(records.remove(0))
}

fn citation(r:&Value)->String{
    let key=label(&r["id"]);
    let (book,id)=key.split_once(':').unwrap();
    let number=if book=="muslim" {&r["refs"]["fawazahmed0_arabicnumber"]}
        else if crate::install::extra::contains(book) {&r["number"]} else {&r["refs"]["fawazahmed0"]};
    if number.is_number() || number.is_string(){format!("{book}:{}",label(number))}
    else {format!("{book}:@{id}")}
}

fn header(r:&Value)->Value {
    json!({"id":r["id"],"citation":citation(r),"edition":r["edition"],"location":r["loc"],
        "companion":r["companion"],"companion_note":r["companion_note"],"mapping":r["mapping"],"references":r["refs"]})
}

// Retain the base edition's grades, including an empty list. A linked wording
// assessment cannot be assigned to the transmission chain of the base edition.
pub fn enrich(db:&Connection,r:&mut Value)->Result<()> {
    let book=label(&r["book"]);
    if !matches!(book.as_str(),"bukhari"|"muslim") || !available(db)? {return Ok(())}
    let mut assessments=vec![];
    let linked=rows(db,"SELECT body FROM report WHERE id IN (SELECT id FROM crosswalk
        WHERE book=? AND scheme='sequence' AND number=?) ORDER BY rowid",params![book,label(&r["sequence"])])?;
    for src in &linked {
        assessments.extend(assess(src,linked.len()>1 || src["refs"]["fawazahmed0"].is_array())?);
    }
    r["linked_assessments"]=json!(assessments);
    Ok(())
}

fn assess(src:&Value,grouped:bool)->Result<Vec<Value>>{
    let mut result=vec![];
    for g in src["gradings"].as_array().into_iter().flatten() {
        let scope=if g["part"]==true {"excerpt"} else if g["scope"]=="matn" {"wording"} else {"scope_unspecified"};
        result.push(json!({"source":CREDIT,"id":src["id"],"edition":src["edition"],
            "name":if g["by"]=="albani" {"Al-Albani".to_string()}else{label(&g["by"])},
            "scope":scope, "evidence":g,"grouped":grouped}));
    }
    Ok(result)
}

// Some research references have no counterpart in the base numbering.
pub fn source_grades(db:&Connection,book:&str,id:&str)->Result<Value>{
    ensure!(available(db)?, "Install research first with qref fetch research --from DIR");
    let r=one(db,&format!("{book}:@{id}"))?;
    Ok(json!({"book":book,"source_id":r["id"],"edition":r["edition"],"location":r["loc"],
        "number":if r["number"].is_null(){Value::Null}else{json!(label(&r["number"]))},
        "grades":[],"linked_assessments":assess(&r,false)?,"source":CREDIT}))
}

pub fn diagram(v:&Value)->Result<String>{svg::diagram(v)}

pub fn dispatch(db:&Connection,cmd:Command)->Result<Value>{
    ensure!(available(db)?,"Research index absent. Run qref fetch research --from DIR with open-hadith-data-0.13.0.zip");
    let (name, mut out)=match cmd {
        Command::Related{book,number,same_companion,all,limit}=>("related",related::find(db,lookup(db,&book,&number)?,same_companion,all,limit)?),
        Command::Compare{left,right}=>("compare",compare::run(db,&one(db,&left)?,&one(db,&right)?)?),
        Command::Narrator{query,limit,all}=>("narrator",people::find(db,&query,limit,all)?),
        Command::Chain{book,number,compare,..}=>{
            let mut reports=lookup(db,&book,&number)?;
            for other in compare {reports.push(one(db,&other)?);}
            let mut ids=BTreeSet::new();
            reports.retain(|r|ids.insert(label(&r["id"])));
            ("chain",chain::run(db,&reports)?)
        }
        Command::Commentary{book,number,work,include_uncertain}=>("commentary",notes::commentary(db,lookup(db,&book,&number)?,work,include_uncertain)?),
        Command::Criticism{book,number}=>("criticism",notes::criticism(db,lookup(db,&book,&number)?)?),
        _=>unreachable!()
    };
    out["command"]=json!(name);
    out["source"]=json!(CREDIT);
    Ok(out)
}

pub use display::text;
