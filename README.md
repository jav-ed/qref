![qref · Check the wording offline](assets/qref.png)

Look up an ayah or a hadith, search the wording, and check Arabic quotations against the edition you have installed. **Every query runs offline.** Only an explicit download contacts a provider.

```sh
qref search quran تماثيل
qref get quran 34:13 --lang en,de
qref get hadith muslim 2109
qref check quotes.json --json
```

A single word can change the meaning of a quotation. A different edition can change its numbering. qref shows the Arabic, the reference and the differences so you can read the passage yourself.

## Install

Use a current stable Rust toolchain and a C compiler for bundled SQLite. The instructions below target Linux.

```sh
git clone https://github.com/jav-ed/qref.git
cd qref
cargo install --path . --locked
qref fetch all --dry-run
```

Read [Tanzil's text terms](https://tanzil.net/download/) and [translation terms](https://tanzil.net/trans/) before downloading. If you agree and your use is permitted, run `qref fetch all --accept-tanzil`. For just the seven hadith collections, run `qref fetch hadith`.

Already have the files? Import them from a flat directory with `qref fetch all --from ./sources`. You can import `quran` and `hadith` separately. The preview lists the exact filenames.

| Library | Files |
| --- | --- |
| Quran | Tanzil Simple 1.1 in numbered text, Uthmani 1.1 in XML, `en.sahih.txt` and `de.bubenheim.txt` |
| Hadith | From [hadith-api](https://github.com/fawazahmed0/hadith-api) edition 1, one `ara-BOOK.json` and one `eng-BOOK.json` per collection. Use `bukhari`, `muslim`, `abudawud`, `tirmidhi`, `nasai`, `ibnmajah` and `malik`. |

`qref status` shows installed editions and missing texts. `qref fetch all --rebuild` recreates the index offline. Each successful fetch activates a new directory in `~/.local/share/qref` and retains previous ones. Override the location with `QREF_HOME` or `--home`. See [library maintenance](Project_Manag/Docs/Setup/linker_Setup.md) for rollback and cleanup.

### Add Ahmad and Darimi

```sh
qref fetch extended --dry-run
qref fetch extended
qref get hadith ahmad 8430
qref grades ahmad 8430 --compare tirmidhi:2574
qref search hadith المصورين --book ahmad
```

This optional download uses [open-hadith-data 0.13.0](https://github.com/samt-qa/open-hadith-data/releases/tag/v0.13.0). qref downloads the 344 MB archive once per explicit request, extracts the two Arabic datasets, manifest and license, and discards the temporary archive. For a local import, put `open-hadith-data-0.13.0.zip` in a folder and pass that folder with `--from`. Regular base updates preserve these editions. An offline rebuild uses the extracted files.

| Printed edition | Indexed | Limits |
| --- | ---: | --- |
| Musnad Ahmad, al-Risalah, Shamela 25794 | 27,790 | 11 records without Arabic. Excludes 27 supplements attributed to an unnamed database. |
| Al-Darimi, Husayn Salim Asad, Shamela 21795 | 3,545 | Arabic only, as for Ahmad. |

The default lookup uses printed numbers. Try `qref get hadith darimi 402` to see two entries sharing one printed number. Select one with `qref get hadith darimi 402.2 --numbering source`. Use the source ID for an unnumbered appendix entry. The JSON includes edition and location. The Arabic comes from the provider's vocalized field. Compare the printed edition for critical quotations.

## Find the passage

```sh
qref get quran 21:51-54 --edition uthmani
qref search quran creation --lang en --limit 3
qref search hadith "image makers" --phrase --lang en
qref search hadith المصورون --book bukhari
```

Search uses SQLite FTS5. It ignores Arabic vowel marks and considers common attached articles and conjunctions. Use `--phrase` for adjacent words in order without prefix expansion. Select German with `--lang de` for the Quran.

**Which number?** Arabic numbering is the default. In the supported dataset, `muslim 2109` returns variants 2109.01 and 2109.02. To select one, use `qref get hadith muslim 2109.01`. To look up the dataset ID instead, use `qref get hadith muslim 5537 --numbering sequence`. A record can lack a number, a translation, a grade or the Arabic itself.

## Compare grades

```sh
qref grades tirmidhi 2574
qref grades abudawud 4158 --compare tirmidhi:2806 --json
qref status --grades
```

For Tirmidhi 2574, hadith-api reports these judgments.

| Grade as recorded | Grader |
| --- | --- |
| Daif | Zubair Ali Zai |
| Hasan Sahih | Bashar Awad Maarouf |
| Sahih | Ahmad Muhammad Shakir, Al-Albani |

qref groups identical labels within a single report. For Ahmad and Darimi, the Arabic assessments appear individually. The JSON includes each provider object in `grades[].evidence` with any cited source, qualifications, scope and truncation flags. Unattributed notes stay separate. A grading entry can be a comment about a chain, so a count of entries is not a count of independent verdicts. Each variant keeps its own judgments. A chain assessment and a judgment on a report supported by several chains can differ in scope. Read the arguments before drawing a conclusion. An empty list means no individual grade was supplied.

The library welcomes evidence from any collection or scholar. Inclusion depends on traceable editions, reliable text and numbering, clear attribution and permission to use the data. A record's presence in a collection alone cannot establish its reliability.

## Check a quotation

Create `quotes.json` with the following content. The first example quotes an excerpt from [Tanzil](https://tanzil.net/).

```json
[
  {"ayah": "1:2", "arabic": "الْحَمْدُ لِلَّهِ"},
  {"references": [{"label": "Al-Bukhari 5950"}], "arabic": "الْمُصَوِّرُونَ"}
]
```

Run `qref check quotes.json`. Use `--full` if you expect the complete ayah or report. For TypeScript data, pass a literal array file or a directory containing `ayat_Texts.ts` and `hadiths_Texts.ts`. qref reads data without executing the source.

| Result | What to review |
| --- | --- |
| `exact`, `exact_excerpt` | Verbatim text. Read the surrounding passage for context. |
| `unicode_equivalent*`, `normalized_difference` | Check character order, marks, spacing, punctuation or a written-out blessing. |
| `mismatch`, `incomplete` | Compare the cited wording. Differences use `[-source]` and `[+quotation]`. |
| `unavailable`, `invalid_reference` | Check the edition and numbering. Possible matches elsewhere appear under `leads` and leave the citation unresolved. |
| `reference_only`, `no_claim` | No Arabic was checked for this reference or placeholder. |

Every cited label is checked separately. Parallel narrations can differ legitimately. The program cannot establish authenticity, verify an interpretation or assess a translation. [Comparison details](Project_Manag/Docs/Architecture/linker_Architecture.md)

## Offline research

**[Source register](Research/Sources.json)** · `qref sources` lists the sources available here, their reuse terms, and candidates for review. Try `qref sources commentary` for the work IDs. Only the register describes future sources. Installed coverage comes from the active library.

After installing both hadith groups, put the original [0.13.0 release archive](https://github.com/samt-qa/open-hadith-data/releases/tag/v0.13.0) in a local directory. Review the [data notice](https://github.com/samt-qa/open-hadith-data/blob/v0.13.0/LICENSE-DATA.md). Commentary and external data have separate rights. Import only files you may use.

```sh
qref fetch research --from ./sources
# To include the release's optional external.zip, use this instead
qref fetch research --from ./sources --with-cards
qref related bukhari 5950 --all
qref compare bukhari:5950 muslim:2109.01
qref chain bukhari 5950 --compare muslim:2109.01 --svg > routes.svg
qref narrator bukhari:2638 --json
qref commentary bukhari 5950 --work fath_albari
qref criticism bukhari 156
```

Research IDs belong to separate editions. Use `muslim:@98.19` in a comparison or `qref grades muslim 98.19 --numbering source` for the research entry. A grouped mapping requires manual verification. The additional Bukhari and Muslim assessments are a partial selection from al-Albani and often address wording or a short excerpt. They do not grade every chain.

Treat cross-references, similar wording, narrator tags and date checks as evidence to review. `--all` includes all candidates found by this index. Some parallels can be missed. Criticism combines a small set of cited reviews, leads from a grading log and keyword hits. An empty result leaves the question open.

## Scripts and agents

Use `--json` on all data commands. Exit 0 means success, 1 means a completed check needs review, and 2 means the command failed. Diagnostics go to stderr. Search can succeed with zero results. Explore `qref --help`, `qref docs`, `qref completions zsh` or the skills for [text lookup](skills/qref/SKILL.md) and [grading](skills/hadith-grading/SKILL.md).

## Sources and license

The [Tanzil Project](https://tanzil.net/) provides the Arabic Quran. Translations are by Saheeh International and Bubenheim & Elyas. The seven base collections come from [fawazahmed0/hadith-api](https://github.com/fawazahmed0/hadith-api). The two additional Arabic collections use [samt-qa/open-hadith-data](https://github.com/samt-qa/open-hadith-data), with editorial work credited under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). These datasets remain with their providers and are downloaded separately. See [NOTICE](NOTICE).

The source is available under the [Islamic Software License, Copyleft (ISL-C) 1.2](LICENSE). Its ethical use restrictions fall outside the OSI definition of open source.

Please [report a problem](https://github.com/jav-ed/qref/issues) with the command, edition and reference. Leave private drafts out of public issues.

Created by [Zetun Web](https://zetunweb.com/en/)

Responsibility · [Inshallah](https://zetunweb.com/en/inshallah/)
