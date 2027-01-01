//! Research material is always a local import. The project never mirrors these editions.
mod reports;
mod people;
mod notes;

use anyhow::{Context, Result, ensure};
use flate2::read::GzDecoder;
use rusqlite::Transaction;
use serde_json::{Value,json};
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use zip::ZipArchive;
use super::extra::ARCHIVE;

pub const BOOKS: [(&str, i64, i64);9] = [
    ("bukhari",1681,7484), ("muslim",711,7734), ("abudawud",1726,5274),
    ("tirmidhi",7895,4345), ("nasai",829,5769), ("ibnmajah",1198,4341),
    ("malik",1699,1903), ("ahmad",25794,27817), ("darimi",21795,3545),
];
const ROOT: &str = "open-hadith-data-0.13.0";
pub const SUPPLEMENT: &str = "external.zip";

pub fn inputs(cards:bool)->Vec<(&'static str,&'static str)> {
    let mut list=vec![(ARCHIVE,super::extra::URL)];
    if cards {list.push((SUPPLEMENT,"https://github.com/samt-qa/open-hadith-data/releases/download/v0.13.0/external.zip"));}
    list
}

pub fn stage(from:&Path, dest:&Path, cards:bool, preserve:bool)->Result<()> {
    for (file,_) in inputs(cards) {
        let path=dest.join(file);
        if preserve {
            fs::hard_link(from.join(file), &path)?;
        } else {
            fs::copy(from.join(file), &path)?;
            let mut permissions=path.metadata()?.permissions();
            permissions.set_readonly(true);
            fs::set_permissions(path,permissions)?;
        }
    }
    Ok(())
}

// Stream only named members, never extract arbitrary archive paths or execute bundled code.
fn read(zip:&mut ZipArchive<File>, path:&str, mut emit:impl FnMut(Value)->Result<()>) -> Result<i64> {
    let file=zip.by_name(&format!("{path}.jsonl.gz")).with_context(||format!("Missing {path}"))?;
    let mut reader=BufReader::new(GzDecoder::new(file).take(512*1024*1024));
    let mut line=Vec::new();
    let mut count=0;
    loop {
        line.clear();
        let size=Read::by_ref(&mut reader).take(8*1024*1024).read_until(b'\n', &mut line)?;
        if size==0 {break}
        ensure!(size<8*1024*1024,"Oversized record in {path} at row {}",count+1);
        count+=1;
        let row=serde_json::from_slice(&line).with_context(||format!("{path} row {count}"))?;
        emit(row).with_context(||format!("{path} row {count}"))?;
    }
    ensure!(count>0,"Empty {path}");
    Ok(count)
}

fn id(value:&Value)->Result<String>{
    match value {
        Value::String(s) if !s.is_empty()=>Ok(s.clone()),
        Value::Number(n)=>Ok(n.to_string()),
        _=>anyhow::bail!("Expected an ID, got {value}"),
    }
}

pub fn index(dir:&Path, db:&Transaction)->Result<Value>{
    let mut archive=ZipArchive::new(File::open(dir.join(ARCHIVE))?)?;
    let manifest:Value=serde_json::from_reader(archive.by_name(&format!("{ROOT}/manifest.json"))?.take(256*1024))?;
    ensure!(manifest["version"]=="0.13.0" && manifest["name"]=="open-hadith-data","Expected open-hadith-data 0.13.0");
    db.execute_batch(include_str!("schema.sql"))?;
    let mut stats=json!({"source":super::extra::CREDIT,"supplement":false});
    for (book,edition,count) in BOOKS {
        ensure!(manifest["counts"][book]==count && manifest["editions"][book]["shamela_id"]==edition,
            "Unexpected {book} edition. Expected Shamela {edition}, {count} entries");
        let records=reports::import(&mut archive,db,book,edition)?;
        ensure!(count==records,"Expected {count} {book} entries, got {records}");
        people::import(&mut archive,db,book)?;
    }
    if dir.join(SUPPLEMENT).try_exists()? {
        let mut extra=ZipArchive::new(File::open(dir.join(SUPPLEMENT))?)?;
        people::cards(&mut extra,db)?;
        reports::leads(&mut extra,db)?;
        stats["supplement"]=json!(true);
    }
    notes::index(&mut archive, db, &manifest)?;
    db.execute_batch("CREATE INDEX via_person ON mention(person);
        CREATE INDEX source_lookup ON crosswalk(book,scheme,number);
        CREATE INDEX outgoing ON relation(origin);
        CREATE INDEX incoming ON relation(target);
        CREATE INDEX note_lookup ON note(id);
        INSERT INTO wording(wording) VALUES ('optimize')")?;
    for table in ["report","relation","person","mention","note","card"] {
        let count:i64=db.query_row(&format!("SELECT count(*) FROM {table}"),[],|r|r.get(0))?;
        stats[table]=json!(count);
    }
    Ok(stats)
}
