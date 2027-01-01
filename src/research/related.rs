use super::{Connection,Result,Value,header,json,label,query,rows};
use std::collections::{BTreeMap,BTreeSet};

type Candidates = BTreeMap<String,Vec<Value>>;

fn terms(text:&str)->Vec<String>{
    query::search_form(text).split_whitespace()
        .filter(|s|!matches!(*s,"قال"|"فقال"|"عن"|"الله"|"صلى"|"عليه"|"وسلم"|"رسول"|"ان"|"في"|"من"|"و"|"ما"))
        .map(str::to_string).collect()
}

// Require a shared phrase, then rank by overlap of distinct words. This is
// independent of the provider's inferred links and makes no authenticity claim.
fn local(db:&Connection,r:&Value,found:&mut Candidates)->Result<()> {
    let words=terms(r["matn"].as_str().unwrap_or(""));
    let target:BTreeSet<_>=words.iter().collect();
    if target.len()<3 {return Ok(())}
    let normalized=query::search_form(r["matn"].as_str().unwrap());
    let tokens=normalized.split_whitespace().collect::<Vec<_>>();
    let phrases:Vec<_>=tokens.windows(3).filter(|p|terms(&p.join(" ")).len()>=2)
        .map(|w|format!("\"{}\"",w.join(" "))).collect();
    let mut seen=BTreeSet::new();
    for part in phrases.chunks(40) {
        let mut stmt=db.prepare_cached("SELECT id,json_extract(body,'$.matn') FROM wording
            JOIN report ON report.rowid=wording.rowid WHERE wording MATCH ?")?;
        let mut hits=stmt.query([part.join(" OR ")])?;
        while let Some(hit)=hits.next()? {
            let key:String=hit.get(0)?;
            if key==r["id"] || !seen.insert(key.clone()){continue}
            let matched=terms(hit.get_ref(1)?.as_str()?);
            let other:BTreeSet<_>=matched.iter().collect();
            let overlap=target.intersection(&other).count();
            let score=2.*overlap as f64/(target.len()+other.len()) as f64;
            if overlap>=3 && score>=0.35 {
                found.entry(key).or_default().push(json!({"kind":"wording_candidate",
                    "source":"qref Arabic trigram + word overlap","score":(score*1000.).round()/1000.}));
            }
        }
    }
    Ok(())
}

fn collect(db:&Connection,r:&Value)->Result<Candidates>{
    let id=label(&r["id"]);
    let mut out=Candidates::new();
    let mut stmt=db.prepare("SELECT target,kind,score,locator FROM relation WHERE origin=?1
        UNION SELECT origin,kind,score,locator FROM relation WHERE target=?1")?;
    let mut edge=stmt.query([&id])?;
    while let Some(row)=edge.next()? {
        let to:String=row.get(0)?;
        if to==id {continue}
        let kind:String=row.get(1)?;
        let evidence=match kind.as_str(){
            "same"=>"same_companion_candidate",
            "unknown"=>"unknown_companion_candidate",
            "shahid"=>"different_companion_candidate",
            _=>"supplemental_cross_reference",
        };
        out.entry(to).or_default().push(json!({"kind":evidence,"category":kind,
            "source":row.get::<_,String>(3)?,"score":row.get::<_,Option<f64>>(2)?}));
    }
    for link in super::notes::citations(&id)? {
        out.entry(label(&link["other"])).or_default().push(link);
    }
    local(db,r,&mut out)?;
    Ok(out)
}

fn rank(hit:&Value)->(u8,i64){
    let k=match hit["kind"].as_str(){
        Some("cited_parallel")=>5, Some("same_companion_candidate")=>4,
        Some("different_companion_candidate")=>3, Some("wording_candidate")=>2,
        _=>1,
    };
    (k,(hit["score"].as_f64().unwrap_or(0.)*1000.) as i64)
}

pub fn find(db:&Connection,reports:Vec<Value>,same:bool,all:bool,limit:u32)->Result<Value>{
    let mut groups=vec![];
    for r in reports {
        let mut items=vec![];
        let mut unresolved=vec![];
        for (key,mut why) in collect(db,&r)? {
            let Some(mut t)=rows(db,"SELECT body FROM report WHERE id=?",[&key])?.pop() else {
                if !same {unresolved.push(key);}
                continue
            };
            t["companion_note"]=super::notes::identification(&key)?;
            let companion=|v:&Value| v["companion"]["id"].as_i64().or_else(||v["companion_note"]["id"].as_i64());
            let (a,b)=(companion(&r),companion(&t));
            let tagged=if a.is_none_or(|id|id<=2) || b.is_none_or(|id|id<=2) {"unknown"} else if a==b {"same"} else {"different"};
            let provider_same=why.iter().any(|w|w["category"]=="same");
            if same && !(tagged=="same" || (tagged=="unknown" && provider_same)) {continue}
            why.sort_by_key(|e|std::cmp::Reverse(rank(e)));
            let mut item=header(&t);
            item["evidence"]=json!(why);
            item["mapping"]=json!("research source ID");
            item["companion_match"]=json!(tagged);
            item["excerpt"]=json!(t["matn"].as_str().map(|s|s.chars().take(165).collect::<String>()));
            items.push(item);
        }
        items.sort_by_key(|i|std::cmp::Reverse(rank(&i["evidence"][0])));
        let count=items.len();
        if !all {items.truncate(limit as usize)}
        groups.push(json!({"report":header(&r),"total":count,"matches":items,"unresolved_targets":unresolved}));
    }
    Ok(json!({"groups":groups,"warning":"Provider links and wording overlap are leads. Coverage is incomplete. Scores never measure reliability."}))
}
