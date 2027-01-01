//! Only the two reviewed collections are extracted from the upstream release.
use super::index::insert;
use anyhow::{Context, Result, ensure};
use flate2::read::GzDecoder;
use rusqlite::Transaction;
use serde_json::{Value, json};
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read};
use std::path::Path;

pub const ARCHIVE: &str = "open-hadith-data-0.13.0.zip";
pub const URL: &str = "https://github.com/samt-qa/open-hadith-data/releases/download/v0.13.0/open-hadith-data-0.13.0.zip";
pub const CREDIT: &str = "samt-qa/open-hadith-data 0.13.0 (CC BY 4.0, https://github.com/samt-qa/open-hadith-data)";
const FILES: [&str; 4] = [
    "jsonl/ahmad.jsonl.gz", "jsonl/darimi.jsonl.gz", "manifest.json", "LICENSE-DATA.md"
];

pub fn contains(book: &str) -> bool {
    matches!(book, "ahmad" | "darimi")
}

pub fn preserve(old: &Path, dest: &Path) -> Result<()> {
    for name in FILES {
        let file = Path::new(name).file_name().unwrap();
        fs::hard_link(old.join(file), dest.join(file))
            .with_context(|| format!("Preserving {name}"))?;
    }
    Ok(())
}

pub fn unpack(archive: &Path, dest: &Path) -> Result<()> {
    let mut zip = zip::ZipArchive::new(File::open(archive)?)?;
    for name in FILES {
        let mut member = zip.by_name(&format!("open-hadith-data-0.13.0/{name}"))?;
        let path = dest.join(Path::new(name).file_name().unwrap());
        let mut output = File::create_new(&path)?;
        let limit = 32 * 1024 * 1024;
        let size = std::io::copy(&mut Read::by_ref(&mut member).take(limit + 1), &mut output)?;
        ensure!(size > 0 && size <= limit && size == member.size(), "Invalid length for {name}");
        let mut perms = output.metadata()?.permissions();
        perms.set_readonly(true);
        output.set_permissions(perms)?;
    }
    Ok(())
}

fn attribution(id: &str) -> Result<&'static str> {
    Ok(match id {
        "arnaout" => "Shuayb al-Arnaut and colleagues",
        "husayn_asad" => "Husayn Salim Asad",
        "albani" => "Al-Albani",
        "suyuti" => "Al-Suyuti",
        "haythami" => "Al-Haythami",
        "iraqi" => "Al-Iraqi",
        "ibnhajar" => "Ibn Hajar al-Asqalani",
        "nawawi" => "Al-Nawawi",
        _ => anyhow::bail!("Unknown grading attribution {id:?} in open-hadith-data 0.13.0"),
    })
}

fn record(db: &Transaction, book: &str, row: Value, edition: &Value) -> Result<bool> {
    let id = row["id"].as_str().context("Missing source ID")?;
    let key = id.strip_prefix(&format!("{book}:")).context("Wrong source ID prefix")?;
    ensure!(!key.is_empty() && row["collection"] == book && &row["edition"] == edition,
        "Expected {book} edition {edition} at {id}");
    let number = match &row["number"] {
        Value::Number(n) => Some(n.to_string()),
        Value::Null => None,
        n => anyhow::bail!("{id}: invalid printed number {n}"),
    };
    let text = match &row["text_vowelled"] {
        Value::String(t) if !t.trim().is_empty() => t.as_str(),
        Value::Null if row["text"] == "" => "",
        _ => anyhow::bail!("{id}: missing or malformed vocalization"),
    };
    let mut grades = vec![];
    let mut notes = vec![];
    let assessments = match row.get("gradings") {
        None => &[][..],
        Some(v) => v.as_array().context("Invalid gradings list")?.as_slice(),
    };
    for g in assessments {
        let by = g["by"].as_str().context("Missing grading attribution")?;
        let label = g["text"].as_str().filter(|s| !s.trim().is_empty()).context("Blank grading text")?;
        if by == "unattributed" {
            notes.push(g);
        } else {
            // Keep the entire provider object. It can qualify the scope, identify
            // a chain, flag a truncated quotation or cite a different work.
            grades.push(json!({"name":attribution(by)?, "grade":label, "evidence":g}));
        }
    }
    let data = json!({
        "book": book, "source_id": id, "number":number, "sequence":null,
        "source": CREDIT, "edition":edition, "reference":row["numbers"], "location":row["loc"],
        "ar":text, "en":null, "grades":grades, "unattributed":notes
    });
    insert(db, book, key, number.as_deref(), data)?;
    Ok(text.is_empty())
}

pub fn index(dir: &Path, db: &Transaction, stats: &mut Value) -> Result<()> {
    let manifest: Value = serde_json::from_slice(&fs::read(dir.join("manifest.json"))?)?;
    ensure!(manifest["version"] == "0.13.0" && manifest["name"] == "open-hadith-data",
        "Expected open-hadith-data release 0.13.0");
    for (book, count, missing, shamela) in [("ahmad", 27817, 11, 25794), ("darimi", 3545, 0, 21795)] {
        let edition = &manifest["editions"][book];
        ensure!(edition["shamela_id"] == shamela && manifest["counts"][book] == count,
            "Unexpected {book} edition or count in manifest");
        let file = File::open(dir.join(format!("{book}.jsonl.gz")))?;
        let input = BufReader::new(GzDecoder::new(file).take(512 * 1024 * 1024));
        let (mut records, mut gaps, mut excluded) = (0, 0, 0);
        for line in input.lines() {
            records += 1;
            let row: Value = serde_json::from_str(&line?).with_context(|| format!("{book} line {records}"))?;
            // The release adds 27 Ahmad records from a separate, unnamed external
            // database. Keep them out of the named printed edition.
            if book == "ahmad" && row["edition"]["shamela_id"].is_null()
                && row["edition"]["name"] == "قاعدة بيانات خارجية قدّمها المالك" {
                excluded += 1;
                continue;
            }
            gaps += i32::from(record(db, book, row, edition)
                .with_context(|| format!("{book} line {records}"))?);
        }
        ensure!(records == count && gaps == missing,
            "{book}: expected {count} records and {missing} gaps, got {records} and {gaps}");
        ensure!(excluded == if book == "ahmad" {27} else {0},
            "{book}: unexpected exclusions ({excluded}). Recheck provenance");
        stats[book] = json!({"records":records-excluded, "excluded_external":excluded,
            "missing_ar":gaps, "missing_en":records-excluded,
            "languages":["ar"], "edition":edition, "source":CREDIT});
    }
    Ok(())
}
