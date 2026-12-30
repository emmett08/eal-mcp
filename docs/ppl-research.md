# Evidence behind the PPL/1 teaching requirements

In Chapter 10 of *Fault in the Machine*, two boards give the same scan.
One command works on only one board. Does the controller need another
observation? A reader who can reject that command has completed only the
first step. Another command might work on both boards. The reader must
check every permitted action, including a report of impossibility.

This distinction determines what to teach, what to ask and what to score.
The following design decisions draw on a targeted review of published
studies and assessment research on 30 December 2026. Each link identifies
the evidence used and its scope. The studies concern other populations
and tasks. The proposed checks for this book remain open to challenge.

## Specify the performance first

[Mislevy, Almond and Lukas (2003), Task Models](https://doi.org/10.1002/j.2333-8504.2003.tb01908.x)
explain how a family of tasks can elicit evidence about a capability.
[Jin, Shin and Cisterna (2024), abstract](https://doi.org/10.1007/s10763-023-10359-w)
distinguish the progression, the interpretation of scores and the use of
those scores to guide teaching. Both sources offer design frameworks.

Before ordering the steps, specify what a reader should be able to do.
For example, ask for the least information a sender needs to choose a
permitted action. Plan an independent task, a solution, observable scoring
criteria and an error that defeats the answer. Award separate credit for a
lower bound and a construction. Reject a construction that requires the
sender to observe something the task withholds.

## Choose the order and the questions

| Design decision | Evidence and limit | Check on the chapter |
| --- | --- | --- |
| Give the reader a feasible first attempt. | [Sinha and Kapur (2021), abstract](https://doi.org/10.3102/00346543211019105) found an average advantage for solving a problem before instruction across 53 studies. [He, Fiorella and Lemons (2025), experiments 1 and 2](https://doi.org/10.1007/s10648-025-09993-3) found opposite advantages on near transfer in two undergraduate science cohorts. Neither experiment detected an advantage on far transfer. | Give the allowable commands and the meaning of a scan. If the reader lacks a starting method, demonstrate how to test one placement. Check that the opening question can be understood before the theorem appears. |
| Separate questions that require different evidence. | [Rapanta and Felton (2022), abstract](https://doi.org/10.1007/s10648-021-09637-2) reviewed 143 studies of learning to argue through dialogue. Formats and aims varied. Applying this work to individual reading is a design choice. | Distinguish selecting one command, recovering all options and establishing physical performance. Trace each question to its own answer, limitation, exercise or receiving chapter. Identify what evidence would reopen a limited conclusion. |
| Demonstrate the decisive inference. | [Barbieri et al. (2023), abstract](https://doi.org/10.1007/s10648-023-09745-1) found a benefit from worked examples across 55 mathematics studies. Effects were smaller in studies that paired examples with self-explanation prompts. [Hodds, Alcock and Inglis (2014), abstract, experiments 1–3](https://doi.org/10.5951/jresematheduc.45.1.0062) found benefits from specific training in explaining proof steps. | Ask why a deterministic decoder must return the same command on equal inputs. Then ask which assumption permits the converse construction of separately chosen commands. A shared resource limit can defeat that construction. |
| Assess constructing a proof separately. | In [Neuhaus-Eckhardt et al. (2025), Tables 2–3 and Discussion](https://doi.org/10.1007/s10763-025-10621-3), the best fitting model for 153 beginning university students grouped comprehension with validation and separated construction. The skills were strongly related. The tasks concerned elementary number theory. | If the chapter promises proof construction, require the reader to supply an argument for a changed case. Spotting a gap in a supplied proof earns credit for validation. |

## Challenge the proposed explanation

An engineer might select tests that favour a single open connection.
An assistant might adopt that restriction. The same omissions could arise
because the specification excluded simultaneous faults.
[Baron, Beattie and Hershey (1988), abstract](https://doi.org/10.1016/0749-5978(88)90021-0)
found that participants sometimes overvalued questions likely to confirm
the leading hypothesis. [Zhao, Zhou and Cohen (2026), pp. 1–2](https://doi.org/10.1145/3832204)
found that faulty code in a prompt could induce tests that passed only on
the faulty implementation. Neither result establishes the joint mechanism
in a board review.

Record the reviewer’s initial fault model. Vary the suggestion shown to
the reviewer independently of the cases shown to the assistant. For the
open connection alone and the open with a short, derive the acceptable
commands independently. Score how often the proposed tests expose the
difference. Compare that rate and the time spent with and without a request
for a rival prediction. Record which other faults remain untested.

Vary a question’s embedded premise separately from a user’s preference.
[Sathyanathan, Vasisht and Pruthi (2026), abstract](https://doi.org/10.18653/v1/2026.findings-acl.1201)
tested challenges to false premises. [Hong et al. (2025), abstract](https://doi.org/10.18653/v1/2025.findings-emnlp.121)
measured changes of stance under repeated pressure. Score the first response
and any later reversal separately. Introduce genuine new evidence as a
control for a warranted change of mind.

## Interpret three separate results

1. **Structural completeness.** Check coverage and prerequisites against the
   declared inventory on every permitted route. Withdrawing the single-open
   assumption must invalidate its dependent uses. The earlier result can
   still be discussed in its original scope. An omitted requirement can
   escape a check against an incomplete inventory.
2. **Semantic adequacy.** Independently reconstruct the cases, observations,
   permitted actions and proof. Check the source and each rendered edition.
   A correct argument about simulated voltages still needs physical evidence
   before it can warrant a claim about emitted light.
3. **Demonstrated learning.** Observe readers working unaided on a new task.
   [Pan and Rickard (2018), abstract](https://doi.org/10.1037/bul0000151)
   found that transfer from retrieval practice varied by task. In a
   [high-school mathematics experiment by Bastani et al. (2025), abstract](https://doi.org/10.1073/pnas.2422633122),
   gains during assisted practice coexisted with worse unaided performance
   in the unrestricted assistance condition. The [correction](https://pmc.ncbi.nlm.nih.gov/articles/PMC12403119/)
   concerns an affiliation. Keep assisted and unaided scores separate.

To compare two chapter orders, specify the target readers and the smallest
worthwhile difference in the unaided score before collecting data. Measure
entry knowledge, randomise comparable readers where feasible and hold
content, time and assessment constant. Blind scorers to the edition. Report
the difference, uncertainty, missing results and disqualifying errors. Use a
delayed test for a retention claim. No reader trial accompanies this plan.

The one-term definition rule, the placing of practical argumentation,
language and prompts before progressive mathematics, and the requirement
for named rhetorical footnotes with at most one use per pattern per physical
page are FitM editorial decisions. Their effect on learning remains unmeasured.
