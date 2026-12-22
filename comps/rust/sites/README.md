# Sites SDK and CLI

`shinetribe-sites-sdk` provides an async Rust client for the Sites control plane.
Use `SitesClient` to resolve Site identities, handle device sign-in, submit
pushed Git commits, inspect publication jobs, and read transcripts. See the
[Sites CLI contract](../../../docs/contracts/sites.md) for wire behavior.

## Install on macOS or Linux

From the Sites checkout, with the SDK submodule initialized:

```sh
cargo install --locked --path comps/sdk/comps/rust/sites --features cli
```

## Publish from Git

```sh
sites login
sites site resolve www.example.com --json
sites git publish --site "$SITE_ID" --commit "$PUSHED_COMMIT" --follow
sites git status "$JOB_ID" --site "$SITE_ID"
sites git logs "$JOB_ID" --site "$SITE_ID" --follow
sites logout
```

Open the URL printed by `sites login` and enter the device code. The CLI stores
the credential in a private file for the selected origin. Use `--origin` or
`SITES_ORIGIN` to select a different Sites control plane.

Push the commit to the bound Git ref before running `git publish`. The command
uses Git HEAD when `--commit` is omitted. `--follow` streams the transcript and
reports the terminal job status. Add `--json` for machine-readable status.
`git logs --after CURSOR` resumes a transcript. Pass the same
`--idempotency-key` when replaying an uncertain submission. If Sites requires
recent authentication, run `sites login` and replay using the same key.

The Go publishing CLI provides the AWS operator and managed-editor commands.
