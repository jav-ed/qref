use serde_json::Value;
use std::fmt::Write;

fn field<'a>(v:&'a Value,k:&str)->&'a str{
    v[k].as_str().filter(|s|!s.trim().is_empty()).unwrap_or("[unavailable]")
}

pub fn text(v:&Value)->String{
    let mut out=String::new();
    if let Some(rows)=v["results"].as_array(){
        writeln!(out,"{}",field(v,"source")).unwrap();
        if let Some(credits)=v["translations"].as_array(){
            for c in credits{writeln!(out,"{}",c.as_str().unwrap()).unwrap();}
        }
        if rows.is_empty(){out.push_str("No results in the selected sources.")}
        for r in rows{
            if r["book"].is_string(){
                writeln!(out,"\n{} {}  ·  sequence {}  ·  {}",
                    field(r,"book"),field(r,"number"),field(r,"sequence"),r["reference"]).unwrap();
                writeln!(out,"Grades: {}",r["grades"]).unwrap();
            }else{
                writeln!(out,"\n{}",field(r,"reference")).unwrap();
            }
            for k in ["ar","en","de"] {
                if r.get(k).is_some(){writeln!(out,"{k}  {}",field(r,k)).unwrap();}
            }
        }
    }else if let Some(rows)=v["checks"].as_array(){
        for r in rows{
            writeln!(out,"{}  {}  {}  {}",field(r,"input"),field(r,"reference"),field(r,"status"),r["detail"].as_str().unwrap_or("")).unwrap();
        }
        writeln!(out,"{} quotations, {} checks, {} issues. {}",v["quotes"],rows.len(),v["issues"],field(v,"source")).unwrap();
        writeln!(out,"{}",v["counts"]).unwrap();
    }else if let Some(coverage)=v["coverage"].as_object(){
        writeln!(out,"Library  {}",field(v,"library")).unwrap();
        for group in ["Quran","Hadith"] {
            if let Some(info)=v["sources"].get(group){
                writeln!(out,"{group}  {}  {}",field(info,"method"),field(info,"installed_at")).unwrap();
            }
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
    }else{return serde_json::to_string_pretty(v).unwrap()}
    out.trim_end().to_owned()
}
