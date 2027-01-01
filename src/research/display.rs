use super::{Value,Result,label};
use std::fmt::Write;
use anyhow::bail;

fn items(v:&Value)->&[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}

fn heading(out:&mut String,h:&Value)->Result<()> {
    writeln!(out,"\n{}  ·  source {}  ·  {}  {}",label(&h["citation"]),label(&h["id"]),
        label(&h["edition"]["name"]),h["location"])?;
    if let Some(basis)=h["companion_note"]["basis"].as_str(){
        writeln!(out,"Companion note ({}) · {basis}",label(&h["companion_note"]["source"]))?;
    }
    if h["mapping"]=="grouped_crosswalk" {writeln!(out,"Grouped cross-reference. Confirm the variant.")?;}
    Ok(())
}

fn related(out:&mut String,g:&Value)->Result<()>{
    let matches=items(&g["matches"]);
    writeln!(out,"{} of {} linked passages, {} unresolved targets",matches.len(),g["total"],items(&g["unresolved_targets"]).len())?;
    for m in matches {
        writeln!(out,"{}  [{}]  Companion: {}",label(&m["citation"]),label(&m["id"]),label(&m["companion_match"]))?;
        for e in items(&m["evidence"]){
            let mut line=format!("  {} · {}",label(&e["kind"]),label(&e["source"]));
            for k in ["score","category","locator"] {
                if !e[k].is_null(){write!(line," · {}",label(&e[k]))?;}
            }
            writeln!(out,"{line}")?;
        }
        writeln!(out,"  {}",label(&m["excerpt"]))?;
    }
    Ok(())
}

fn routes(out:&mut String,v:&Value)->Result<()> {
    for route in items(&v["routes"]){
        heading(out,&route["report"])?;
        writeln!(out,"{}",label(&route["isnad"]))?;
        for n in items(&route["mentions"]){
            write!(out,"  {}  {}  {}  {}",n["branch"],label(&n["transition"]),label(&n["key"]),label(&n["tag"]["name"]))?;
            for k in ["name","identity","ibn_hajar"] {
                if n[k].is_string(){write!(out," · {}",label(&n[k]))?;}
            }
            let pair=&n["preceding_pair"];
            if !pair.is_null(){write!(out," · {}",label(&pair["status"]))?;}
            writeln!(out)?;
        }
        for alert in items(&route["review"]){writeln!(out,"  Review · {}",label(alert))?;}
    }
    if items(&v["routes"]).len()>1 {
        writeln!(out,"Shared identities: {}",v["shared"])?;
        for diff in items(&v["differences"]) {
            writeln!(out,"Only in {}: {}",label(&diff["id"]),diff["only_here"])?;
        }
    }
    writeln!(out,"{}",label(&v["warning"]))?;
    Ok(())
}

fn narrator(out:&mut String,v:&Value)->Result<()> {
    if v["profile"].is_null(){
        writeln!(out,"{} matching profiles. Use qref narrator KEY for details.",v["total"])?;
        for r in items(&v["matches"]){writeln!(out,"{}  {}",label(&r["key"]),label(&r["name"]))?;}
        return Ok(())
    }
    let p=&v["profile"];
    let bio=&p["supplement"];
    writeln!(out,"{} · {}",label(&p["key"]),label(&bio["name"]))?;
    if let Some(t)=p["dictionary"]["taqrib_text"].as_str(){
        writeln!(out,"Ibn Hajar · Taqrib {} · p. {}\n{t}",p["dictionary"]["taqrib_no"],p["dictionary"]["taqrib_page"])?;
    }
    if p["anonymous"]==true {writeln!(out,"Unnamed tag. Several people may share it.")?;}
    if bio.is_null(){writeln!(out,"No supplemental profile. See --json for dictionary forms and notes.")?;return Ok(())}
    if !bio["possible"].is_null(){writeln!(out,"Review possible identity links in --json before combining profiles.")?;}
    if !bio["differs"].is_null(){writeln!(out,"Conflicting biographical data: {}",bio["differs"])?;}
    if let Some(name)=bio["full_name"].as_str(){writeln!(out,"{name}")?;}
    for k in ["birth","death","places","kunya","known_as","tabaqa","ibn_hajar"] {
        for fact in items(&bio[k]){
            writeln!(out,"{k} · {} · {}",label(&fact["text"]),fact["from"])?;
        }
    }
    let max=if v["all"]==true{usize::MAX}else{5};
    for k in ["teachers","students"] {
        let group=items(&bio[k]);
        writeln!(out,"{k} ({})",group.len())?;
        for n in group.iter().take(max){
            writeln!(out,"  card:{}  {}  ({} reports)",label(&n["card"]),label(&n["name"]),n["hadiths"])?;
        }
    }
    writeln!(out,"Attributed statements · external supplement")?;
    for item in items(&bio["opinions"]).iter().take(max){
        for text in items(&item["sayings"]).iter().take(max){
            writeln!(out,"  {} · {}",label(&item["scholar"]),label(text))?;
        }
    }
    writeln!(out,"Biographical references (not necessarily the source of each statement)")?;
    for source in items(&bio["sources"]).iter().take(max) {
        writeln!(out,"  {}",label(&source["text"]))?;
    }
    if v["all"]!=true{writeln!(out,"Showing up to five per list. Use --all or --json for all entries.")?;}
    Ok(())
}

fn criticism(out:&mut String,g:&Value)->Result<()>{
    if items(&g["reviews"]).is_empty(){writeln!(out,"No editorial review for this record.")?;}
    for r in items(&g["reviews"]){
        for k in ["question","objection","reply","open","locator","source"]{
            writeln!(out,"{k} · {}",label(&r[k]))?;
        }
    }
    for l in items(&g["unverified_leads"]){
        writeln!(out,"Unverified lead · {} · {} · {}",label(&l["scope"]),label(&l["source"]),label(&l["locator"]))?;
    }
    assessments(out,&g["provider_assessments"])?;
    for item in items(&g["commentary_search_hits"]){
        writeln!(out,"Keyword lead · {} #{} · …{}…",label(&item["work"]),item["n"],label(&item["context"]))?;
    }
    Ok(())
}

fn assessments(out:&mut String,grades:&Value)->Result<()>{
    for item in items(grades){
        let by=item["by"].as_str().or_else(||item["name"].as_str()).unwrap_or("unattributed");
        let text=item["text"].as_str().or_else(||item["grade"].as_str()).unwrap_or("—");
        write!(out,"  {by} · {text}")?;
        for k in ["scope","part","qualified","truncated","isnad","ref"]{
            if !item[k].is_null(){write!(out," · {k} {}",item[k])?;}
        }
        writeln!(out)?;
    }
    Ok(())
}

pub fn text(v:&Value)->Result<String>{
    let mut out=format!("{}\n",label(&v["source"]));
    let name=label(&v["command"]);
    match name.as_str() {
        "chain"=>routes(&mut out,v)?,
        "narrator"=>narrator(&mut out,v)?,
        "compare"=>{
            for side in ["left","right"]{
                let r=&v[side];
                heading(&mut out,r)?;
                writeln!(out,"{side} · {}",label(&r["matn"]))?;
                assessments(&mut out,&r["base_grades"])?;
                assessments(&mut out,&r["gradings"])?;
            }
            writeln!(out,"Word changes (− left, + right)")?;
            for c in items(&v["changes"]){
                write!(out,"{}{} ",if c["side"]=="left"{"−"}else{"+"},label(&c["word"]))?;
            }
            writeln!(out)?;
            if v["identical"]==true{writeln!(out,"Identical wording.")?;}
            routes(&mut out,&v["routes"])?;
        }
        _=>for g in items(&v["groups"]){
            heading(&mut out,&g["report"])?;
            match name.as_str(){
                "related"=>related(&mut out,g)?,
                "criticism"=>criticism(&mut out,g)?,
                "commentary"=>{
                    writeln!(out,"{} linked entries, {} uncertain hidden. Use --include-uncertain to inspect.",items(&g["entries"]).len(),g["uncertain_hidden"])?;
                    for e in items(&g["entries"]){
                        writeln!(out,"{} · {} · {} #{} · {}\n{}",label(&e["work_info"]["author"]),
                            label(&e["work_info"]["title"]),label(&e["work"]),e["n"],label(&e["attribution"]),label(&e["text"]))?;
                    }
                }
                _=>bail!("No renderer for {name}"),
            }
        }
    }
    if name!="chain"{writeln!(out,"\n{}",label(&v["warning"]))?;}
    Ok(out.trim_end().into())
}
