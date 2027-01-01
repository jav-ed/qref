pub mod index;
mod research;
pub mod extra;

use crate::cli::{Fetch,Group};
use anyhow::{Context,Result,ensure};
use rusqlite::{Connection,OpenFlags};
use serde_json::{Value,json};
use std::{fs,io::Write,path::{Path,PathBuf},time::Duration};

const TANZIL:&str="https://tanzil.net/pub/download/index.php";
const API:&str="https://cdn.jsdelivr.net/gh/fawazahmed0/hadith-api@1/editions";

fn files(group:&str)->Vec<(String,String)> {
    if group=="Extended" {return vec![(extra::ARCHIVE.into(),extra::URL.into())]}
    if group=="Quran" {
        return vec![
            ("quran-simple.txt".into(),format!("{TANZIL}?quranType=simple&outType=txt-2&marks=true&sajdah=true&tatweel=true&agree=true")),
            ("quran-uthmani.xml".into(),format!("{TANZIL}?quranType=uthmani&outType=xml&marks=true&sajdah=true&tatweel=true&agree=true")),
            ("en.sahih.txt".into(),"https://tanzil.net/trans/en.sahih".into()),
            ("de.bubenheim.txt".into(),"https://tanzil.net/trans/de.bubenheim".into()),
        ];
    }
    index::BOOKS.iter().flat_map(|(book,_,_)|["ara","eng"].map(|lang|
        (format!("{lang}-{book}.json"),format!("{API}/{lang}-{book}.min.json")))).collect()
}

pub fn active(home:&Path)->Result<Option<PathBuf>> {
    let path=home.join("CURRENT");
    if !path.try_exists()? {return Ok(None)}
    let name=fs::read_to_string(path)?;
    ensure!(name.starts_with("library-") && name.chars().all(|c|c.is_ascii_alphanumeric()||c=='-'),
        "Invalid CURRENT library name in {}",home.display());
    let dir=home.join(name);
    ensure!(dir.is_dir(),"Missing active library {}",dir.display());
    Ok(Some(dir))
}
pub fn database(dir:&Path)->Result<Connection>{
    let db=Connection::open_with_flags(dir.join("qref.sqlite"),OpenFlags::SQLITE_OPEN_READ_ONLY)
        .context("Cannot open the local index. Run qref fetch all --rebuild")?;
    let version:i64=db.query_row("PRAGMA user_version",[],|r|r.get(0))?;
    ensure!(version==1,"Unknown index version {version}. Run qref fetch all --rebuild");
    Ok(db)
}

pub fn manifest(dir:&Path)->Result<Value>{
    let path=dir.join("manifest.json");
    let data:Value=serde_json::from_slice(&fs::read(&path).with_context(||path.display().to_string())?)?;
    ensure!(data["sources"].is_object()&&data["coverage"].is_object(),"Invalid {}",path.display());
    Ok(data)
}

fn acquire(url:&str,out:&Path)->Result<()> {
    let agent:ureq::Agent=ureq::Agent::config_builder()
        .https_only(true).timeout_global(Some(Duration::from_secs(300))).build().into();
    let mut response=agent.get(url).call().with_context(||format!("Download failed: {url}"))?;
    let max = if url == extra::URL { 400 } else { 32 } * 1024 * 1024;
    let mut reader = response.body_mut().with_config().limit(max).reader();
    std::io::copy(&mut reader, &mut fs::File::create_new(out)?)?;
    Ok(())
}

pub fn fetch(home:&Path,args:Fetch)->Result<Value>{
    let network=args.from.is_none()&&!args.rebuild;
    let quran=matches!(args.group,Group::Quran|Group::All);
    let hadith=matches!(args.group,Group::Hadith|Group::All);
    let add_research=args.group==Group::Research;
    ensure!(!args.with_cards||add_research,"--with-cards applies to fetch research only");
    ensure!(!add_research||!network,"Research requires local files. Run qref fetch research --from DIR [--with-cards]");
    let groups=[("Quran",quran),("Hadith",hadith),("Extended",args.group==Group::Extended)];
    let mut list=vec![];
    for (name,selected) in groups{
        if selected {
            for (file,url) in files(name) {
                if let Some(from)=&args.from {
                    ensure!(from.join(&file).is_file(),"Missing input {}. --from expects a flat folder of provider files",from.join(&file).display());
                }
                list.push(json!({"file":file,"provider":url}));
            }
        }
    }
    let old=active(home)?;
    if args.rebuild {
        ensure!(args.group==Group::All && old.is_some(),"Rebuild requires an installed library and 'fetch all --rebuild'");
    }
    let previous=old.as_deref().map(manifest).transpose()?;
    if add_research {
        let from=args.from.as_ref().context("Expected research source directory")?;
        let base=previous.as_ref().context("Install hadith and extended before adding research")?;
        ensure!(base["sources"]["Extended"].is_object() && base["sources"]["Hadith"].is_object(),
            "Run qref fetch hadith and qref fetch extended before adding research");
        for (file,url) in research::inputs(args.with_cards) {
            ensure!(from.join(file).is_file(),"Expected {} from {url}",from.join(file).display());
            list.push(json!({"file":file,"provider":url}));
        }
    }
    if args.dry_run {
        return Ok(json!({"home":home,"dry_run":true,"network_on_apply":network,"from":args.from,
            "rebuild":args.rebuild,"previous":old,"inputs":list,"note":"Activates a new library after content validation. No downloads or changes in preview."}));
    }
    ensure!(!network||!quran||args.accept_tanzil,
        "Read https://tanzil.net/download/ and https://tanzil.net/trans/ first. If you agree, pass --accept-tanzil. For local files use --from DIR.");
    fs::create_dir_all(home)?;
    let lock=fs::File::options().write(true).create(true).truncate(false).open(home.join("install.lock"))?;
    lock.try_lock().context("Cannot lock library for installation. Is another fetch running?")?;
    ensure!(active(home)?==old,"Active library changed. Retry fetch");
    let stage=tempfile::Builder::new().prefix("library-").tempdir_in(home)?;
    let dir=stage.path();
    let now=chrono::Utc::now().to_rfc3339();
    let mut sources=json!({});
    for (name,selected) in groups {
        let replace=selected && !args.rebuild;
        let installed=previous.as_ref().is_some_and(|p|p["sources"][name].is_object());
        if !replace && !installed {continue}
        let dest=dir.join("Sources").join(name);
        fs::create_dir_all(&dest)?;
        if name == "Extended" {
            if replace {
                let archive = match &args.from {
                    Some(from) => from.join(extra::ARCHIVE),
                    None => {
                        eprintln!("Downloading {} …", extra::ARCHIVE);
                        let path = dir.join(extra::ARCHIVE);
                        acquire(extra::URL, &path)?;
                        path
                    }
                };
                extra::unpack(&archive, &dest)?;
                if network {fs::remove_file(archive)?;}
                sources[name]=json!({"installed_at":now,"method":if network{"download"}else{"import"},
                    "archive":extra::URL,"source":extra::CREDIT});
            } else {
                let old_dir = old.as_ref().context("Missing previous extended library")?;
                extra::preserve(&old_dir.join("Sources/Extended"), &dest)?;
                sources[name]=previous.as_ref().unwrap()["sources"][name].clone();
            }
            continue;
        }
        let mut origins=json!({});
        for (file,url) in files(name) {
            let out=dest.join(&file);
            if !replace {
                let src=old.as_ref().context("No library to preserve")?.join("Sources").join(name).join(&file);
                fs::hard_link(&src,&out).with_context(||format!("Preserving {}",src.display()))?;
            } else {
                if let Some(from)=&args.from {
                    fs::copy(from.join(&file),&out).with_context(||format!("Importing {file}"))?;
                } else {
                    eprintln!("Downloading {file} …");
                    acquire(&url,&out)?;
                }
                let mut perms=fs::metadata(&out)?.permissions();
                perms.set_readonly(true);
                fs::set_permissions(&out,perms)?;
                origins[file]=Value::String(url);
            }
        }
        sources[name]=if replace {
            json!({"installed_at":now,"method":if network{"download"}else{"import"},"files":origins})
        } else { previous.as_ref().unwrap()["sources"][name].clone() };
    }
    let dest=dir.join("Sources/Research");
    if add_research {
        fs::create_dir_all(&dest)?;
        research::stage(args.from.as_ref().unwrap(), &dest,args.with_cards,false)?;
        sources["Research"]=json!({"installed_at":now,"method":"import","supplement":args.with_cards,"source":extra::CREDIT});
    } else if let Some(prior)=previous.as_ref().and_then(|v|v["sources"].get("Research")) {
        fs::create_dir_all(&dest)?;
        let from=old.as_ref().unwrap().join("Sources/Research");
        research::stage(&from,&dest,prior["supplement"].as_bool().context("Missing supplement flag")?,true)?;
        sources["Research"]=prior.clone();
    }
    let has_quran=sources["Quran"].is_object();
    let has_hadith=sources["Hadith"].is_object();
    let extended=sources["Extended"].is_object();
    ensure!(has_quran||has_hadith||extended,"No installed sources to index");
    let coverage=index::build(dir,has_quran,has_hadith,extended)?;
    let info=json!({"library":dir,"built_at":now,"sources":sources,"coverage":coverage});
    fs::write(dir.join("manifest.json"),serde_json::to_vec_pretty(&info)?)?;
    if has_quran {
        let text=fs::read_to_string(dir.join("Sources/Quran/quran-simple.txt"))?;
        let pos=text.find("# PLEASE DO NOT REMOVE").context("Missing Tanzil copyright block")?;
        fs::write(dir.join("Tanzil-notice.txt"),&text[pos..])?;
    }
    // Readers resolve CURRENT once. Keep prior generations usable for rollback.
    let mut next=tempfile::NamedTempFile::new_in(home)?;
    next.write_all(dir.file_name().unwrap().as_encoded_bytes())?;
    next.as_file().sync_all()?;
    let _installed = stage.keep();
    next.persist(home.join("CURRENT"))?;
    Ok(info)
}
