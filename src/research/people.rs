use super::{Connection,Result,Value,json,label,query,rows};
use anyhow::{ensure,Context};
use rusqlite::OptionalExtension;

pub fn card(db:&Connection,key:&str)->Result<Option<Value>>{
    Ok(rows(db,"SELECT body FROM card WHERE key=?",[key])?.pop())
}

fn profile(db:&Connection,key:&str)->Result<Value>{
    if let Some(id)=key.strip_prefix("card:"){
        let body=card(db,id)?.with_context(||format!("Card {id} absent. Check qref status for optional cards"))?;
        return Ok(json!({"key":key,"supplement":body}))
    }
    let entry=rows(db,"SELECT body FROM person WHERE key=?",[key])?.pop()
        .with_context(||format!("Unknown narrator key {key}. Use qref narrator NAME or a key from qref chain"))?;
    let card_id:Option<String>=db.query_row("SELECT card FROM card_member WHERE person=?",[key],|r|r.get(0)).optional()?;
    let other=match card_id {Some(c)=>card(db,&c)?,None=>None};
    let mentions:i64=db.query_row("SELECT count(*) FROM mention WHERE person=?",[key],|r|r.get(0))?;
    Ok(json!({"key":key,"dictionary":entry,"mentions":mentions,"supplement":other,
        "anonymous":entry["id"].as_i64().is_some_and(|i|i<=2)}))
}

pub fn find(db:&Connection,input:&str,limit:u32,all:bool)->Result<Value>{
    let mut out=json!({"all":all,"query":input,
        "warning":"Dictionary tags may be ambiguous. Supplemental biographies and opinions come from an external database. Verify the cited works."});
    if input.contains(':'){
        out["profile"]=profile(db,input)?;
        return Ok(out)
    }
    let term=query::search_form(input).split_whitespace().collect::<Vec<_>>().join(" ");
    ensure!(!term.is_empty(),"Supply an Arabic name or a book-qualified narrator ID");
    // Match aliases in each book, grouping only by an explicit card crosswalk.
    let mut stmt=db.prepare("SELECT DISTINCT coalesce('card:'||cm.card,p.key),coalesce(c.label,p.label)
        FROM person p LEFT JOIN card_member cm ON cm.person=p.key LEFT JOIN card c ON c.key=cm.card
        WHERE instr(p.terms,?1)>0 UNION SELECT 'card:'||key,label FROM card WHERE instr(terms,?1)>0")?;
    let mut candidates=stmt.query([&term])?;
    let mut hits=vec![];
    while let Some(r)=candidates.next()? {
        hits.push(json!({"key":r.get::<_,String>(0)?,"name":r.get::<_,String>(1)?}));
    }
    hits.sort_by_key(|r|{
        let name=query::search_form(&label(&r["name"]));
        (!name.starts_with(&term),name.len(),label(&r["key"]))
    });
    out["total"]=json!(hits.len());
    hits.truncate(limit as usize);
    if hits.len()==1 && out["total"]==1 {out["profile"]=profile(db,&label(&hits[0]["key"]))?;}
    out["matches"]=json!(hits);
    Ok(out)
}
