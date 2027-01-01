use clap::{Args, Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

#[derive(Parser)]
#[command(version, about, after_help="Start with qref status. Only fetch can contact a provider.\nExamples: qref get quran 34:13   |   qref search hadith المصورون")]
pub struct Cli {
    /// Local library directory (default ~/.local/share/qref)
    #[arg(long, global=true, env="QREF_HOME")]
    pub home: Option<PathBuf>,
    /// Emit one JSON document. Diagnostics go to stderr.
    #[arg(long, global=true)]
    pub json: bool,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// Import or download sources and atomically activate a new index
    #[command(after_help="Examples: qref fetch hadith --from Local/Hadith\n          qref fetch extended\n          qref fetch all --accept-tanzil\n          qref fetch all --rebuild\nLocal input is a flat folder of provider files (see --dry-run).")]
    Fetch(Fetch),
    /// Look up an ayah, range or hadith by reference
    #[command(subcommand)]
    Get(Get),
    /// Search Arabic or translated text using the local index
    #[command(after_help="Examples: qref search hadith 'image makers' --lang en --phrase\n          qref search quran تماثيل --limit 3")]
    Search(Search),
    /// Verify Arabic quotations without executing the input. Exit 1 for differences or gaps.
    #[command(after_help="Examples: qref check ./Post_Assets/\n          qref check quotes.json --json\nDirectories select ayat_Texts.ts and hadiths_Texts.ts recursively. See README for JSON.")]
    Check {
        /// A data file or directory relative to the caller
        path: PathBuf,
        /// Require the entire verse, range or report. Flag even an exact excerpt.
        #[arg(long)]
        full: bool,
        /// Arabic Quran edition used for comparison
        #[arg(long,default_value="simple")]
        edition: Edition,
    },
    /// Compare named grades, keeping each report and variant separate
    #[command(after_help="Examples: qref grades tirmidhi 2574\n          qref grades abudawud 4158 --compare tirmidhi:2806 --json\nOnly identical grade labels are grouped. Use get hadith to inspect the wording.")]
    Grades {
        /// bukhari, muslim, abudawud, tirmidhi, nasai, ibnmajah, malik, ahmad or darimi
        book: String,
        /// Report ID. A whole Muslim number includes its numbered variants.
        number: String,
        /// Additional BOOK:NUMBER to display separately. Repeat for more reports.
        #[arg(long, value_name="BOOK:NUMBER")]
        compare: Vec<String>,
        /// Numbering scheme for every requested report
        #[arg(long,default_value="arabic")]
        numbering: Numbering,
    },
    /// Show editions, coverage gaps and import dates. Example: qref status --grades
    Status {
        /// Count named grades and label differences across the local hadith records
        #[arg(long)]
        grades: bool,
    },
    /// Print the command reference as Markdown. Example: qref docs
    Docs,
    /// Print a completion script. Example: qref completions zsh
    Completions {shell: clap_complete::Shell},
}
#[derive(Clone,Copy,Debug,ValueEnum,PartialEq)]
pub enum Group {
    Quran,
    /// Seven Arabic and English collections from hadith-api
    Hadith,
    /// Add Ahmad and Darimi in Arabic from open-hadith-data (344 MB download)
    Extended,
    /// Install Quran and seven base collections, preserving optional editions
    All,
}
#[derive(Clone,Copy,Debug,ValueEnum,PartialEq)]
pub enum Corpus { Quran, Hadith }
#[derive(Clone,Copy,Debug,ValueEnum,PartialEq)]
pub enum Edition { Simple, Uthmani }
#[derive(Clone,Copy,Debug,ValueEnum,PartialEq)]
pub enum Lang { Ar, En, De }
#[derive(Clone,Copy,Debug,ValueEnum,PartialEq)]
pub enum Numbering {
    /// Printed Arabic number (includes variants)
    Arabic,
    /// Sequential hadith-api ID (base collections)
    Sequence,
    /// Suffix of an open-hadith-data ID, e.g. 402.2 or m1
    Source,
}

#[derive(Args)]
pub struct Fetch {
    pub group: Group,
    /// Import verbatim local files instead of requesting downloads
    #[arg(long,conflicts_with="rebuild")]
    pub from: Option<PathBuf>,
    /// Rebuild the database from installed files, offline
    #[arg(long)]
    pub rebuild: bool,
    /// Confirm Tanzil terms for downloads (https://tanzil.net/download/ and /trans/)
    #[arg(long,conflicts_with_all=["from","rebuild"])]
    pub accept_tanzil: bool,
    /// List inputs and target only. No requests or writes.
    #[arg(long)]
    pub dry_run: bool,
}
#[derive(Subcommand)]
pub enum Get {
    /// Read a passage. Example: qref get quran 21:51-54 --lang en,de
    Quran {
        /// SURAH:AYAH or SURAH:START-END
        reference: String,
        #[arg(long,default_value="simple")]
        edition: Edition,
        /// Include translations alongside the Arabic
        #[arg(long,value_delimiter=',')]
        lang: Vec<Lang>,
    },
    /// Show text, numbers and reported grades. For a table use qref grades. Example: qref get hadith muslim 2109
    Hadith {
        /// bukhari, muslim, abudawud, tirmidhi, nasai, ibnmajah, malik, ahmad or darimi
        book: String,
        /// An Arabic number (2109 includes its variants) or a single ID such as 2109.01
        number: String,
        /// Use sequence for the dataset's hadithnumber
        #[arg(long,default_value="arabic")]
        numbering: Numbering,
    }
}
#[derive(Args)]
pub struct Search {
    pub corpus: Corpus,
    /// All words must occur in the same record. Includes common Arabic prefixes.
    pub words: String,
    /// Search one language (auto selects Arabic or English, German for Quran via --lang de)
    #[arg(long)]
    pub lang: Option<Lang>,
    /// Restrict hadiths to one collection
    #[arg(long)]
    pub book: Option<String>,
    /// Require adjacent words in order, without prefix expansion
    #[arg(long)]
    pub phrase: bool,
    /// Maximum results (1–100)
    #[arg(long,default_value_t=5,value_parser=clap::value_parser!(u32).range(1..=100))]
    pub limit: u32,
    /// Arabic Quran edition
    #[arg(long)]
    pub edition: Option<Edition>,
}
