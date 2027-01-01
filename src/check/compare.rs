use regex::Regex;
use similar::{ChangeTag, TextDiff};
use std::sync::LazyLock;
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

static WORD:LazyLock<Regex>=LazyLock::new(||Regex::new(r"[\p{L}\p{M}\p{N}]+").unwrap());

struct Token {
    start:usize,
    end:usize,
    key:String,
}

fn bare(s:&str)->String{
    s.nfc().filter(|&c|!is_combining_mark(c)&&c!='ـ').collect()
}

fn tokens(s:&str)->Vec<Token>{
    let mut out=vec![];
    for m in WORD.find_iter(s) {
        let v=bare(m.as_str());
        // Expanding a ligature only helps alignment. The result still flags the difference.
        let key=if v=="ﷺ" {"صلى الله عليه وسلم"} else {&v};
        for k in key.split_whitespace(){
            out.push(Token{start:m.start(),end:m.end(),key:k.to_owned()});
        }
    }
    out
}

pub struct Comparison {
    pub rank:(usize,usize),
    pub status:&'static str,
    pub original:String,
    pub changes:Vec<&'static str>,
}

fn word(c:char)->bool{c.is_alphanumeric()||is_combining_mark(c)}
fn exact(text:&str,quote:&str)->bool{
    text.match_indices(quote).any(|(i,_)|{
        !(text[..i].chars().next_back().is_some_and(word) && quote.starts_with(word)
        || text[i+quote.len()..].starts_with(word) && quote.ends_with(word))
    })
}

// Semi-global edit distance. Prefix and suffix of a narration can lie outside an
// excerpt. Interior missing words cost a full edit. Retain the original byte span.
fn nearest<'a>(s:&'a str,q:&[Token])->(usize,&'a str){
    let t=tokens(s);
    if t.is_empty() || q.is_empty(){return (usize::MAX,s)}
    let mut prev:Vec<_>=(0..=t.len()).map(|i|(0usize,i)).collect();
    for (i,w) in q.iter().enumerate(){
        let mut row=vec![(i+1,0)];
        for (j,v) in t.iter().enumerate(){
            let change=(prev[j].0+usize::from(w.key!=v.key),prev[j].1);
            let extra=(prev[j+1].0+1,prev[j+1].1);
            let missing=(row[j].0+1,row[j].1);
            row.push(change.min(extra).min(missing));
        }
        prev=row;
    }
    let (end,&(cost,start))=prev.iter().enumerate().skip(1)
        .min_by_key(|(i,(cost,start))| {
            // At equal edit cost, prefer an ending with the same word stem over
            // dropping the last word. This only ranks spans, never changes a verdict.
            let shared = t[i-1].key.chars().rev().zip(q.last().unwrap().key.chars().rev())
                .take_while(|(a,b)|a==b).count();
            (*cost, std::cmp::Reverse(shared), (i-start).abs_diff(q.len()))
        }).unwrap();
    if start>=end || cost>=q.len(){return (cost,s)}
    (cost,&s[t[start].start..t[end-1].end])
}

pub fn compare(text:&str,quote:&str)->Comparison{
    for (level,src,asked) in [(0,text.to_owned(),quote.to_owned()),(1,text.nfc().collect(),quote.nfc().collect())]{
        let full=src==asked;
        if full||exact(&src,&asked){
            let status=match (level,full){
                (0,true)=>"exact",(0,false)=>"exact_excerpt",(1,true)=>"unicode_equivalent",_=>"unicode_equivalent_excerpt"
            };
            return Comparison{rank:(level,usize::from(!full)),status,
                original:if level==0{asked}else{nearest(text,&tokens(quote)).1.to_owned()},
                changes:if level==0{vec![]}else{vec!["unicode_normalization"]}};
        }
    }
    let (cost,original)=nearest(text,&tokens(quote));
    let mut changes=vec![];
    if cost!=0 {changes.push("wording");}
    if original.contains('ﷺ')!=quote.contains('ﷺ'){changes.push("honorific");}
    let expanded=|s:&str|s.replace('ﷺ',"صلى الله عليه وسلم").nfc().collect::<String>();
    let (a,b)=(expanded(original),expanded(quote));
    let marks=|s:&str|s.chars().filter(|&c|is_combining_mark(c)).collect::<String>();
    let separators=|s:&str|s.chars().filter(|&c|!word(c)).collect::<String>();
    if marks(&a)!=marks(&b){changes.push("marks");}
    if separators(&a)!=separators(&b){changes.push("punctuation_or_spacing");}
    if a.contains('ـ')!=b.contains('ـ'){changes.push("tatweel");}
    if changes.is_empty(){changes.push("orthography");}
    Comparison{rank:(if cost==0{2}else{3},cost),status:if cost==0{"normalized_difference"}else{"mismatch"},
        original:original.to_owned(),changes}
}

pub fn diff(original:&str,quote:&str)->String {
    let a:String=original.nfc().collect();
    let b:String=quote.nfc().collect();
    let mut out=String::new();
    for change in TextDiff::from_chars(&a,&b).iter_all_changes(){
        match change.tag(){
            ChangeTag::Equal=>out.push_str(change.value()),
            ChangeTag::Delete=>out.push_str(&format!("[-{}]",change.value())),
            ChangeTag::Insert=>out.push_str(&format!("[+{}]",change.value())),
        }
    }
    out
}
