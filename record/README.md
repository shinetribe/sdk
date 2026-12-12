# ShineTribe SDK — record

This folder is the ShineTribe SDK's work record. Plain Markdown under Git defines the work and tracks its execution. [AGENTS.md](AGENTS.md) gives project-specific areas and guidance.

## Increments

This record runs quarterly. Increments use `YYYY-QN` names and sort chronologically. The opening increment is [2026-Q4](2026-Q4/COMMITTED.md). The latest increment is live and earlier increments are read-only history except for link repairs.

## Layout

```text
2026-Q4/
├── SPARKS.md               # ideas by area
├── COMMITTED.md            # commitments and their state
├── TASKS.md                # one-off work by area
├── flames/<name>/
│   ├── README.md           # current plan and status
│   ├── LOG.md              # dated execution history
│   └── sources/            # inputs received for the flame
├── jobs/<name>.md          # definition and run log
├── log/LOG.md              # dated notes with no other home
├── reports/                # generated output
└── .data/                  # scratch inputs
.templates/
├── flame-template.md
└── job-template.md
```

Use `[ ]` for open work, `[~]` for active work, and `[x]` for done. State lives on the item itself.

## Lifecycles

### Spark

Capture one line under its area in `SPARKS.md`. When it becomes a flame, replace its mark with `→ specified flames/<name>/`. When dropping it, mark `[x] dropped` and add the reason. Record durable decisions against pursuing an idea under `Declined`. Open sparks move forward at roll-forward.

### Flame

1. Specify substantial work in `flames/<name>/README.md` using the [flame template](.templates/flame-template.md).
2. Commit to it by adding one `[ ]` line in `COMMITTED.md` linked to the flame.
3. Start it by changing that line to `[~]`. Change milestone marks when their build and verification exits hold. Record every meaningful checkpoint in the adjacent `LOG.md` with dated entries, newest first, and links to evidence. Create the log on the first entry. Keep the README current and keep execution history in the log.
4. Complete it by marking `[x]` once the final acceptance criteria hold and adding a closing log entry. If dropped, record `[x] dropped` with the reason and a closing entry. Move any unresolved Embers that still need action to the live increment with backlinks and an owner or triage trigger.

Finished flames stay in their closing increment. Unfinished flames move forward with their logs and sources.

### Task

Track one-offs in `TASKS.md` under an area. Use `[ ]` → `[~]` → `[x]`. Keep completed items where they finished and move unfinished items forward.

### Job

Define recurring work in `jobs/<name>.md` using the [job template](.templates/job-template.md). Append one newest-first line per run under `## Log` in the form `YYYY-MM-DD · outcome · where side effects landed`. Link outputs from the log. Keep session transcripts with the host. Commit definition changes and mark retired jobs `Status: retired`.

### Log note

Put dated notes that lack a home in `log/LOG.md`, newest first. Store associated images under `log/LOG/`. Move or cite notes from the relevant artefact once they have a home.

### Report

Generate reports under `reports/<kind>/<date>.md`. Regenerate reports from the underlying artefacts and cite those artefacts as evidence. For personally owed actions, mark the source line `[~]` or add `due YYYY-MM-DD`. Generate `reports/summary/NEXT.md` on demand or by job from those lines across this record and any linked records.

### Received material

Keep inputs for a flame in its `sources/` directory. Keep increment-wide inputs at the increment root and list them under `Program documents (received)` in `COMMITTED.md`. Use `.data/` for scratch inputs. Retain received material with the work that used it.

## Roll-forward

1. Create the new quarterly increment and copy `jobs/` whole.
2. Recreate `SPARKS.md`, `COMMITTED.md`, and `TASKS.md` with the same areas. Move unfinished `[ ]` and `[~]` items and their flame folders. Keep finished items and links to their history.
3. Create `log/LOG.md` and start with empty `reports/` and `.data/` directories.
4. Tag the closing increment as it stood before the move and commit `record: roll forward to <new increment>`.

Commit record changes with the work they describe whenever practical. Keep secrets and absolute home paths out of the record. Push only when requested.
