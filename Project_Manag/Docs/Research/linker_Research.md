# Related work

[Takhrij](https://github.com/codercor/takhrij) offers offline citation checks and distinguishes Arabic and sequential numbering. [quran-detect-rs](https://github.com/ieasybooks/quran-detect-rs) detects Quran quotations in prose.

qref focuses on structured input, selectable local editions and explicit reporting of unresolved references. It implements its own comparison logic and leaves input files unchanged.


## Evaluating editions

Apply the same checks to every source regardless of affiliation. Establish the edition, attribution and permission for local use. Compare representative records with the cited work. Verify identifier uniqueness, repeated printed numbers, chain boundaries, missing texts and the meaning of grader fields. Keep gaps visible and preserve the original wording. Assess individual narrations separately.

Keep source decisions in the [register](../../../Research/Sources.json). Link editorial [reviews](../../../Research/Reviews.json) and unverified [leads](../../../Research/Leads.json) by registry key and provider report ID. The CLI embeds these files at compile time. Add a candidate before evaluation and change its group only when the importer and coverage checks are ready.
