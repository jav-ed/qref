use crate::{cli::*,install::index::{BOOKS,COUNTS}};
use crate::install::extra;
use anyhow::{Context,Result,bail,ensure};
use rusqlite::{Connection,Params};
use serde_json::{Value,json};
use unicode_normalization::{UnicodeNormalization,char::is_combining_mark};

pub fn search_form(s:&str)->String{
    // This projection is for discovery only. Verification reads the untouched record.
    s.nfc().filter(|&c|!is_combining_mark(c)&&c!='ـ')
        .map(|c|match c {'ٱ'|'أ'|'إ'|'آ'=>'ا',c if c.is_alphanumeric()=>c,_=>' '})
        .collect::<String>().to_lowercase()
}

fn rows(db:&Connection,sql:&str,args:impl Params)->Result<Vec<Value>>{
    let mut statement=db.prepare_cached(sql)?;
    let records=statement.query_map(args,|r|r.get::<_,String>(0))?;
    records.map(|s|Ok(serde_json::from_str(&s?)?)).collect()
}

pub const HADITH_SOURCE: &str = "fawazahmed0/hadith-api @1";

pub fn known(book:&str)->bool {extra::contains(book) || BOOKS.iter().any(|b|b.0==book)}

pub fn available(db: &Connection, book: &str) -> Result<bool> {
    Ok(db.query_row("SELECT EXISTS(SELECT 1 FROM entry WHERE book=?)", [book], |r|r.get(0))?)
}

pub fn provider(book: &str) -> &'static str {
    if extra::contains(book) {extra::CREDIT} else {HADITH_SOURCE}
}

pub fn credits<'a>(books: impl Iterator<Item=&'a str>) -> String {
    books.map(provider).collect::<std::collections::BTreeSet<_>>()
        .into_iter().collect::<Vec<_>>().join(" · ")
}

pub fn cite(row: &Value) -> String {
    if let Some(id) = row["source_id"].as_str() {return id.to_owned()}
    format!("{} {} (seq {})", row["book"].as_str().unwrap(), row["number"].as_str().unwrap_or("—"),
        row["sequence"].as_str().unwrap())
}
pub fn valid_number(s:&str)->bool {
    let parts:Vec<_>=s.split('.').collect();
    parts.len()<=2 && parts.iter().all(|p|!p.is_empty()&&p.bytes().all(|c|c.is_ascii_digit())) && !s.starts_with('0')
}

pub fn reports(db:&Connection,book:&str,num:&str,scheme:Numbering)->Result<Vec<Value>>{
    ensure!(known(book),"Unknown book {book}. Run qref get hadith --help for supported IDs");
    let extended = extra::contains(book);
    let group = if extended {"extended"} else {"hadith"};
    ensure!(available(db, book)?, "{book} is missing. Run qref fetch {group}");
    ensure!(!(scheme==Numbering::Sequence && extended),
        "{book} has printed and source IDs. Use --numbering source for an ID suffix.");
    if scheme==Numbering::Source {
        ensure!(extended && !num.is_empty() && num.bytes().all(|c|c.is_ascii_digit()||matches!(c,b'.'|b'm')),
            "Source IDs are for Ahmad and Darimi only. Use e.g. darimi 402.2 --numbering source");
    } else {
        ensure!(valid_number(num),"Invalid {book} number {num:?}. Use 2109 or 2109.01");
        ensure!(!extended || !num.contains('.'),"Use --numbering source for {book}:{num}");
    }
    let column=match scheme {
        Numbering::Source|Numbering::Sequence=>"seq",
        Numbering::Arabic if book=="muslim" && !num.contains('.')=>"base",
        Numbering::Arabic=>"num"
    };
    let mut found=rows(db,&format!("SELECT data FROM entry WHERE book=? AND {column}=? ORDER BY id"),[book,num])?;
    for row in &mut found { crate::research::enrich(db,row)?; }
    Ok(found)
}

pub fn passage(db:&Connection,key:&str)->Result<Vec<Value>>{
    let invalid=|| format!("Invalid ayah {key:?}. Use SURAH:AYAH or SURAH:START-END within one surah");
    let (s,a)=key.split_once(':').with_context(invalid)?;
    let (lo,hi)=a.split_once('-').unwrap_or((a,a));
    let parse=|n:&str|n.parse::<usize>().with_context(invalid);
    let (s,lo,hi)=(parse(s)?,parse(lo)?,parse(hi)?);
    ensure!((1..=114).contains(&s) && lo>0 && hi>=lo && hi<=COUNTS[s-1],"{}",invalid());
    let mut out=vec![];
    for a in lo..=hi {
        let v=rows(db,"SELECT data FROM entry WHERE book='quran' AND seq=?",[format!("{s}:{a}")])?;
        ensure!(v.len()==1,"Quran {s}:{a} unavailable. Check qref status and fetch quran");
        out.extend(v);
    }
    Ok(out)
}

fn project(row:&mut Value,edition:Edition,langs:&[Lang]){
    let r=row.as_object_mut().unwrap();
    let uth=r.remove("uthmani").unwrap();
    if edition==Edition::Uthmani {r.insert("ar".into(),uth);}
    if !langs.contains(&Lang::De){r.remove("de");}
    if !langs.contains(&Lang::En){r.remove("en");}
}

fn result(mut rows:Vec<Value>,quran:bool,edition:Edition,langs:&[Lang])->Value{
    if !quran {
        let source=credits(rows.iter().filter_map(|row| row["book"].as_str()));
        return json!({"source":source,"results":rows})
    }
    for r in &mut rows {project(r,edition,langs);}
    let translations:Vec<_>=langs.iter().filter_map(|l|match l{
        Lang::En=>Some("en.sahih (Saheeh International)"),
        Lang::De=>Some("de.bubenheim (Bubenheim & Elyas)"),
        _=>None,
    }).collect();
    json!({"source":format!("Tanzil Project https://tanzil.net/ {edition:?} 1.1"),
        "translations":translations,"results":rows})
}

pub fn get(db:&Connection,cmd:Get)->Result<Value>{
    match cmd {
        Get::Quran{reference,edition,lang}=>Ok(result(passage(db,&reference)?,true,edition,&lang)),
        Get::Hadith{book,number,numbering}=>{
            let found=reports(db,&book,&number,numbering)?;
            ensure!(!found.is_empty(),"No {book} {number} in {numbering:?} numbering. Check qref status or --numbering");
            let mut value=result(found,false,Edition::Simple,&[]);
            value["numbering"]=json!(format!("{numbering:?}"));
            Ok(value)
        }
    }
}

pub fn search(db:&Connection,s:Search)->Result<Value>{
    let quran=s.corpus==Corpus::Quran;
    ensure!(quran||s.edition.is_none(),"--edition is only valid for Quran searches");
    if let Some(b)=&s.book {ensure!(!quran && known(b),"Invalid --book {b} for {:?}. See qref get hadith --help",s.corpus);}
    let edition=s.edition.unwrap_or(Edition::Simple);
    let lang=s.lang.unwrap_or_else(||if s.words.chars().any(|c|('\u{600}'..='\u{6ff}').contains(&c)){Lang::Ar}else{Lang::En});
    if let Some(b)=&s.book {
        ensure!(available(db,b)?,"Book {b} is missing. See qref status");
        ensure!(lang==Lang::Ar || !extra::contains(b),"{b} has Arabic text only. Search with --lang ar");
    }
    let column=match lang {
        Lang::Ar if edition==Edition::Uthmani=>"uthmani",
        Lang::Ar=>"ar", Lang::En=>"en",Lang::De if quran=>"de",
        _=>bail!("German text is only installed for the Quran. Use --lang ar or en for hadith")
    };
    if !quran && lang==Lang::En {
        let installed:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM entry WHERE book='bukhari')", [], |r|r.get(0))?;
        ensure!(installed, "No English hadith library. Use qref fetch hadith or search in Arabic");
    }
    let normalized=search_form(&s.words);
    let tokens:Vec<_>=normalized.split_whitespace().collect();
    ensure!(!tokens.is_empty() && tokens.len()<=100,"Search needs 1–100 words, got {}",tokens.len());
    // Common attached Arabic articles/conjunctions must not hide a word.
    // Phrase searches retain exact token boundaries.
    let expression=if s.phrase {
        format!("\"{}\"",tokens.join(" "))
    } else {
        tokens.iter().map(|word|{
            if lang==Lang::Ar {
                let forms=["","ال","و","وال","ف","فال","ب","بال","ل","لل","ك","كال"];
                let terms=forms.iter().map(|prefix|format!("\"{prefix}{word}\"")).collect::<Vec<_>>();
                format!("({})",terms.join(" OR "))
            }else{format!("\"{word}\"")}
        }).collect::<Vec<_>>().join(" AND ")
    };
    let query=format!("{column} : ({expression})");
    let filter=if quran {"book='quran'"} else {"book<>'quran'"};
    let sql=format!("SELECT data FROM words JOIN entry ON words.rowid=entry.id
        WHERE words MATCH ?1 AND {filter} AND (?2 IS NULL OR book=?2) ORDER BY rank,entry.id LIMIT ?3");
    let mut found=rows(db,&sql,rusqlite::params![query,s.book,s.limit])?;
    if !quran {for row in &mut found {crate::research::enrich(db,row)?;}}
    Ok(result(found,quran,edition,&[lang]))
}

// Phrase hits are leads for a researcher, never evidence for a different citation.
pub fn other_wordings(db:&Connection,book:&str,quote:&str)->Result<Vec<Value>>{
    let key=search_form(&quote.replace('ﷺ',"صلى الله عليه وسلم"));
    let tokens:Vec<_>=key.split_whitespace().collect();
    if tokens.len()<3 {return Ok(vec![])}
    let phrase=format!("ar : \"{}\"",tokens.join(" "));
    rows(db,"SELECT data FROM words JOIN entry ON words.rowid=entry.id
        WHERE words MATCH ? AND book=? ORDER BY id LIMIT 8",[&phrase,book])
}
