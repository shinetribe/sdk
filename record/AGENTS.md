# AGENTS.md — ShineTribe SDK record

Read [README.md](README.md) for the record's lifecycle and layout. This file gives the project-specific guidance.

## Areas

| Area | What it covers |
| --- | --- |
| Platform integration | Consumer needs, supported service contracts, and backend integration flows. |
| SDK packages | Language packages, SDK ergonomics, integration guides, and examples. |
| Conformance and distribution | Shared fixtures, compatibility, CI, and package distribution. |

Use these areas in `SPARKS.md`, `COMMITTED.md`, and `TASKS.md`, and in each flame's header.

## Working here

1. Read `COMMITTED.md` and `TASKS.md` in the live increment. `[~]` marks active work.
2. Mark work `[~]` when starting and `[x]` when finished. For flames, record dated progress and evidence in the adjacent `LOG.md` and keep current status in the flame README.
3. Capture ideas in `SPARKS.md`, substantial plans in `flames/`, one-offs in `TASKS.md`, and recurring jobs in `jobs/`.
4. Commit record changes with the work they describe. Push only when requested.

## Project context

The [SDK README](../README.md) describes the repository boundaries. TRX (`messaging/trx`) is the reference for language-specific components and shared conformance. ShineTribe SDK packages are intended to be distributed from this repository. Platform services own their contracts, which are defined alongside the canonical Rust implementation. Go and TypeScript are compatibility targets.
