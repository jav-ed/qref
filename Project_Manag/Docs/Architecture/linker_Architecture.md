# How qref works

## Import and indexing

`src/install/mod.rs` reads a directory or fetches a fixed provider file list. It keeps sources read-only. An update to one group hard-links the other group's originals into a new generation. A lock serializes writers. Readers resolve CURRENT once and open SQLite read-only.

`src/install/index.rs` validates surah counts and verse coordinates, pairs the two languages by collection and sequence and checks grades and numbering. The collection sizes and metadata are specific to the supported editions. A provider change can require a reviewed importer update. Structural validation cannot certify the wording.

## Edition boundaries

`src/install/extra.rs` reads only the two reviewed JSONL members and their accompanying license and manifest. Each printed number can correspond to several source IDs. The internal lookup key for these editions is the provider ID suffix. Sequence numbering remains exclusive to hadith-api. Use a label like `Darimi 402.2` with `"numbering":"source"` to check a single ID.

`src/grades.rs` counts exact labels and distinct named attributions per record. Each Arabic assessment retains its upstream object. Comments, judgments about a chain, and judgments on the full report may coexist. The program makes no attempt to aggregate these into a verdict. Unknown grader identifiers stop the import until reviewed.

## Discovery

`src/query.rs` reads stored records by coordinate. For search it uses a separate FTS5 index with normalized marks, tatweel and forms of alef. Arabic queries include common prefixes unless the user chooses a phrase. Query normalization never replaces the source text.

## Quotation checks

`src/check/input.rs` parses JSON arrays or exported TypeScript literal arrays through JSON5. Use one import per line and semicolon-terminated exports. No functions, spreads or computed values. Directory mode selects exactly `ayat_Texts.ts` and `hadiths_Texts.ts`.

- With several ayat in an array, only the first receives the quote. Other coordinates are reference checks. A range joins the verses with one space. An explicit null ayah requires a missing reason.
- Every hadith reference has a label like `Muslim 2109`. A reference can specify `"numbering": "sequence"`. Labels drive comparisons. No URL, grade, translation or claim in surrounding prose is checked.
- `src/check/compare.rs` checks word-bounded verbatim matches and Unicode NFC equivalence separately. It aligns the quotation to a nearby source span by word edits, allowing the rest of the report outside the quotation. It flags changes in letters, marks, punctuation, spacing and honorifics. The alignment is a review aid. For mismatches, compare the approximate `source_span` with the complete `source_text` in JSON. A short exact excerpt may appear more than once.
- For a missing or mismatching hadith citation, a phrase search in the same book may suggest other sequence IDs. The original issue remains. Check the full text with `get`.

`--json` returns the input row, reference, status, issue flag and comparison details where available. Counts are per citation, so they can exceed the number of quotations. Exit 1 requires review. A failed operation returns 2.


## Research

`src/install/research/` streams the local archives into SQLite. The active edition is unchanged on failure. A full rebuild uses the archived copies. `src/research/` separates source resolution, related reports, comparison, narrator lookup, route inspection, critical notes and presentation.

Resolve the crosswalk by collection and provider ID. Never equate a repeated printed number with a unique row. The sequence link can be grouped, absent or one to many. A research edition can have more or fewer entries than the base edition. The base grade counts remain separate.

Related results combine explicit commentary links, automatic provider links and optional supplemental referrals whose numeric categories have no assigned interpretation here. The local search requires a shared three-word phrase with two content words, three distinct content words in common, and a Dice overlap of at least 0.35. Scores measure different things and are never averaged. The same-Companion filter excludes unknown identities unless an explicit provider link supplies the relationship.

Route views align ordered mentions to the extracted Arabic and flag route switches, ambiguous groups and unresolved names. Shared identifiers prefer Taqrib numbers. The SVG shows mentions, not an authenticated chain. Date checks flag a student whose earliest known birth postdates the latest known death of a possible teacher. Uncertain dates are omitted from this comparison. A complete proof of hearing remains outside the tool.
