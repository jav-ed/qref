use anyhow::{Context,Result,bail,ensure};
use serde_json::Value;
use std::{fs,path::{Path,PathBuf}};
use regex::Regex;
use walkdir::WalkDir;

pub fn paths(path:&Path)->Result<Vec<PathBuf>>{
    if path.is_file(){return Ok(vec![path.to_owned()])}
    ensure!(path.is_dir(),"{}: expected a file or directory",path.display());
    let mut list=vec![];
    for e in WalkDir::new(path).sort_by_file_name(){
        let e=e?;
        if e.file_type().is_file() && matches!(e.file_name().to_str(),Some("ayat_Texts.ts"|"hadiths_Texts.ts")){
            list.push(e.into_path());
        }
    }
    ensure!(!list.is_empty(),"{} contains no ayat_Texts.ts or hadiths_Texts.ts files",path.display());
    Ok(list)
}

// Read only literal exported arrays. Reject unsupported statements instead of
// evaluating user-controlled TypeScript or silently skipping a declaration.
pub fn rows(path:&Path)->Result<Vec<(String,Value)>>{
    let source=fs::read_to_string(path)?;
    let mut rows=vec![];
    match path.extension().and_then(|s|s.to_str()){
        Some("json")=>{
            for (i,v) in serde_json::from_str::<Vec<Value>>(&source)?.into_iter().enumerate(){
                rows.push((format!("row {}",i+1),v));
            }
        }
        Some("ts")=>{
            let decl=Regex::new(r"^export\s+const\s+(\w+)\s*(?::\s*\w+\s*\[\s*\])?\s*=\s*")?;
            let mut chunk=String::new();
            for (i,line) in source.lines().enumerate(){
                let line=line.trim();
                if chunk.is_empty()&&(line.is_empty()||line.starts_with("//")||line.starts_with("import type ")){continue}
                chunk.push_str(line);
                chunk.push('\n');
                if !line.ends_with(';'){continue}
                let name=decl.captures(&chunk).with_context(||format!("Expected an exported literal array ending at line {}",i+1))?;
                let data=chunk[name.get(0).unwrap().end()..].trim_end().strip_suffix(';').unwrap().trim();
                ensure!(data.starts_with('[')&&data.ends_with(']'),"Expected array for {}",&name[1]);
                let entries:Vec<Value>=json5::from_str(data).with_context(||format!("Reading {} ending at line {}",&name[1],i+1))?;
                ensure!(!entries.is_empty(),"{} has no entries",&name[1]);
                for (n,v) in entries.into_iter().enumerate(){
                    rows.push((format!("{}[{}]",&name[1],n),v));
                }
                chunk.clear();
            }
            ensure!(chunk.is_empty(),"Incomplete array or unsupported statement at end of file. End each export with ];");
        }
        _=>bail!("Expected a .json array or a .ts file of exported data arrays")
    }
    ensure!(!rows.is_empty(),"No quotation rows found");
    Ok(rows)
}

pub fn citation(label:&str)->Result<(String,String)>{
    let (book,num)=label.trim().rsplit_once(' ').with_context(||format!("Expected collection and number in {label:?}"))?;
    let id=book.to_ascii_lowercase().replace([' ','-',char::from(39)],"");
    let book=match id.as_str(){
        "albukhari"|"sahihalbukhari"=>"bukhari","sahihmuslim"=>"muslim","attirmidhi"=>"tirmidhi",
        "musnadahmad"=>"ahmad","aldarimi"|"sunandarimi"|"sunanaldarimi"=>"darimi","annasai"=>"nasai","muwattamalik"=>"malik",other=>other,
    };
    Ok((book.to_string(),num.to_string()))
}
