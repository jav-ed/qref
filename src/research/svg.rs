use super::{Value,Result,label};
use anyhow::Context;
use std::fmt::Write;

fn escape(text:&str)->String{
    text.replace('&',"&amp;").replace('<',"&lt;").replace('>',"&gt;")
}

/// Display order is explicit. Do not draw a verified transmission edge just
/// because two names occur next to one another in a provider's list.
pub fn diagram(v:&Value)->Result<String>{
    let routes=v["routes"].as_array().context("chain needs a list of routes")?;
    let width=(routes.len()*435+52).max(900);
    let count=routes.iter().filter_map(|r|r["mentions"].as_array().map(Vec::len)).max().unwrap_or(0);
    let height=225+count.max(1)*94;
    let mut out=format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}">
<title>qref · Ordered narrator mentions</title>
<rect width="100%" height="100%" fill="#faf8ef"/>
<g font-family="DejaVu Sans,sans-serif" fill="#14322f">
<text x="30" y="46" font-weight="bold" font-size="24">qref / Transmission routes</text>
<text x="30" y="75" font-size="14">Green marks shared identities. Order alone cannot establish direct transmission.</text>"##);
    for (column,r) in routes.iter().enumerate(){
        let x=30+column*435;
        let h=&r["report"];
        writeln!(out,r#"<text x="{x}" y="119" font-size="17" font-weight="bold">{} · {}</text>"#,
            escape(&label(&h["citation"])),escape(&label(&h["id"])))?;
        let nodes=r["mentions"].as_array().context("Missing route tags")?;
        if nodes.is_empty(){
            writeln!(out,r#"<text x="{x}" y="163">No tags available</text>"#)?;
        }
        for (i,node) in nodes.iter().enumerate(){
            let y=138+i*94;
            let shared=v["shared"].get(label(&node["identity"])).is_some();
            let color=if shared {"#c8eadb"}else{"#e6e9e2"};
            let highlight=if node["preceding_pair"]["chronology_conflict"]==true {" · Check dates"}else{""};
            let name=label(&node["tag"]["name"]);
            let short:String=name.chars().take(32).collect();
            writeln!(out,r#"<g transform="translate({x} {y})">
<title>{}</title><rect width="410" height="82" rx="8" fill="{color}"/>
<text x="12" y="19" font-size="12">Segment {} · {}{highlight}</text>
<text x="394" y="47" direction="rtl" text-anchor="start" font-size="17">{}</text>
<text x="12" y="70" font-size="12">{} · {}</text></g>"#,
                escape(&name),node["branch"],escape(&label(&node["transition"])),escape(&short),
                escape(&label(&node["key"])),escape(&label(&node["identity"])))?;
        }
    }
    writeln!(out,r#"<text x="30" y="{}" font-size="13">open-hadith-data 0.13.0 · See qref chain for Arabic context and review flags.</text></g></svg>"#,height-32)?;
    Ok(out)
}
