# Related work

[Takhrij](https://github.com/codercor/takhrij) offers offline citation checks and distinguishes Arabic and sequential numbering. [quran-detect-rs](https://github.com/ieasybooks/quran-detect-rs) detects Quran quotations in prose.

qref focuses on structured input, selectable local editions and explicit reporting of unresolved references. It implements its own comparison logic and leaves input files unchanged.


## Evaluating editions

Apply the same checks to every source regardless of affiliation. Establish the edition, attribution and permission for local use. Compare representative records with the cited work. Verify identifier uniqueness, repeated printed numbers, chain boundaries, missing texts and the meaning of grader fields. Keep gaps visible and preserve the original wording. Assess individual narrations separately.

- [Ahmad and Darimi](https://github.com/samt-qa/open-hadith-data/releases/tag/v0.13.0) use the named Arabic editions recorded in the manifest. The import checks counts, record identities and edition metadata. It excludes external supplements with no named edition. These structural checks leave individual reports open to review.
- [Other open-hadith-data books](https://github.com/samt-qa/open-hadith-data/blob/main/Docs/DATA.md) need their own numbering and attribution review. In particular a printed number can repeat across volumes.
- [Thaqalayn](https://thaqalayn.com/developers) provides structured texts and graded reports including al-Kafi. Before importing an edition, check volume and chapter keys, identify the translation, and preserve the distinction between an omitted entry and a negative assessment. A provider listing alone does not establish reliability.
