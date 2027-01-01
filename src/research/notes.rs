use super::{Connection,Result,Value,header,json,label,rows};
use anyhow::{Context,ensure};

fn reviews()->Result<Vec<Value>>{
    Ok(serde_json::from_str(include_str!("../../Research/Reviews.json"))?)
}

pub fn identification(id:&str)->Result<Value>{
    for review in reviews()? {
        if review["companion_note"].is_object() && review["ids"].as_array().is_some_and(|ids|ids.iter().any(|key|key==id)) {
            return Ok(review["companion_note"].clone())
        }
    }
    Ok(Value::Null)
}

pub fn citations(id:&str)->Result<Vec<Value>>{
    let mut links=vec![];
    for item in reviews()? {
        let keys=item["ids"].as_array().context("Review without report IDs")?;
        if item["link"]!=true || !keys.iter().any(|k|k==id) {continue}
        for key in keys.iter().filter(|k|*k!=id) {
            links.push(json!({"kind":"cited_parallel","source":item["source"],
                "locator":item["locator"],"other":key,"scope":item["scope"]}));
        }
    }
    Ok(links)
}

fn attached(db:&Connection,r:&Value)->Result<Vec<Value>>{
    rows(db,"SELECT body FROM annotation WHERE key IN (SELECT annotation FROM note WHERE id=?) ORDER BY key",
        [label(&r["id"])])
}

pub fn commentary(db:&Connection,reports:Vec<Value>,work:Option<String>,include:bool)->Result<Value>{
    let mut groups=vec![];
    if let Some(key)=&work{
        let known:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM annotation WHERE json_extract(body,'$.work')=?)",
            [key],|r|r.get(0))?;
        ensure!(known,"Unknown commentary {key}. See qref sources --json for work IDs.");
    }
    for r in reports {
        let mut selected=vec![];
        let mut hidden=0;
        for entry in attached(db,&r)? {
            if work.as_ref().is_some_and(|id|entry["work"]!=id.as_str()){continue}
            if entry["attribution"]!="verified" && !include {hidden+=1;continue}
            selected.push(entry);
        }
        groups.push(json!({"report":header(&r),"entries":selected,"uncertain_hidden":hidden}));
    }
    Ok(json!({"groups":groups,"warning":"Attribution is the provider's textual check. An annotation can cover several reports. No commentary in this release for Darimi. Verify the edition before quoting."}))
}

pub fn criticism(db:&Connection,reports:Vec<Value>)->Result<Value>{
    let curated=reviews()?;
    let leads:Vec<Value>=serde_json::from_str(include_str!("../../Research/Leads.json"))?;
    let mut groups=vec![];
    for r in reports {
        let key=&r["id"];
        let matches=|v:&&Value|v["ids"].as_array().is_some_and(|ids|ids.contains(key));
        let cases=curated.iter().filter(matches).collect::<Vec<_>>();
        let pending=leads.iter().filter(matches).collect::<Vec<_>>();
        let assessments=r["gradings"].as_array().into_iter().flatten().collect::<Vec<_>>();
        let mut passages=vec![];
        for entry in attached(db,&r)? {
            if entry["attribution"]!="verified" {continue}
            let text=entry["text"].as_str().context("No commentary text")?;
            // Keyword hits may concern a different variant, a quotation or a rebuttal.
            for term in ["انقطاع","منقطع","تدليس","أعله","إسناده ضعيف","اختلف في","لم يسمع","اعترض","وهم","الدارقطني"] {
                if let Some((before,after))=text.split_once(term) {
                    if term=="وهم" && !(before.ends_with(' ')&&after.starts_with(' ')) {continue}
                    let prefix=before.chars().rev().take(65).collect::<Vec<_>>().into_iter().rev().collect::<String>();
                    let suffix=after.chars().take(110).collect::<String>();
                    passages.push(json!({"work":entry["work"],"author":entry["work_info"]["author"],
                        "n":entry["n"],"matched":term,"context":format!("{prefix}{term}{suffix}")}));
                    break
                }
            }
        }
        groups.push(json!({"report":header(&r),"reviews":cases,"unverified_leads":pending,
            "provider_assessments":assessments,"commentary_search_hits":passages}));
    }
    Ok(json!({"groups":groups,"warning":"Partial coverage. Leads from the grading log and commentary keyword hits require review. Absence of criticism here says nothing about authenticity."}))
}
