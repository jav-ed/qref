use super::{ROOT,BOOKS,id,read};
use anyhow::{Context,Result,ensure};
use rusqlite::{Transaction,params};
use serde_json::Value;
use std::{fs::File,io::Read};
use zip::ZipArchive;

pub fn index(zip:&mut ZipArchive<File>,db:&Transaction,manifest:&Value)->Result<()> {
    let works:Value=serde_json::from_reader(zip.by_name(&format!("{ROOT}/sharh/works.json"))?.take(512*1024))?;
    for (book,_,_) in BOOKS {
        if book=="darimi" {continue}
        let count=read(zip,&format!("{ROOT}/sharh/{book}"),|mut n|{
            let ids=n["ids"].as_array().context("Expected commentary references")?.clone();
            if ids.is_empty(){return Ok(())}
            let work=id(&n["work"])?;
            n["work_info"]=works.get(&work).with_context(||format!("Unknown commentary {work}"))?.clone();
            ensure!(n["text"].is_string() && n["attribution"].is_string(),"Missing commentary or attribution");
            db.prepare_cached("INSERT INTO annotation(body) VALUES(?)")?.execute([n.to_string()])?;
            let key=db.last_insert_rowid();
            for entry in ids {
                db.prepare_cached("INSERT INTO note VALUES(?,?)")?.execute(params![id(&entry)?,key])?;
            }
            Ok(())
        })?;
        ensure!(manifest["sharh"][book]["rows"]==count,"Wrong number of {book} commentaries: {count}");
    }
    Ok(())
}
