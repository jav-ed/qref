use anyhow::{Context,Result,bail};
use serde_json::{Value,json};
use std::fmt::Write;

/// The tracked registry is also the offline CLI catalogue. Resolve the state
/// from the active manifest, never from what happens to be in a download folder.
pub fn list(info:Option<&Value>,filter:Option<&str>)->Result<Value>{
    let mut registry:Vec<Value>=serde_json::from_str(include_str!("../Research/Sources.json"))?;
    for r in &mut registry {
        let group=r["group"].as_str().context("Missing source group")?;
        let state=match group {
            "Candidate"=>"candidate",
            "BuiltIn"=>"built_in",
            "Supplement"=>if info.is_some_and(|v|v["sources"]["Research"]["supplement"]==true){"installed"}else{"optional"},
            "Research"|"Hadith"|"Extended"|"Quran"=>if info.is_some_and(|v|v["sources"][group].is_object()){"installed"}else{"optional"},
            _=>bail!("Unknown source group {group}"),
        };
        r["state"]=json!(state);
    }
    if let Some(id)=filter {
        registry.retain(|r|r["id"]==id);
        if registry.is_empty(){bail!("Unknown source {id:?}. Run qref sources to list registry keys")}
    }
    Ok(json!({"command":"sources","sources":registry,
        "installed":info.map(|v|&v["sources"]),"coverage":info.map(|v|&v["coverage"])}))
}

pub fn text(v:&Value)->Result<String>{
    let mut out=String::new();
    for r in v["sources"].as_array().unwrap() {
        writeln!(out,"[{}] {} · {}\n  {}\n  {}\n  {}",r["state"].as_str().unwrap(),r["id"].as_str().unwrap(),
            r["title"].as_str().unwrap(),r["coverage"].as_str().unwrap(),r["limits"].as_str().unwrap(),r["url"].as_str().unwrap())?;
        for field in ["works","editions"] {
            if let Some(works)=r[field].as_object(){
                for (id,work) in works{
                    if field=="works" {
                        writeln!(out,"    {id} · {} · {}",work["title"].as_str().unwrap(),work["author"].as_str().unwrap())?;
                    }else{
                        writeln!(out,"    {id} · {} · Shamela {}",work["name"].as_str().unwrap(),work["shamela_id"])?;
                    }
                }
            }
        }
    }
    Ok(out.trim_end().into())
}
