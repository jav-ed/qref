mod cli;
mod elapsed_notice;
mod install;
mod query;
mod research;
mod sources;
mod grades;
mod check;
mod render;

use anyhow::{Context,Result,ensure};
use clap::{CommandFactory, Parser};
use cli::{Cli,Command};
use serde_json::{Value,json};
use std::{io::{self,Write},path::PathBuf,process::ExitCode};

fn run(args:Cli)->Result<(Value,bool)>{
    let _notice=elapsed_notice::ElapsedNotice::start("qref")?;
    let home=match args.home {
        Some(p)=>p,
        None=>PathBuf::from(std::env::var_os("HOME").context("Set HOME, --home or QREF_HOME")?).join(".local/share/qref")
    };
    if let Command::Fetch(opts)=args.command{
        return Ok((install::fetch(&home,opts).context("Fetch failed. Existing library remains active")?,false))
    }
    if let Command::Sources{id} = &args.command {
        let info=install::active(&home)?.as_deref().map(install::manifest).transpose()?;
        return Ok((sources::list(info.as_ref(),id.as_deref())?,false))
    }
    let Some(dir)=install::active(&home)? else {
        if matches!(args.command,Command::Status { grades: false }) {
            return Ok((json!({"home":home,"installed":false,"next":"Run qref fetch --help"}),false))
        }
        anyhow::bail!("No library in {}. Run qref fetch --help",home.display())
    };
    let info=install::manifest(&dir)?;
    let db=install::database(&dir)?;
    let data=match args.command {
        Command::Status { grades: false } => info,
        Command::Status { grades: true } => grades::coverage(&db)?,
        Command::Grades { book, number, compare, numbering } => {
            ensure!(info["coverage"]["hadith"].is_object(), "No hadith library. Run qref fetch hadith --help");
            grades::compare(&db, &book, &number, &compare, numbering)?
        }
        Command::Get(cmd)=>query::get(&db,cmd)?,
        Command::Search(s)=>{
            let which=if s.corpus==cli::Corpus::Quran {"quran"}else{"hadith"};
            ensure!(info["coverage"][which].is_object(),"Missing {which} sources. Run qref fetch {which} --help");
            query::search(&db,s)?
        }
        Command::Check{path,edition,full}=>{
            let report=check::file(&db,&path,edition,full)?;
            let failed=report["issues"]!=0;
            return Ok((report,failed))
        }
        cmd=>research::dispatch(&db,cmd)?
    };
    Ok((data,false))
}

fn execute()->Result<ExitCode>{
    let args=Cli::parse();
    match &args.command {
        Command::Docs=>{
            ensure!(!args.json,"docs emits Markdown. Omit --json");
            print!("{}",clap_markdown::help_markdown::<Cli>());
            return Ok(ExitCode::SUCCESS)
        }
        Command::Completions{shell}=>{
            ensure!(!args.json,"completions emits a shell script. Omit --json");
            clap_complete::generate(*shell,&mut Cli::command(),"qref",&mut io::stdout());
            return Ok(ExitCode::SUCCESS)
        }
        _=>{}
    }
    let svg=matches!(&args.command, Command::Chain {svg:true,..});
    let json=args.json;
    let (result,failed)=run(args)?;
    let output=if svg {research::diagram(&result)?}else if json {serde_json::to_string(&result)?} else {render::text(&result)?};
    writeln!(io::stdout().lock(),"{output}")?;
    Ok(if failed {ExitCode::FAILURE} else {ExitCode::SUCCESS})
}

fn main()->ExitCode{
    match execute(){
        Ok(code)=>code,
        Err(e)=>{eprintln!("qref: {e:#}");ExitCode::from(2)}
    }
}
