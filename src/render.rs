use serde_json::Value;
use anyhow::{Context, Result};
use std::fmt::Write;

fn field<'a>(v:&'a Value,k:&str)->&'a str{
    v[k].as_str().filter(|s|!s.trim().is_empty()).unwrap_or("[unavailable]")
}

pub fn text(v:&Value)->Result<String>{
    let mut out=String::new();
    if let Some(rows)=v["results"].as_array(){
        if !rows.is_empty(){writeln!(out,"{}",field(v,"source"))?;}
        if let Some(credits)=v["translations"].as_array(){
            for c in credits{writeln!(out,"{}",c.as_str().unwrap()).unwrap();}
        }
        if rows.is_empty(){out.push_str("No results in the selected sources.")}
        for r in rows{
            if r["book"].is_string(){
                writeln!(out,"\n{}",crate::query::cite(r))?;
                if let Some(edition) = r["edition"]["name"].as_str() {
                    writeln!(out,"{edition} · printed number {}",field(r,"number"))?;
                }
                let grades = r["grades"].as_array().context("Missing grades array")?;
                let summary = crate::grades::summarize(grades)?;
                if summary.graders == 0 {
                    writeln!(out, "No individual grade recorded in this dataset.")?;
                } else if r["source_id"].is_string() {
                    for g in grades {
                        let evidence = &g["evidence"];
                        writeln!(out, "  {}  {}", field(g,"name"), field(g,"grade"))?;
                        if let Some(reference) = evidence["ref"].as_str() {writeln!(out,"    {reference}")?;}
                        for key in ["truncated","qualified"] {
                            if evidence[key] == true {writeln!(out, "    [{key}]")?;}
                        }
                    }
                } else {
                    for (label, names) in summary.by_label {
                        writeln!(out, "  {label:<26} {}", names.join(", "))?;
                    }
                }
            }else{
                writeln!(out,"\n{}",field(r,"reference")).unwrap();
            }
            if let Some(notes) = r["unattributed"].as_array() {
                if !notes.is_empty(){writeln!(out, "{} unattributed notes excluded from grades. See --json.",notes.len())?;}
            }
            for k in ["ar","en","de"] {
                if r.get(k).is_some(){writeln!(out,"{k}  {}",field(r,k)).unwrap();}
            }
        }
        if let Some(scope) = v["scope"].as_str() {
            writeln!(out, "\n{scope}")?;
        }
    } else if let Some(books) = v["books"].as_object() {
        writeln!(out, "{}", field(v, "source"))?;
        writeln!(out, "{:<11} {:>7} {:>7} {:>7} {:>9} {:>9} {:>9}",
            "Collection", "Records", "Graded", "No data", "Multiple", "Different", "Grades")?;
        for (book, counts) in books.iter().map(|(k, v)| (k.as_str(), v))
            .chain(std::iter::once(("Total", &v["total"]))) {
            write!(out, "{book:<11}")?;
            for key in ["records", "graded", "without_grade", "multiple_graders", "different_labels", "judgments"] {
                let width = if matches!(key, "records" | "graded" | "without_grade") { 7 } else { 9 };
                write!(out, " {:>width$}", counts[key].to_string())?;
            }
            out.push('\n');
        }
        writeln!(out, "Multiple counts records with several graders. Different counts records with several distinct labels.")?;
        writeln!(out, "No data means no individual grade in this dataset.")?;
    }else if let Some(rows)=v["checks"].as_array(){
        for r in rows{
            writeln!(out,"{}  {}  {}  {}",field(r,"input"),field(r,"reference"),field(r,"status"),r["detail"].as_str().unwrap_or("")).unwrap();
        }
        writeln!(out,"{} quotations, {} checks, {} issues. {}",v["quotes"],rows.len(),v["issues"],field(v,"source")).unwrap();
        writeln!(out,"{}",v["counts"]).unwrap();
    }else if let Some(coverage)=v["coverage"].as_object(){
        writeln!(out,"Library  {}",field(v,"library")).unwrap();
        for group in ["Quran","Hadith","Extended"] {
            if let Some(info)=v["sources"].get(group){
                writeln!(out,"{group}  {}  {}",field(info,"method"),field(info,"installed_at")).unwrap();
            }
        }
        if let Some(provider)=v["sources"]["Extended"]["source"].as_str() {
            writeln!(out,"{provider}")?;
            writeln!(out,"Ahmad and Darimi are Arabic only. Excluded {} Ahmad records from an unnamed edition.",
                v["coverage"]["hadith"]["ahmad"]["excluded_external"])?;
        }
        if let Some(q)=coverage.get("quran"){
            writeln!(out,"{} ayat  {}  {}  {}",q["records"],q["editions"],q["translations"],field(q,"source")).unwrap();
        }
        if let Some(books)=coverage.get("hadith"){
            writeln!(out,"\n{:<14}{:>10}{:>12}{:>12}","Collection","Records","Missing ar","Missing en").unwrap();
            for (book,b) in books.as_object().unwrap(){
                writeln!(out,"{book:<14}{:>10}{:>12}{:>12}",b["records"].to_string(),b["missing_ar"].to_string(),b["missing_en"].to_string()).unwrap();
            }
        }
    }else{return Ok(serde_json::to_string_pretty(v)?)}
    Ok(out.trim_end().to_owned())
}
