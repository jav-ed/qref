use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, Transaction, params};
use serde::Deserialize;
use serde_json::{Value,json};
use std::{fs, path::Path};
use crate::query::search_form;

// Validate coordinates, including each surah boundary, before activating any edition.
pub const COUNTS:[usize;114]=[
    7,286,200,176,120,165,206,75,129,109,123,111,43,52,99,128,111,110,98,
    135,112,78,118,64,77,227,93,88,69,60,34,30,73,54,45,83,182,88,75,
    85,54,53,89,59,37,35,38,29,18,45,60,49,62,55,78,96,29,22,24,13,
    14,11,11,18,12,12,30,52,52,44,28,28,20,56,40,31,50,40,46,42,29,
    19,36,25,22,17,19,26,30,20,15,21,11,8,8,19,5,8,8,11,11,8,3,9,5,
    4,7,3,6,3,5,4,5,6
];
pub const BOOKS:[(&str,usize,&str);7]=[
    ("bukhari",7589,"Sahih al Bukhari"),("muslim",7563,"Sahih Muslim"),
    ("abudawud",5274,"Sunan Abu Dawud"),("tirmidhi",3998,"Jami At Tirmidhi"),
    ("nasai",5765,"Sunan an Nasai"),("ibnmajah",4343,"Sunan Ibn Majah"),
    ("malik",1858,"Muwatta Malik")
];

fn read(path:&Path,name:&str) -> Result<String> {
    fs::read_to_string(path.join(name)).with_context(||format!("reading {name} in {}",path.display()))
}

fn numbered<'a>(input:&'a str, id:&str) -> Result<Vec<&'a str>> {
    ensure!(input.contains(id),"Missing provider or edition marker {id}");
    let mut verses=Vec::new();
    let mut lines=input.lines().filter(|l|!l.starts_with('#') && !l.is_empty());
    for (s,count) in COUNTS.iter().enumerate() {
        for a in 1..=*count {
            let key=format!("{}|{a}|",s+1);
            let text=lines.next().and_then(|l|l.strip_prefix(&key)).filter(|v|!v.trim().is_empty())
                .with_context(||format!("{id}: missing, empty or out-of-order ayah {key}"))?;
            verses.push(text);
        }
    }
    ensure!(lines.next().is_none(),"{id}: unexpected text after 114:6");
    Ok(verses)
}

pub(super) fn insert(db:&Transaction, book:&str, seq:&str, number:Option<&str>, text:Value) -> Result<()> {
    let base=number.map(|n|n.split('.').next().unwrap());
    db.prepare_cached("INSERT INTO entry(book,seq,num,base,data) VALUES(?,?,?,?,?)")?
        .execute(params![book,seq,number,base,text.to_string()])?;
    let words=["ar","uthmani","en","de"].map(|k|text[k].as_str().map(search_form));
    db.prepare_cached("INSERT INTO words(rowid,ar,uthmani,en,de) VALUES(?,?,?,?,?)")?
        .execute(params![db.last_insert_rowid(),words[0],words[1],words[2],words[3]])?;
    Ok(())
}

pub fn quran(dir:&Path,db:&Transaction)->Result<Value>{
    let simple=read(dir,"quran-simple.txt")?;
    let xml=read(dir,"quran-uthmani.xml")?;
    let english=read(dir,"en.sahih.txt")?;
    let german=read(dir,"de.bubenheim.txt")?;
    let ar=numbered(&simple,"Tanzil Quran Text (Simple, Version 1.1)")?;
    let en=numbered(&english,"ID: en.sahih")?;
    let de=numbered(&german,"ID: de.bubenheim")?;
    ensure!(xml.contains("Tanzil Quran Text (Uthmani, Version 1.1)"),"Expected Tanzil Uthmani 1.1");
    let doc=roxmltree::Document::parse(&xml)?;
    let root=doc.root_element();
    ensure!(root.has_tag_name("quran"),"Expected quran XML root");
    let suras:Vec<_>=root.children().filter(|n|n.is_element()).collect();
    ensure!(suras.len()==114,"Expected 114 surahs, got {}",suras.len());
    let mut i=0;
    for (s,sura) in suras.iter().enumerate() {
        let ayat:Vec<_>=sura.children().filter(|n|n.is_element()).collect();
        ensure!(sura.has_tag_name("sura") && sura.attribute("index")==Some((s+1).to_string().as_str())
            && ayat.len()==COUNTS[s],"Uthmani: invalid surah {} or verse count",s+1);
        for (a,aya) in ayat.iter().enumerate(){
            let key=format!("{}:{}",s+1,a+1);
            ensure!(aya.has_tag_name("aya") && aya.attribute("index")==Some((a+1).to_string().as_str()),
                "Uthmani: expected {key}");
            let text=aya.attribute("text").filter(|v|!v.trim().is_empty()).with_context(||format!("Empty Uthmani {key}"))?;
            insert(db,"quran",&key,None,json!({"reference":key,"ar":ar[i],"uthmani":text,"en":en[i],"de":de[i]}))?;
            i+=1;
        }
    }
    Ok(json!({"records":i,"editions":["simple 1.1","uthmani 1.1"],"translations":["en.sahih","de.bubenheim"],
        "source":"Tanzil Project https://tanzil.net/"}))
}

#[derive(Deserialize)]
struct Report {
    hadithnumber:serde_json::Number,
    arabicnumber:Option<Value>,
    text:String,
    grades:Vec<Value>,
    reference:Value,
}
#[derive(Deserialize)]
struct Collection { metadata:Value,hadiths:Vec<Report> }

fn collection(dir:&Path,file:&str,name:&str,count:usize)->Result<Vec<Report>>{
    let data:Collection=serde_json::from_str(&read(dir,file)?).with_context(||format!("Parsing {file}"))?;
    ensure!(data.metadata["name"]==name && data.hadiths.len()==count,
        "{file}: expected {count} records for {name}, got {} for {}",data.hadiths.len(),data.metadata["name"]);
    Ok(data.hadiths)
}
pub fn hadith(dir:&Path,db:&Transaction)->Result<Value>{
    let mut books=json!({});
    for (book,count,name) in BOOKS {
        let ar=collection(dir,&format!("ara-{book}.json"),name,count)?;
        let en=collection(dir,&format!("eng-{book}.json"),name,count)?;
        let (mut blank_ar,mut blank_en)=(0,0);
        for (a,e) in ar.into_iter().zip(en) {
            let seq=a.hadithnumber.to_string();
            ensure!(a.hadithnumber==e.hadithnumber && a.arabicnumber==e.arabicnumber &&
                a.reference==e.reference && a.grades==e.grades,"{book} sequence {seq}: editions disagree on numbering, reference or grades");
            crate::grades::summarize(&a.grades).with_context(||format!("{book} sequence {seq}"))?;
            let number=match a.arabicnumber {
                Some(Value::Number(n))=>Some(n.to_string()),
                Some(Value::String(n)) if crate::query::valid_number(&n)=>Some(n),
                None if book=="muslim"=>None,
                _=>anyhow::bail!("{book} sequence {seq}: invalid Arabic number")
            };
            blank_ar+=usize::from(a.text.trim().is_empty());
            blank_en+=usize::from(e.text.trim().is_empty());
            insert(db,book,&seq,number.as_deref(),json!({"book":book,"sequence":seq,"number":number,
                "reference":a.reference,"ar":a.text,"en":e.text,"grades":a.grades}))?;
        }
        ensure!(blank_ar<count && blank_en<count,"{book}: an entire language is missing");
        books[book]=json!({"records":count,"languages":["ar","en"],"missing_ar":blank_ar,"missing_en":blank_en});
    }
    Ok(books)
}

pub fn build(dir:&Path,has_quran:bool,has_hadith:bool,extended:bool)->Result<Value>{
    let mut conn=Connection::open(dir.join("qref.sqlite"))?;
    let db=conn.transaction()?;
    db.execute_batch("PRAGMA user_version=1;
        CREATE TABLE entry(id INTEGER PRIMARY KEY,book TEXT,seq TEXT,num TEXT,base TEXT,data TEXT,UNIQUE(book,seq));
        CREATE VIRTUAL TABLE words USING fts5(ar,uthmani,en,de,content='', tokenize='unicode61 remove_diacritics 0');")?;
    let mut stats=json!({});
    if has_quran {stats["quran"]=quran(&dir.join("Sources/Quran"),&db)?;}
    if has_hadith {stats["hadith"]=hadith(&dir.join("Sources/Hadith"),&db)?;}
    if extended {super::extra::index(&dir.join("Sources/Extended"),&db,&mut stats["hadith"])?;}
    db.execute_batch("CREATE INDEX numbers ON entry(book,num); CREATE INDEX families ON entry(book,base);
        INSERT INTO words(words) VALUES ('optimize');")?;
    let research=dir.join("Sources/Research");
    if research.try_exists()? {
        eprintln!("Indexing offline research material …");
        stats["research"]=super::research::index(&research,&db)?;
    }
    db.commit()?;
    Ok(stats)
}
