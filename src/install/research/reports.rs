use super::{ROOT,id,people,read};
use crate::{install::extra,query::search_form};
use anyhow::{Context,Result,ensure};
use rusqlite::{Transaction,params};
use serde_json::{Value,json};
use std::fs::File;
use zip::ZipArchive;

fn map(db:&Transaction,book:&str,scheme:&str,v:&Value,key:&str,merged:bool)->Result<()> {
    if v.is_null(){return Ok(())}
    if let Some(list)=v.as_array(){
        for n in list {map(db,book,scheme,n,key,true)?;}
    } else {
        db.prepare_cached("INSERT INTO crosswalk VALUES(?,?,?,?,?)")?
            .execute(params![book,scheme,id(v)?,key,merged])?;
    }
    Ok(())
}

pub fn import(zip:&mut ZipArchive<File>,db:&Transaction,book:&str,edition:i64)->Result<i64>{
    read(zip,&format!("{ROOT}/jsonl/{book}"),|mut r|{
        let key=id(&r["id"])?;
        ensure!(key.starts_with(&format!("{book}:")) && r["collection"]==book,"Wrong collection for {key}");
        // Exclude the same unnamed supplements as the main Ahmad import.
        if book=="ahmad" && r["edition"]["shamela_id"].is_null()
            && r["edition"]["name"]=="قاعدة بيانات خارجية قدّمها المالك" {return Ok(())}
        ensure!(r["edition"]["shamela_id"].is_number(),"{key}: unidentified edition");
        r["alternate_edition"]=json!(r["edition"]["shamela_id"]!=edition);
        let refs=&r["refs"];
        if extra::contains(book) {
            map(db,book,"arabic",&r["number"],&key,false)?;
        } else {
            let seq=&refs["fawazahmed0"];
            let merged=refs["fawazahmed0_merged"]==true;
            map(db,book,"sequence",seq,&key,merged)?;
            if book=="muslim" {
                map(db,book,"arabic",&refs["fawazahmed0_arabicnumber"],&key,merged)?;
                map(db,book,"arabic",&refs["abd_al_baqi"],&key,merged)?;
            } else {
                map(db,book,"arabic",seq,&key,merged)?;
            }
        }
        let mut edge=db.prepare_cached("INSERT INTO relation VALUES(?,?,?,?,?)")?;
        for kind in ["same","unknown","shahid"]{
            match r["links"].get(kind) {
                None=>{},
                Some(Value::Object(pairs))=>for (target,score) in pairs {
                    let score=score.as_f64().context("Expected numeric link score")?;
                    ensure!((0.0..=1.0).contains(&score),"Invalid link {key} {target}");
                    edge.execute(params![key,target,kind,score,"open-hadith-data/links"])?;
                },
                Some(Value::Array(ids))=>for target in ids {
                    edge.execute(params![key,id(target)?,kind,Option::<f64>::None,"open-hadith-data/links"])?;
                },
                _=>anyhow::bail!("Invalid {kind} links at {key}"),
            }
        }
        if let Some(n)=r.get("narrators") {people::mentions(db,book,&key,n)?;}
        r.as_object_mut().unwrap().retain(|k,_|matches!(k.as_str(),
            "id"|"number"|"edition"|"loc"|"text"|"matn"|"isnad"|"matn_method"|"matn_confidence"|
            "companion"|"gradings"|"refs"|"alternate_edition"|"disputes"|"collection"));
        db.prepare_cached("INSERT INTO report VALUES(?,?,?)")?.execute(params![key,book,r.to_string()])?;
        if let Some(text)=r["matn"].as_str().filter(|s|!s.is_empty()){
            db.prepare_cached("INSERT INTO wording(rowid,text) VALUES(?,?)")?
                .execute(params![db.last_insert_rowid(),search_form(text)])?;
        }
        Ok(())
    })
}

// External cross-references have opaque categories. Preserve original IDs and
// distinguish these leads from both scholarly citations and similarity scores.
pub fn leads(zip:&mut ZipArchive<File>,db:&Transaction)->Result<()>{
    let mut insert=db.prepare_cached("INSERT INTO relation VALUES(?,?,?,NULL,?)")?;
    for (book,_,_) in super::BOOKS {
        read(zip,&format!("external/takhrij/{book}"),|r|{
            for origin in r["ids"].as_array().context("Missing external IDs")? {
                for kind in ["type1","type2","type3"] {
                    if let Some(targets)=r.get(kind) {
                        for target in targets.as_array().context("Expected cross-reference array")? {
                            insert.execute(params![id(origin)?,id(target)?,kind,id(&r["ext"])?])?;
                        }
                    }
                }
            }
            Ok(())
        })?;
    }
    Ok(())
}
