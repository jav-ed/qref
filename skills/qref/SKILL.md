---
name: qref
description: Looks up Quran passages and hadith reports offline with qref and checks Arabic quotations against named editions. Use when searching by wording, checking an ayah or hadith citation, comparing variants, looking up narrators and chains, checking source coverage, or reviewing ayat_Texts.ts and hadiths_Texts.ts.
---

# qref

Start with `qref status --json`. A missing collection or empty field is a gap in the library. State the gap and leave the claim unverified. Only an explicit `fetch` installs data. Use `qref fetch --help` for local import or downloads. The person accepting Tanzil's terms must make that decision.

Quran translations are available in English and German. The seven base hadith collections have Arabic and English with some gaps. The optional Ahmad and Darimi editions are Arabic only. Use `qref fetch extended --dry-run` to see the source before installation. Use the `hadith-grading` skill for scholarly judgments.

Use `qref sources` for the register. A candidate has no installed data. Read one entry with `qref sources commentary` or inspect the editions and works with `--json`. Keep source IDs and caveats in research notes.

## Find the passage

- `qref get quran 21:51-54 --lang en,de --json` returns the surrounding passage and credited translations. The default Arabic edition is Tanzil Simple. Use `--edition uthmani` when appropriate.
- `qref get hadith muslim 2109 --json` uses Arabic numbering and lists variants. Use `2109.01` for a single variant, or `--numbering sequence` for a dataset ID. Check both numbers and the wording. Cite a grade with its grader. An empty grades list makes no judgment.
- `qref search quran تماثيل` finds words including common Arabic prefixes. `qref search hadith "image makers" --lang en --phrase --limit 5` requires adjacent tokens. Use `--book bukhari` to narrow the results. An empty search covers only the selected sources.
- `qref get hadith darimi 402 --json` returns both records with that printed number. Select the second with `qref get hadith darimi 402.2 --numbering source`. Use the source ID suffix only for Ahmad and Darimi. Keep their edition names and volume/page locations with citations.

## Follow the evidence

These commands need the research index. Check `qref status` first. Use `--json` for source details.

- `qref related bukhari 5950 --all` lists cited parallels, provider links and wording candidates. Use `--same-companion` to narrow them. Neither a score nor an empty list settles a question.
- `qref compare bukhari:5950 muslim:2109.01` compares the wording and tagged routes. When numbering overlaps, select a research ID explicitly with `muslim:@98.19`.
- `qref chain bukhari 5950 --compare muslim:2109.01` shows shared identities and possible gaps. `--svg` writes a diagram to stdout. Order alone cannot establish direct transmission.
- `qref narrator الأعمش` finds candidates. Inspect a specific key such as `qref narrator bukhari:2638 --json`. Distinguish the Taqrib entry from supplemental opinions.
- `qref commentary bukhari 5950` shows attributed commentary. `qref criticism bukhari 156` separates editorial notes from search leads. Use the `hadith-grading` skill to review judgments.

## Check the wording

Run `qref check Post_Assets/ --json` from the directory above the post assets, or pass an individual file. For other projects, use a JSON array with rows like `{"ayah":"34:13","arabic":"…"}` or `{"references":[{"label":"Muslim 2109"}],"arabic":"…"}`. Replace the placeholder with actual Arabic. Add `--full` when the entire passage is claimed.

Read each result. A verbatim excerpt can omit important context. A normalized match, an alternate sequence in `leads`, a reference without quoted Arabic and a missing source each have different meanings. Report them separately. Never silently change a quotation, grade or citation.

Exit 0 means no flagged issues, 1 means review the report, and 2 means the command failed. A text match alone establishes neither authenticity nor interpretation. Read the surrounding passage and evaluate the transmission independently.
