# Contributing

Thanks for looking. A few things keep this project honest.

## The rule about numbers

No size, weight or memory figure goes into the README, a skill or a
reference file unless it was measured, and the pull request says how. CI
output counts. "Typically around" does not.

## Running the tests

```
npm test                                                   # onebar
cargo test --manifest-path skills/onemeg/scale/Cargo.toml  # onemeg scale
```

The onemeg tests on Linux need a C compiler (`cc`) for their stand-in apps.

## What makes a good change

- **A wrong number.** If a scale miscounts something, send the smallest
  site or program that shows it. That becomes the test.
- **A missed request.** onebar reads HTML, CSS and module imports. If a
  browser would fetch something on first load that the scale doesn't see,
  that is a bug.
- **A toolkit baseline.** An empty window in a toolkit, built in CI and
  weighed, with the scorecard.
- **A recipe.** A small, complete app that passes its weight class with a
  task, in a language or style the existing one doesn't cover.
- **An old-guard reading.** A program known for staying small, added to
  `scripts/old-guard.sh` with a document and, if its work can be driven
  from a script, a task. The class limits are set from these.

## Refreshing the README's numbers

The comparison table, the old-guard tables, the chart and the scorecard
images come from one CI run. To refresh them:

```
gh run download <run id> --name windows-scorecards --dir scorecards
node scripts/update-readme.mjs scorecards https://github.com/likeBloodMoon/strawweight/actions/runs/<run id>
```

## Dependencies

The scales have none and should stay that way. onebar's scale is one file
that runs on plain Node. onemeg's scale builds with plain `cargo build`.

## Skill text

The `SKILL.md` files are instructions for an agent. Keep them short and
direct, put detail in `references/`, and don't add a rule without a reason
an agent could understand.
