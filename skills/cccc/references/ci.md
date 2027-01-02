# Monitoring complexity in CI

Two independent parts, both for GitHub Actions: a gate that fails when a
function is over the thresholds in `cccc.toml`, and a record of the trend. Agree
on the thresholds with the user first. On another CI system, install a release
binary and run the gate command below; exit code `1` fails the job.

Check the current major version of each action, and pin actions by commit SHA if
the project's other workflows do.

## Gate

[moznion/cccc-action](https://github.com/moznion/cccc-action) installs `cccc`
and, given a `path`, runs it with the project's `cccc.toml`:

```yaml
name: Complexity gate
on: pull_request
permissions:
  contents: read
jobs:
  complexity:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
      - uses: moznion/cccc-action@v1
        with:
          path: src
          args: --format simple --violations
```

Run the same check locally before pushing the workflow:

```sh
cccc --format simple --violations src
```

If it already fails, the gate would block every pull request: raise the limits
or fix those functions first.

The gate also passes when it measures nothing, for example because `exclude`
covers every file. Make sure that the local run does not print
`no matching files found` on stderr.

## Trend

[k1LoW/octocov](https://github.com/k1LoW/octocov) stores the figures of each
commit on the default branch, and comments the difference on pull requests. It
reads them as custom metrics:

```sh
cccc --format json src > cccc.json || [ $? -eq 1 ]
jq -e '{
  key: "code_complexity",
  name: "Code complexity",
  metrics: [
    { key: "function_count", name: "Function count",    value: .summary.function_count },
    { key: "cognitive_max",  name: "Cognitive: max",    value: .summary.cognitive.max },
    { key: "cognitive_p90",  name: "Cognitive: p90",    value: .summary.cognitive.p90 },
    { key: "cognitive_sum",  name: "Cognitive: total",  value: .summary.cognitive.sum },
    { key: "cyclomatic_max", name: "Cyclomatic: max",   value: .summary.cyclomatic.max },
    { key: "cyclomatic_p90", name: "Cyclomatic: p90",   value: .summary.cyclomatic.p90 },
    { key: "parse_error_files", name: "Files with parse errors", value: .summary.parse_error_file_count }
  ]
}' cccc.json > custom_metrics_complexity.json
```

`|| [ $? -eq 1 ]` records the figures even when a function is over a threshold;
failing for that is the gate's job. `jq -e` fails when no file was measured. A
file with parse errors can lose functions, so a lower complexity is no
improvement when the number of those files went up.

In the workflow, install `cccc` by using the action without `path`, and put
those commands in the `run` step:

```yaml
name: Complexity trend
on:
  pull_request:
  push:
    branches: [main] # the repository's default branch
permissions:
  contents: write # to store the reports
  pull-requests: write # to comment
  actions: read
jobs:
  trend:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
      - uses: moznion/cccc-action@v1
      - name: Measure complexity
        run: |
          # the two commands above
      - uses: k1LoW/octocov-action@v1
        with:
          config: .octocov.complexity.yml
        env:
          OCTOCOV_CUSTOM_METRICS_COMPLEXITY: custom_metrics_complexity.json
```

`.octocov.complexity.yml` stores the reports on a branch named `octocov`:

```yaml
# The suffix keeps this comment apart from that of another octocov run,
# such as one for code coverage.
repository: ${GITHUB_REPOSITORY}/complexity
comment:
  if: is_pull_request
summary:
  if: true
report:
  if: github.event_name == 'push' && is_default_branch
  datastores:
    - github://${GITHUB_REPOSITORY}@octocov/complexity-reports
diff:
  datastores:
    - github://${GITHUB_REPOSITORY}@octocov/complexity-reports
```

Pull requests from forks get no comment, because their token is read-only:
octocov skips it without failing the job, and the figures are still in the job
summary. Storing a report does fail without write access, so it is limited to
pushes: a fork's pull request can come from a branch named like the default one.

octocov does not create the `octocov` branch, and the job fails on the default
branch while it is missing. Create it once, for example from the current commit:
`git push origin HEAD:refs/heads/octocov`.

The workflow writes to the repository, so ask the user before adding it or
creating the branch. cccc's own repository has a complete example: its
[workflow](https://github.com/moznion/cccc/blob/main/.github/workflows/complexity.yml)
and [octocov configuration](https://github.com/moznion/cccc/blob/main/.octocov.complexity.yml).

Watch `max` and `p90` rather than the total, which grows with the code base.
