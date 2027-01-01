//! Provider judgments belong to a report, never to a search hit or a whole collection.
use crate::{cli::Numbering, query};
use anyhow::{Context, Result, ensure};
use rusqlite::Connection;
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize)]
pub struct Summary<'a> {
    pub state: &'static str,
    pub graders: usize,
    pub by_label: BTreeMap<&'a str, Vec<&'a str>>,
}

pub fn summarize(grades: &[Value]) -> Result<Summary<'_>> {
    let mut by_label = BTreeMap::<_, Vec<_>>::new();
    let mut graders = BTreeSet::new();
    for entry in grades {
        let name = entry["name"].as_str().filter(|s| !s.trim().is_empty())
            .context("Grade has no named grader")?;
        let label = entry["grade"].as_str().filter(|s| !s.trim().is_empty())
            .with_context(|| format!("Missing grade label for {name}"))?;
        let names = by_label.entry(label).or_default();
        if !names.contains(&name) {
            names.push(name);
        }
        graders.insert(name);
    }

    // Different labels can describe different aspects of a chain or its wording.
    // Preserve them verbatim rather than manufacturing a vote on authenticity.
    let state = match by_label.len() {
        0 => "no_grade_recorded",
        1 if graders.len() == 1 => "one_grader",
        1 => "same_label",
        _ => "different_labels",
    };
    Ok(Summary { state, graders: graders.len(), by_label })
}

pub fn compare(
    db: &Connection,
    book: &str,
    number: &str,
    others: &[String],
    scheme: Numbering,
) -> Result<Value> {
    let mut requests = vec![(book, number)];
    for other in others {
        let pair = other.split_once(':')
            .with_context(|| format!("Invalid --compare {other:?}. Expected BOOK:NUMBER, e.g. nasai:29"))?;
        requests.push(pair);
    }
    let mut output = Vec::new();
    let mut seen = BTreeSet::new();
    for (book, number) in requests {
        let rows = if scheme==Numbering::Source && matches!(book,"muslim"|"bukhari") {
            vec![crate::research::source_grades(db,book,number)?]
        } else {
            query::reports(db, book, number, scheme)?
        };
        ensure!(!rows.is_empty(),
            "No {book} {number} in {scheme:?} numbering. Check the edition and qref status");
        for mut row in rows {
            let seq = query::cite(&row);
            if !seen.insert((book, seq.to_owned())) {
                continue;
            }
            let raw = row["grades"].as_array().context("Missing grades array")?;
            let summary = summarize(raw).with_context(|| format!("{seq}"))?;
            row["grading"] = serde_json::to_value(summary)?;
            if let Some(linked)=row["linked_assessments"].as_array() {
                let count=linked.len();
                row["grading"]["linked_count"]=json!(count);
                row["grading"]["scope"]=json!("Named grades for this edition only. Linked evidence has its own scope.");
                if count>0 && row["grades"].as_array().is_some_and(|a|a.is_empty()) {
                    row["grading"]["state"]=json!("linked_evidence_only");
                }
            }
            let record = row.as_object_mut().context("Invalid report")?;
            record.remove("ar");
            record.remove("en");
            output.push(row);
        }
    }
    let source=if scheme==Numbering::Source {"open-hadith-data 0.13.0".to_owned()}
        else {query::credits(output.iter().filter_map(|r|r["book"].as_str()))};
    Ok(json!({
        "source": source,
        "numbering": format!("{scheme:?}"),
        "results": output,
        "scope": "Per record. Different labels alone do not establish disagreement."
    }))
}

#[derive(Default, Serialize)]
struct Coverage {
    records: usize,
    graded: usize,
    multiple_graders: usize,
    different_labels: usize,
    judgments: usize,
    without_grade: usize,
}

impl Coverage {
    fn add(&mut self, summary: &Summary, judgments: usize) {
        self.records += 1;
        self.graded += usize::from(judgments > 0);
        self.without_grade += usize::from(judgments == 0);
        self.multiple_graders += usize::from(summary.graders > 1);
        self.different_labels += usize::from(summary.by_label.len() > 1);
        self.judgments += judgments;
    }
}

// Read existing libraries directly. Only the explicit status --grades scan pays this cost.
pub fn coverage(db: &Connection) -> Result<Value> {
    let mut stmt = db.prepare(
        "SELECT book, seq, json_extract(data, '$.grades') FROM entry WHERE book != 'quran'"
    )?;
    let mut books = BTreeMap::<String, Coverage>::new();
    let mut totals = Coverage::default();
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        let book: String = row.get(0)?;
        let seq: String = row.get(1)?;
        let grades: Vec<Value> = serde_json::from_str(row.get_ref(2)?.as_str()?)?;
        let summary = summarize(&grades).with_context(|| format!("{book} sequence {seq}"))?;
        books.entry(book).or_default().add(&summary, grades.len());
        totals.add(&summary, grades.len());
    }
    ensure!(!books.is_empty(), "No hadith library. Run qref fetch hadith --help");
    let mut report=json!({"source":query::credits(books.keys().map(String::as_str)), "books":books, "total":totals});
    if crate::research::available(db)? {
        let mut stmt=db.prepare("SELECT book, COUNT(DISTINCT r.id),count(*),
            sum(json_extract(g.value,'$.part')=1),sum(json_extract(g.value,'$.scope')='matn')
            FROM report r, json_each(r.body,'$.gradings') g
            WHERE book IN ('muslim','bukhari') GROUP BY book")?;
        let mut rows=stmt.query([])?;
        while let Some(row)=rows.next()? {
            report["research"][row.get::<_,String>(0)?]=json!({
                "records":row.get::<_,i64>(1)?,"assessments":row.get::<_,i64>(2)?,
                "excerpt":row.get::<_,i64>(3)?,"wording":row.get::<_,i64>(4)?,
                "source":"open-hadith-data 0.13.0, al-Albani selections. Separate edition counts, overlapping base reports."});
        }
    }
    Ok(report)
}
