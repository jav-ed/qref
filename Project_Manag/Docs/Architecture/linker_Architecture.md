# How qref works

## Import and indexing

`src/install/mod.rs` reads a directory or fetches a fixed provider file list. It keeps sources read-only. An update to one group hard-links the other group's originals into a new generation. A lock serializes writers. Readers resolve CURRENT once and open SQLite read-only.

`src/install/index.rs` validates surah counts and verse coordinates, pairs the two languages by collection and sequence and checks grades and numbering. The collection sizes and metadata are specific to the supported editions. A provider change can require a reviewed importer update. Structural validation cannot certify the wording.

## Discovery

`src/query.rs` reads stored records by coordinate. For search it uses a separate FTS5 index with normalized marks, tatweel and forms of alef. Arabic queries include common prefixes unless the user chooses a phrase. Query normalization never replaces the source text.

## Quotation checks

`src/check/input.rs` parses JSON arrays or exported TypeScript literal arrays through JSON5. Use one import per line and semicolon-terminated exports. No functions, spreads or computed values. Directory mode selects exactly `ayat_Texts.ts` and `hadiths_Texts.ts`.

- With several ayat in an array, only the first receives the quote. Other coordinates are reference checks. A range joins the verses with one space. An explicit null ayah requires a missing reason.
- Every hadith reference has a label like `Muslim 2109`. A reference can specify `"numbering": "sequence"`. Labels drive comparisons. No URL, grade, translation or claim in surrounding prose is checked.
- `src/check/compare.rs` checks word-bounded verbatim matches and Unicode NFC equivalence separately. It aligns the quotation to a nearby source span by word edits, allowing the rest of the report outside the quotation. It flags changes in letters, marks, punctuation, spacing and honorifics. The alignment is a review aid. A short exact excerpt may appear more than once.
- For a missing or mismatching hadith citation, a phrase search in the same book may suggest other sequence IDs. The original issue remains. Check the full text with `get`.

`--json` returns the input row, reference, status, issue flag and comparison details where available. Counts are per citation, so they can exceed the number of quotations. Exit 1 requires review. A failed operation returns 2.
