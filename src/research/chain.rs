use super::{Connection,Result,Value,header,json,label,query};
use std::collections::{BTreeMap,BTreeSet};

fn year_range(card:&Value,field:&str)->Option<(i64,i64)>{
    let mut years=vec![];
    for claim in card[field].as_array()? {
        if claim["uncertain"]==true || claim["conflict"]==true {continue}
        years.extend(claim["years"].as_array()?.iter().filter_map(Value::as_i64).filter(|n|*n>0));
    }
    Some((*years.iter().min()?, *years.iter().max()?))
}

fn nodes(db:&Connection,r:&Value)->Result<Vec<Value>>{
    let mut stmt=db.prepare_cached("SELECT m.person,m.body,p.body,c.key,c.body FROM mention m
        LEFT JOIN person p ON m.person=p.key LEFT JOIN card_member cm ON cm.person=m.person
        LEFT JOIN card c ON c.key=cm.card WHERE m.id=? ORDER BY m.ordinal")?;
    let mut data=stmt.query([label(&r["id"])])?;
    let mut out=vec![];
    while let Some(row)=data.next()? {
        let local:Option<String>=row.get(0)?;
        let tag:Value=serde_json::from_str(row.get_ref(1)?.as_str()?)?;
        let person:Value=serde_json::from_str(row.get_ref(2)?.as_str_or_null()?.unwrap_or("null"))?;
        let card:Option<String>=row.get(3)?;
        let bio:Value=serde_json::from_str(row.get_ref(4)?.as_str_or_null()?.unwrap_or("null"))?;
        let unnamed=tag["id"].is_null()||tag["id"].as_i64().is_some_and(|id|id<=2);
        // Anonymous IDs group many different people. Never use them for convergence.
        let identity=if unnamed {None}
            else if person["taqrib_no"].is_number() {Some(format!("taqrib:{}",person["taqrib_no"]))}
            else if let Some(key)=&card {Some(format!("card:{key}"))}
            else {local.clone()};
        out.push(json!({"key":local,"identity":identity,"tag":tag,"name":bio["name"],"card":card,
            "unnamed":unnamed,"ibn_hajar":person["grade"],"taqrib_no":person["taqrib_no"],
            "birth":year_range(&bio,"birth"),"death":year_range(&bio,"death"),
            "teachers":bio["teachers"],"link_note":person["link_note"],"uncertain":bio["possible"]}));
    }
    Ok(out)
}

fn folded(s:&str)->String{
    query::search_form(s).split_whitespace().collect::<Vec<_>>().join(" ")
}

fn relation(a:&Value,b:&Value)->Value{
    let evidence=a["teachers"].as_array().and_then(|list|list.iter()
        .find(|e| !b["card"].is_null() && label(&e["card"])==b["card"]));
    let date_conflict=matches!((a["birth"][0].as_i64(),b["death"][1].as_i64()),
        (Some(first),Some(last)) if first>last);
    json!({"student":a["key"],"teacher":b["key"],"evidence":evidence,
        "chronology_conflict":date_conflict,
        "status":if date_conflict {"possible_date_gap"}else if evidence.is_some(){"also_in_teacher_index"}
            else {"order_only"}})
}

fn trace(db:&Connection,r:&Value)->Result<Value>{
    let mut list=nodes(db,r)?;
    let raw=r["isnad"].as_str().unwrap_or("");
    let normalized=folded(raw);
    let mut remaining=normalized.as_str();
    let mut alerts=BTreeSet::new();
    if list.is_empty(){alerts.insert("No narrator tags in this record.");}
    if r["companion"].is_null(){alerts.insert("Companion not tagged. Inspect the complete report for names outside the split.");}
    if raw.contains("بهذا الإسناد") || raw.contains("بمثله") || raw.contains("بهذا السند"){
        alerts.insert("The wording refers to another route. This record may be abbreviated.");
    }
    let mut branch=1;
    let mut aligned=true;
    for i in 0..list.len(){
        let name=folded(&label(&list[i]["tag"]["name"]));
        let mut transition="start";
        let anchor=if name.is_empty(){None}else{remaining.split_once(&name)};
        if let Some((before,after))=anchor {
            let switch=before.split_whitespace().any(|w|w=="ح");
            let parallel=before.trim().is_empty() && i>0;
            if switch {
                branch+=1;
                transition="switch";
            } else if parallel || before.trim()=="و" || before.trim()=="او" {
                transition="grouped_names";
                alerts.insert("Adjacent names may denote co-narrators. Do not join them as a pair.");
            } else if i>0 && aligned {
                transition="ordered_mentions";
                if list[i-1]["unnamed"]!=true && list[i]["unnamed"]!=true {
                    let link=relation(&list[i-1],&list[i]);
                    if link["chronology_conflict"]==true {
                        alerts.insert("Possible date gap. Check the identities and date sources.");
                    }
                    list[i]["preceding_pair"]=link;
                }
            } else if i>0 {transition="unresolved";}
            remaining=after;
            aligned=true;
        } else {
            transition="unresolved";
            aligned=false;
            alerts.insert("A tag could not be aligned to the extracted chain. Inspect the Arabic.");
        }
        if list[i]["unnamed"]==true {alerts.insert("An unnamed transmitter prevents identity matching.");}
        list[i]["branch"]=json!(branch);
        list[i]["transition"]=json!(transition);
    }
    for item in &mut list {item.as_object_mut().unwrap().remove("teachers");}
    if !raw.is_empty() && (normalized.split_whitespace().any(|w|w=="ح") && branch==1) {
        alerts.insert("Possible unaligned route switch. Read the full Arabic chain.");
    }
    Ok(json!({"report":header(r),"isnad":raw,"text":r["text"],"split_method":r["matn_method"],
        "mentions":list,"segments":branch,"review":alerts}))
}

pub fn run(db:&Connection,reports:&[Value])->Result<Value>{
    let routes=reports.iter().map(|r|trace(db,r)).collect::<Result<Vec<_>>>()?;
    let mut seen=BTreeMap::<String,BTreeSet<String>>::new();
    for route in &routes {
        for node in route["mentions"].as_array().unwrap() {
            if let Some(id)=node["identity"].as_str(){
                seen.entry(id.into()).or_default().insert(label(&route["report"]["id"]));
            }
        }
    }
    let mut differences=vec![];
    for route in &routes{
        let mut unique=BTreeSet::new();
        for n in route["mentions"].as_array().unwrap() {
            if let Some(id)=n["identity"].as_str() {
                if seen[id].len()==1 {unique.insert(id);}
            }
        }
        differences.push(json!({"id":route["report"]["id"],"only_here":unique}));
    }
    seen.retain(|_,v|v.len()>1);
    Ok(json!({"routes":routes,"shared":seen,"differences":differences,
        "warning":"Ordered tags and possible branches, not proof of direct transmission. Teacher index and dates are supplementary leads. A missing tag is not proof of a broken chain."}))
}
