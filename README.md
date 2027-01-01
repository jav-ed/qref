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

## Find the passage

```sh
qref get quran 21:51-54 --edition uthmani
qref search quran creation --lang en --limit 3
qref search hadith "image makers" --phrase --lang en
qref search hadith المصورون --book bukhari
```

Search uses SQLite FTS5. It ignores Arabic vowel marks and considers common attached articles and conjunctions. Use `--phrase` for adjacent words in order without prefix expansion. Select German with `--lang de` for the Quran.

**Which number?** Arabic numbering is the default. In the supported dataset, `muslim 2109` returns variants 2109.01 and 2109.02. To select one, use `qref get hadith muslim 2109.01`. To look up the dataset ID instead, use `qref get hadith muslim 5537 --numbering sequence`. A record can lack a number, a translation, a grade or the Arabic itself.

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

## Scripts and agents

Use `--json` on all five data commands. Exit 0 means success, 1 means a completed check needs review, and 2 means the command failed. Diagnostics go to stderr. Search can succeed with zero results. Explore `qref --help`, `qref docs`, `qref completions zsh` or the [agent skill](skills/quran-hadith/SKILL.md).

## Sources and license

The [Tanzil Project](https://tanzil.net/) provides the Arabic Quran. Translations are by Saheeh International and Bubenheim & Elyas. Hadith texts and grades come from [fawazahmed0/hadith-api](https://github.com/fawazahmed0/hadith-api). These datasets remain with their providers and are downloaded separately. See [NOTICE](NOTICE).

The source is available under the [Islamic Software License, Copyleft (ISL-C) 1.2](LICENSE). Its ethical use restrictions fall outside the OSI definition of open source.

Please [report a problem](https://github.com/jav-ed/qref/issues) with the command, edition and reference. Leave private drafts out of public issues.

Created by [Zetun Web](https://zetunweb.com/en/)

Responsibility · [Inshallah](https://zetunweb.com/en/inshallah/)
