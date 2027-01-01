use super::{Connection,Value,Result,header,json,label,chain,rows,query};
use similar::{ChangeTag, TextDiff};
use anyhow::ensure;

fn comparison_side(db:&Connection,r:&Value)->Result<Value>{
    let mut side=header(r);
    let seq=r["refs"]["fawazahmed0"].clone();
    if seq.is_number(){
        let records=rows(db,"SELECT data FROM entry WHERE book=? AND seq=?",
            [label(&r["collection"]),label(&seq)])?;
        if let Some(base)=records.first(){
            side["base_grades"]=base["grades"].clone();
            side["base_source"]=json!(query::HADITH_SOURCE);
        }
    }
    for k in ["matn","isnad","matn_method","matn_confidence","gradings","text"]{
        side[k]=r[k].clone();
    }
    Ok(side)
}

pub fn run(db:&Connection,left:&Value,right:&Value)->Result<Value>{
    let a=left["matn"].as_str().unwrap_or("");
    let b=right["matn"].as_str().unwrap_or("");
    ensure!(!a.trim().is_empty() && !b.trim().is_empty(),"Both reports need an identified matn to compare");
    let mut changes=vec![];
    for change in TextDiff::from_words(a,b).iter_all_changes(){
        if change.tag()==ChangeTag::Equal {continue}
        changes.push(json!({"side":if change.tag()==ChangeTag::Delete{"left"}else{"right"},
            "word":change.value(),"index":change.old_index().or(change.new_index())}));
    }
    let routes=chain::run(db,&[left.clone(),right.clone()])?;
    Ok(json!({"left":comparison_side(db,left)?,"right":comparison_side(db,right)?,
        "changes":changes,"identical":a==b,"routes":routes,
        "warning":"Compares the provider's Arabic matn split. Check the complete wording and scope before applying a judgment."}))
}
