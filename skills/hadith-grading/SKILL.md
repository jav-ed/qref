---
name: hadith-grading
description: Compares named scholarly assessments for an identified hadith and documents the evidence behind them. Use when asked who graded a narration, whether graders differ, how to present chain-specific judgments, or how reliable a report is.
---

# Hadith grading

The Quran is the final authority. Our understanding can be wrong. Consider evidence from any collection or scholar. Never include or dismiss a report because of a sect label. A database records what its sources say. Trust in a digital edition and confidence in the transmission of an individual report are separate questions.

## Compare a report

1. **Identify the wording.** Use the `qref` skill for lookup. Read the Arabic, surrounding account and variants. Record the collection, edition, numbering and chain. A similar phrase can come through a different narrator.
2. **Read the attributions.** Run `qref grades tirmidhi 2574 --json` for one reference or `qref grades abudawud 4158 --compare tirmidhi:2806 --json` to see parallel reports separately. The same numbering option applies to each reference. Check coverage with `qref status --grades`.
3. **Check the scope.** Preserve each exact label and its grader. Identify whether the judgment concerns a particular chain, the wording or support from other reports. If the dataset omits that detail, leave it open. Before attributing reasoning to a scholar, locate his own work and cite the relevant passage.
4. **Explain differences.** Group identical labels only within one record. Different labels may describe different things. Where scholars disagree on the same point, show each argument fairly. Do not average grades, decide by majority or transfer one chain's grade to another.

For Ahmad and Darimi, read the Arabic assessment and the complete `grades[].evidence` object. Check `ref`, `scope`, `truncated` and `qualified` where present. Keep the edition, source ID and printed number together. The `arnaout` attribution includes the editorial team. Never assign an unattributed note to a named scholar.

## Research editions

For Bukhari and Muslim, inspect `linked_assessments` separately. The al-Albani selection can concern the wording, one excerpt or an unspecified scope. Check the original work before attributing a conclusion to a particular chain. Compare `qref grades muslim 2109` with `qref criticism muslim 2109 --json`. A grouped reference needs manual review. Read `qref sources albani-log` for omitted criticisms.

Use `qref chain` and `qref narrator` to examine names and transmission evidence. A teacher list records reported associations. Unknown names, date conflicts and unaligned segments need investigation. A narrator assessment applies to the person. A criticism of a phrase applies to that phrase. Neither automatically applies to every route.

## Report the limits

- Name the edition and the exact variant. Give each scholar's name, label, scope and source where available.
- Distinguish a provider attribution from a judgment checked in the scholar's book. Never supply a grade from a collection's reputation.
- An absent grade means the dataset gives no individual assessment. A failed search leaves the question open.
- Say what evidence supports the conclusion, what challenges it and what remains uncertain. A textual match alone cannot establish reliability.
