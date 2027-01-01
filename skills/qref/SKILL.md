---
name: qref
description: Looks up Quran passages and hadith reports offline with qref and checks Arabic quotations against named editions. Use when searching by wording, checking an ayah or hadith citation, comparing variants, or reviewing ayat_Texts.ts and hadiths_Texts.ts.
---

# qref

Start with `qref status --json`. A missing collection or empty field is a gap in the library. State the gap and leave the claim unverified. Only an explicit `fetch` installs data. Use `qref fetch --help` for local import or downloads. The person accepting Tanzil's terms must make that decision.

Quran translations are available in English and German. The seven base hadith collections have Arabic and English with some gaps. The optional Ahmad and Darimi editions are Arabic only. Use `qref fetch extended --dry-run` to see the source before installation. Use the `hadith-grading` skill for scholarly judgments.

## Find the passage

- `qref get quran 21:51-54 --lang en,de --json` returns the surrounding passage and credited translations. The default Arabic edition is Tanzil Simple. Use `--edition uthmani` when appropriate.
- `qref get hadith muslim 2109 --json` uses Arabic numbering and lists variants. Use `2109.01` for a single variant, or `--numbering sequence` for a dataset ID. Check both numbers and the wording. Cite a grade with its grader. An empty grades list makes no judgment.
- `qref search quran تماثيل` finds words including common Arabic prefixes. `qref search hadith "image makers" --lang en --phrase --limit 5` requires adjacent tokens. Use `--book bukhari` to narrow the results. An empty search covers only the selected sources.
- `qref get hadith darimi 402 --json` returns both records with that printed number. Select the second with `qref get hadith darimi 402.2 --numbering source`. Use the source ID suffix only for Ahmad and Darimi. Keep their edition names and volume/page locations with citations.

## Check the wording

Run `qref check Post_Assets/ --json` from the directory above the post assets, or pass an individual file. For other projects, use a JSON array with rows like `{"ayah":"34:13","arabic":"…"}` or `{"references":[{"label":"Muslim 2109"}],"arabic":"…"}`. Replace the placeholder with actual Arabic. Add `--full` when the entire passage is claimed.

Read each result. A verbatim excerpt can omit important context. A normalized match, an alternate sequence in `leads`, a reference without quoted Arabic and a missing source each have different meanings. Report them separately. Never silently change a quotation, grade or citation.

Exit 0 means no flagged issues, 1 means review the report, and 2 means the command failed. A text match alone establishes neither authenticity nor interpretation. Read the surrounding passage and evaluate the transmission independently.
