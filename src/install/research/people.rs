use super::{ROOT,id,read};
use crate::query::search_form;
use anyhow::{Context,Result,ensure};
use rusqlite::{Transaction,params};
use serde_json::Value;
use std::fs::File;
use zip::ZipArchive;

pub fn mentions(db:&Transaction,book:&str,report:&str,list:&Value)->Result<()> {
    let mut stmt=db.prepare_cached("INSERT INTO mention VALUES(?,?,?,?)")?;
    for (i,n) in list.as_array().context("Invalid narrator list")?.iter().enumerate() {
        let person=if n["id"].is_null(){None}else{Some(format!("{book}:{}",id(&n["id"])?))};
        stmt.execute(params![report,i64::try_from(i)?,person,n.to_string()])?;
    }
    Ok(())
}

pub fn import(zip:&mut ZipArchive<File>,db:&Transaction,book:&str)->Result<()> {
    let mut insert=db.prepare_cached("INSERT INTO person VALUES(?,?,?,?)")?;
    read(zip,&format!("{ROOT}/narrators/{book}"),|mut n|{
        let key=format!("{book}:{}",id(&n["id"])?);
        let names=n["forms"].as_array().context("Missing narrator forms")?.iter()
            .filter_map(|s|s["text"].as_str()).collect::<Vec<_>>().join(" | ");
        let label=n["taqrib_text"].as_str().unwrap_or(&names).chars().take(92).collect::<String>();
        let text=search_form(&format!("{label} {names} {}",n["taqrib_text"].as_str().unwrap_or("")));
        n.as_object_mut().context("Invalid narrator")?.remove("words");
        insert.execute(params![key,label,text,n.to_string()])?;
        Ok(())
    })?;
    if matches!(book,"ahmad"|"darimi"|"malik"|"abudawud"|"ibnmajah"){
        read(zip,&format!("{ROOT}/narrators/links/{book}"),|n|{
            let key=id(&n["id"])?;
            if db.query_row("SELECT EXISTS(SELECT 1 FROM report WHERE id=?)",[&key],|r|r.get(0))? {
                mentions(db,book,&key,&n["narrators"])?;
            }
            Ok(())
        })?;
    }
    Ok(())
}

pub fn cards(zip:&mut ZipArchive<File>,db:&Transaction)->Result<()>{
    let count=read(zip,"external/narrator-cards",|n|{
        let key=id(&n["id"])?;
        let name=n["name"].as_str().context("Missing card name")?;
        let terms=search_form(&format!("{name} {} {} {}",n["full_name"],n["known_as"],n["laqab"]));
        db.prepare_cached("INSERT INTO card VALUES(?,?,?,?)")?.execute(params![key,name,terms,n.to_string()])?;
        for member in n["entries"].as_array().context("Card entries")? {
            let person=format!("{}:{}",id(&member["collection"])?,id(&member["id"])?);
            db.prepare_cached("INSERT INTO card_member VALUES(?,?)")?.execute(params![person,key])?;
        }
        Ok(())
    })?;
    ensure!(count==9119,"Expected 9119 supplemental cards, found {count}");
    Ok(())
}
