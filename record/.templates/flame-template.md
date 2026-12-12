# <Area> — <Subject> Flame Build and Test Plan

| Field | Value |
| --- | --- |
| Area | <area> |
| Lead | <name> |
| Scope | <one sentence> |
| Effort | <S / M / L, or weeks> |
| Depends on | <other flames, external work, or none> |

<!-- Keep this README current. Put dated progress and results in adjacent LOG.md. Create the log with its first entry. Keep received inputs in sources/. -->

## Requirements

- **R1** — <observable requirement and success criterion>

### Scope and non-goals

- **In** — <included capabilities>
- **Out** — <excluded work>

## Target architecture

<!-- Ownership, boundaries, data flow, lifecycle, failure semantics, and what changes from the baseline. -->

## API and references

<!-- Link the authoritative contracts, source references, and examples. Assign missing contract evidence to a milestone. -->

## Build and test strategy

- **Baseline and reuse** — <existing behavior, evidence, and reusable fixtures or tools>
- **Invariants and oracles** — <properties and independent success and failure checks>
- **Sequence and risk** — <dependency order, integration boundaries, and early checks for uncertain assumptions>
- **Replacement boundary** — <legacy behavior removed, temporary adapters, and exit conditions, if applicable>
- **Verification cadence and evidence reuse** — <focused checks, integration gates, and changes that invalidate prior evidence>
- **Budgets and environments** — <required environments, representative scale, and measurable thresholds>
- **Failure policy** — <diagnose required failures, resolve against the owning contract, and track adjacent findings>

### Delivery control

| Control | Flame contract |
| --- | --- |
| Deliverable and primary journeys | <deliverable and requirement IDs> |
| Acceptance baseline | <finite checks and expected outcomes> |
| Excluded work | <adjacent work outside scope> |
| Execution checkpoint | <when to assess progress and remaining work> |
| Testing-cost reassessment | <when to revisit a slow or nonconverging approach> |
| Expansion rule | <fix included failures and change-caused regressions, plus minimum proven prerequisites> |
| Reassessment action | <narrow the next investigation, reuse valid evidence, and keep required checks> |
| Verification cadence | <focused checks first, affected suites next, and final acceptance> |

### Embers

| ID | Finding | Delivery relevance | Evidence | Disposition and owner or triage trigger |
| --- | --- | --- | --- | --- |
| <flame/F-001> | <finding> | <impact> | <link> | <disposition> |

<!-- At closure, resolve required failures and link unresolved follow-up to its live record item. -->

### Problem and baseline evidence

<!-- Summarize the observed baseline and link evidence. -->

### Shared gates, fixtures and evidence

- **Evidence locations** — <candidate, fixtures, tests, environments, and evidence links>
- **Handoff requirements** — <required artifacts or environments>
- **Work history** — <link to LOG.md after first entry>

### Risks and dependencies

| Risk or dependency | Likelihood | Impact | Mitigation |
| --- | --- | --- | --- |
| <risk> | <likelihood> | <impact> | <mitigation> |

## Status

<!-- Brief current state, blockers, and next milestone. -->

## Build and test plan

### Requirement coverage

| Requirement | Milestone | Authoritative proof |
| --- | --- | --- |
| R1 | M1 | <test or observable evidence> |

### Milestones

- [ ] **M1 — <complete capability>**
  - **Entry and dependencies** — <prerequisites and baseline>
  - **Parallel work and serialization** — <coordination and shared state>
  - **Build outcome and invariants** — <delivered capability and required properties>
  - **Remove or retire** — <obsolete behavior, if applicable>
  - **Test points** — <checks, fixtures, environments, and expected outcomes>
  - **Exit evidence** — <proof on the delivered candidate>

- [ ] **Final integration and acceptance**
  - Verify every requirement, including applicable cross-language or live-service checks.
  - Update affected documentation and produce required handoff artifacts.
  - Resolve required failures and record disposition of Embers.

### Final completion criteria

- Every requirement and milestone exit has current evidence.
- Required integration checks and handoff artifacts are complete.
- Known limitations are recorded and any open follow-up has a live record entry.
