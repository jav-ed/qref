mod compare;
mod input;

use anyhow::{Context,Result,ensure,bail};
use crate::{cli::{Edition,Numbering},query};
use serde_json::{Value,json};
use std::path::Path;
use rusqlite::Connection;

fn answer(originals:Vec<(String,String)>,quote:&str)->Value{
    let mut best=None;
    for (id,text) in originals {
        if text.trim().is_empty(){continue}
        let result=compare::compare(&text,quote);
        if best.as_ref().is_none_or(|(_,b,_):&(_,compare::Comparison,_)|result.rank<b.rank){
            best=Some((id,result,text));
        }
    }
    let Some((id,c,text))=best else {return json!({"status":"unavailable","detail":"No Arabic text in this edition"})};
    let delta=if c.rank.0>1 {compare::diff(&c.original,quote)}else{String::new()};
    let mut row=json!({"status":c.status,"matched_reference":id,"changes":c.changes,"source_span":c.original,
        "detail":format!("{id} {} {delta}",c.changes.join(", ")).trim()});
    if c.status == "mismatch" {
        row["source_text"] = json!(text);
        row["approximate_span"] = json!(true);
        row["detail"] = json!(format!("Approximate alignment · {}",row["detail"].as_str().unwrap()));
    }
    row
}

fn ayat(db:&Connection,v:&Value,edition:Edition)->Result<Vec<Value>>{
    let a=&v["ayah"];
    if a.is_null(){
        ensure!(v.get("arabic").is_none() && v["missing"].as_str().is_some_and(|s|!s.trim().is_empty()),
            "An absent ayah requires a missing reason and no Arabic");
        return Ok(vec![json!({"reference":"—","status":"no_claim","detail":v["missing"]})])
    }
    let refs=if let Some(list)=a.as_array(){list.as_slice()}else{std::slice::from_ref(a)};
    ensure!(!refs.is_empty(),"Empty ayah references");
    let mut results=vec![];
    for (i,reference) in refs.iter().enumerate(){
        let key=reference.as_str().context("Expected SURAH:AYAH")?;
        let mut row=match query::passage(db,key){
            Err(e) if e.to_string().starts_with("Invalid ayah")=>json!({"status":"invalid_reference","detail":e.to_string()}),
            Err(e)=>return Err(e),
            Ok(pass) if i==0 && v.get("arabic").is_some()=>{
                let field=if edition==Edition::Simple{"ar"}else{"uthmani"};
                let text=pass.iter().map(|r|r[field].as_str().unwrap()).collect::<Vec<_>>().join(" ");
                answer(vec![(key.into(),text)],v["arabic"].as_str().unwrap())
            },
            Ok(_)=>json!({"status":"reference_only","detail":"Reference exists. No Arabic compared."}),
        };
        row["reference"]=json!(key);
        results.push(row);
    }
    Ok(results)
}

fn hadith(db:&Connection,v:&Value)->Result<Vec<Value>>{
    let q=v["arabic"].as_str().context("Hadith requires Arabic text")?;
    let references=v["references"].as_array().context("Expected references with label fields")?;
    ensure!(!references.is_empty(),"Hadith has no reference");
    let mut results=vec![];
    for r in references{
        let label=r["label"].as_str().context("Expected a label such as Muslim 2109")?;
        let (book,num)=input::citation(label)?;
        let scheme=match r.get("numbering").map(|v|v.as_str().context("numbering must be a string")).transpose()?{
            Some("source")=>Numbering::Source,Some("sequence")=>Numbering::Sequence,Some("arabic")|None=>Numbering::Arabic,
            Some(s)=>bail!("Unknown numbering {s:?}. Use arabic, sequence or source"),
        };
        let mut row=if !query::known(&book){
            json!({"status":"unavailable","detail":format!("Collection {book} is outside the installed set")})
        }else if !query::available(db,&book)?{
            json!({"status":"unavailable","detail":format!("{book} is not installed. Check qref status")})
        }else if scheme!=Numbering::Source && !query::valid_number(&num){
            json!({"status":"invalid_reference","detail":"Use a numeric label such as Muslim 2109.01"})
        }else {
            let entries=query::reports(db,&book,&num,scheme)?;
            if entries.is_empty(){
                json!({"status":"unavailable","detail":format!("No entry in {scheme:?} numbering")})
            }else{
                let texts=entries.iter().map(|e|{
                    let id=query::cite(e);
                    (id,e["ar"].as_str().unwrap().to_string())
                }).collect();
                answer(texts,q)
            }
        };
        if query::known(&book) && matches!(row["status"].as_str(),Some("mismatch"|"unavailable")){
            let mut leads=vec![];
            for candidate in query::other_wordings(db,&book,q)? {
                let comparison=compare::compare(candidate["ar"].as_str().unwrap(),q);
                if comparison.rank.0>2 {continue}
                leads.push(json!({"id":query::cite(&candidate),"sequence":candidate["sequence"],"number":candidate["number"],
                    "status":comparison.status,"changes":comparison.changes}));
            }
            if !leads.is_empty(){
                let ids=leads.iter().map(|r|r["id"].as_str().unwrap()).collect::<Vec<_>>();
                row["detail"]=json!(format!("{} · Possible wording at {}. Citation unverified.",
                    row["detail"].as_str().unwrap(),ids.join(", ")));
                row["leads"]=json!(leads);
            }
        }
        if query::known(&book){row["provider"]=json!(query::provider(&book));}
        row["reference"]=json!(label);
        row["numbering"]=json!(format!("{scheme:?}"));
        results.push(row);
    }
    Ok(results)
}

fn check_row(db:&Connection,row:&Value,edition:Edition)->Result<Vec<Value>>{
    if let Some(q)=row.get("arabic"){
        let quote=q.as_str().context("Arabic must be a string")?;
        ensure!(quote.len()<=32768 && quote.chars().any(|c|c.is_alphabetic() && ('\u{621}'..='\u{64a}').contains(&c)),
            "Expected nonempty Arabic quotation, at most 32768 bytes");
    }
    match (row.get("ayah"),row.get("references")){
        (Some(_),None)=>ayat(db,row,edition),
        (None,Some(_))=>hadith(db,row),
        _=>bail!("Each row needs either ayah or references"),
    }
}

pub fn file(db:&Connection,path:&Path,edition:Edition,full:bool)->Result<Value>{
    let mut checks=vec![];
    let mut issues=0;
    let mut quotes=0;
    let mut counts=json!({});
    let mut sources=vec![];
    for path in input::paths(path)? {
        for (index,v) in input::rows(&path).with_context(||path.display().to_string())?{
            let location=format!("{}:{index}",path.display());
            if v.get("arabic").is_some(){quotes+=1;}
            if v.get("ayah").is_some(){
                let source=format!("Tanzil Project https://tanzil.net/ {edition:?} 1.1");
                if !sources.contains(&source){sources.push(source);}
            }
            for mut r in check_row(db,&v,edition).with_context(||location.clone())?{
                if let Some(source)=r["provider"].as_str(){
                    if !sources.iter().any(|s|s==source){sources.push(source.to_owned());}
                }
                if full && r["status"]=="exact_excerpt" {
                    r["status"]=json!("incomplete");
                    r["detail"]=json!("Only an excerpt matches. Compare the full entry with get.");
                }
                let ok=matches!(r["status"].as_str(),Some("exact"|"exact_excerpt"|"reference_only"|"no_claim"));
                r["issue"]=json!(!ok);
                issues+=usize::from(!ok);
                r["input"]=json!(location);
                if let Some(q)=v.get("arabic").filter(|_|r["status"]!="reference_only"){r["quote"]=q.clone();}
                let key=r["status"].as_str().unwrap();
                counts[key]=json!(counts[key].as_u64().unwrap_or(0)+1);
                checks.push(r);
            }
        }
    }
    ensure!(checks.iter().any(|r|r["status"]!="no_claim"),"No references or quotations to check");
    Ok(json!({"source":sources.join(" · "),"quotes":quotes,"counts":counts,
        "checks":checks,"issues":issues}))
}
