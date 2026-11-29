# Development

Install [Rust](https://rustup.rs) and [just](https://just.systems).
Then:

```sh
just init    # once: installs the book and audit tools, and the Rust target of a Mac
just check   # before a push: the fast checks and the tests you touched
```

The Gate on GitHub runs each check on each pushed commit. CI publishes
this book to GitHub Pages.

The design docs are in the code. Read them in the
[API docs](api/riff_core/index.html).

## Run the checks before a push

Each pushed commit gets one full test run: the Gate on GitHub. The
forge merges only on a Gate pass. So you need no full test run of your
own. Run this command before each push:

```sh
just check
```

It runs the fast checks: `fmt-check`, `lint`, `lint-macos`, `doc`,
`book`, `reqs`, `wrap` and `versions` (see
[Lint for a Mac on Linux](#lint-for-a-mac-on-linux)). Then it runs the
tests of each crate that your change touches, and of each crate that
depends on one of them. It prints one line that says which tests it
runs, and why:

```text
just check runs the tests of riff, riff-core, riff-server: riff-core differs from origin/main, and each crate that depends on a changed crate runs too
```

```mermaid
flowchart TD
    D["just check: the files that differ<br/>from origin/main"] --> F["the fast checks"]
    F --> T{"each file"}
    T -- "in crates/NAME/" --> C["the tests of NAME and of<br/>each crate that depends on it"]
    T -- "another file, for example<br/>Cargo.lock or a page of the book" --> W["the tests of each crate"]
```

To see only the crates, with no check:

```sh
cargo run -q -p hygiene -- crates
```

After the push, see the Gate of your pull request:

```sh
gh pr checks 40
```

### Lint for a Mac on Linux

`just check` lints `riff`, `riff-client` and `riff-core` for a Mac
with Apple silicon too, also on Linux. So code that only Linux uses
fails before the push, not in the job `macOS` of the Gate. An example
is an import that only a test with `cfg(target_os = "linux")` uses.
The lint links nothing, so it needs no Mac. It needs the Rust target
of a Mac. `just init` adds it, and the session image has it. To add it
yourself:

```sh
rustup target add aarch64-apple-darwin
```

To run only the lint for a Mac:

```sh
just lint-macos
```

When the target is missing, the lint fails with this line:

```text
lint-macos: the Rust target aarch64-apple-darwin is missing. Add it: rustup target add aarch64-apple-darwin
```

`deploy/lint-macos.sh` runs `cargo clippy --target aarch64-apple-darwin`
with the flags of `just test-macos`. The build script of `aws-lc-sys`
compiles C, and only a Mac has the C compiler for a Mac. So the script
gives cargo a links override in place of that build script.

## Run the checks that your change can break

```sh
just ci
```

It compares your tree with `origin/main` and runs only the checks that
your change can break. It first prints one line that says which checks
it runs, and why:

```text
just ci runs each check: crates/riff/src/main.rs is not a text file
```

```mermaid
flowchart TD
    D["just ci: the files that differ<br/>from origin/main"] --> T{"Is each file text?"}
    T -- yes --> X["the text checks:<br/>book, reqs, wrap, versions"]
    T -- no --> F["each check: fmt-check, lint, test,<br/>doc, book, reqs, wrap, versions"]
    N["no file differs, or git<br/>cannot compare"] --> F
```

A file is text when it is in `docs/` or `design/`, or when it is a
`.md` file outside `crates/`. The files that differ are the commits of
your branch, the changes that are not committed, and the new files
that are not in git. The text checks build no test and run no clippy.

`just ci` uses the `origin/main` of your clone. To compare with the
newest `main`, fetch first:

```sh
git fetch origin
```

### When a just ci runs already

One `just ci`, `just ci-full` or `just check` runs at a time in a
worktree. Two runs
share the `target` folder, wait for each other, and double the load. A
second run stops at once:

```text
a just ci runs in this worktree already (pid 41230, started 12 min ago); wait for it, or stop it
```

Wait for the first run to end. To see it:

```sh
ps -o pid,etime,args -p 41230
```

To stop it, press Ctrl-C in its terminal, or stop the process:

```sh
kill 41230
```

The run keeps its lock in `target/.riff-ci.lock`, and removes it at
its end. A lock of a process that does not run does not count. Runs in
two worktrees go on at the same time.

## Run each check

To run each check for each change, for example before a release:

```sh
just ci-full
```

It runs `fmt-check`, `lint`, `test`, `doc`, `book`, `reqs`, `wrap` and
`versions`. The Gate on GitHub runs the same checks (see
[How the Gate runs](#how-the-gate-runs)). Tests read the pages of the
book. So a change of only text that passes `just ci` can still fail a
test in the Gate.

## How the Gate runs

The Gate on GitHub runs the checks of `just ci-full` as jobs. The job
`Plan` runs first, for some seconds. Then `Build` and `macOS` start.
The jobs with the tests start when `Build` ends:

| Job | Runs |
|---|---|
| `Plan` | Finds the artifacts of the tree that a run made already, and says what `Build` builds and if the tests run. It compiles nothing. See [Build once for each tree](#build-once-for-each-tree). |
| `Build` | In the session image: `fmt-check`, `reqs`, `wrap`, `versions`, `book`, `lint`, `doc`, the test build and the doc tests. Then the static build, in `rust:CHANNEL-alpine`. |
| `Tests 1/4` to `Tests 4/4` | Part 1 to part 4 of the tests, from the test binaries of `Build`, in the session image. They compile nothing. |
| `Static riff` | Checks the static `riff` and `riff-server` of `Build`: no interpreter, and `riff --version` runs in the session image. Then the release test runs them. See [Run the release test](#run-the-release-test). |
| `macOS` | On a Mac with Apple silicon, the runner `macos-latest` of GitHub: the lint and the tests of `riff`, `riff-client` and `riff-core`, compiled for macOS. It takes nothing from `Build`. |
| `Gate` | Starts when `Plan`, `Build`, the tests and `macOS` ended. It passes only when each of them passed, or when the plan found a pass of the tree and skipped the tests and `macOS`. |

The tests run in a container of the session image, as a session runs
them (see
[Run the tests in the session image](#run-the-tests-in-the-session-image)).

```mermaid
flowchart LR
    P["a push, a pull request<br/>or a merge group"] --> L["Plan: the artifacts<br/>of the tree"]
    L --> B["Build: checks, test build,<br/>doc tests, static build"]
    B --> T["Tests 1/4 … 4/4<br/>no compile"]
    T --> G{"Gate: did each<br/>job pass?"}
    B --> G
    L --> M["macOS: lint and tests<br/>on a Mac"]
    M --> G
    G -- yes --> S["Gate passes"]
    G -- no --> F["Gate fails"]
```

The Gate runs also on the merge group of the merge queue (see
[Merge the pull requests of a wave with a merge queue](#merge-the-pull-requests-of-a-wave-with-a-merge-queue)).

The rules of `main` need only the check `Gate`. So a fail of each job
fails the Gate. While the other jobs run, `gh pr checks` shows no
`Gate`.

A job `Tests I/N` pulls the session image before its tests. When the
pull fails, the job waits 10 seconds and pulls again, up to 3 times.
After 3 failures it says that the pull of the image failed, names the
image, and exits with 1. `just session-test` pulls the same way.

```mermaid
flowchart LR
    A["pull the<br/>session image"] -- works --> T["run the tests"]
    A -- "fails, try 1 or 2" --> W["wait 10 seconds"] --> A
    A -- "fails, try 3" --> F["the job fails and<br/>names the image"]
```

### Run the failed jobs of a run again

A job can fail with no fault of the code, for example when the pull of
the session image failed 3 times. Its log has `Unable to find image` or
`failed to copy`, and no test ran. Change no code then. Run the failed
jobs of the run again. `RUN` is the run ID in the URL of the run (see
`gh pr checks N`):

```sh
gh run rerun RUN --failed
```

The session that fixes a failed check of a wave does the same when the
pull of the image is the only failure (see
[See a pull request that cannot merge](#see-a-pull-request-that-cannot-merge)).

### Build once for each tree

For Linux, CI compiles the code of a tree only in the job `Build`:

- the **test build**: the test binaries of the workspace, with
  `cfg(test)`. The tests cannot run on the release binary.
- the **static build**: the static `riff` and `riff-server`. A pull
  request and a merge group build the profile `dev`, with a cache. The
  first push of the tree to `main` builds the profile `release`, with
  no cache: the release build.

Clippy, rustdoc and the doc tests run in `Build` too, on the same build
folder. No other job of CI compiles a crate of the workspace for Linux
on x86-64. A test part, the static check, the tag and the deploy take
the binaries of `Build`. The job `macOS` compiles `riff`, `riff-client`
and `riff-core` for macOS (see
[Run the tests of the job macOS on a Mac](#run-the-tests-of-the-job-macos-on-a-mac)).
The jobs `macOS riff` and `Linux riff of a Mac` build the files of a
Mac (see [The files of a Mac](#the-files-of-a-mac)).

`Build` and the jobs of a Mac keep their binaries as artifacts, and
`Gate` keeps its pass. The name of an artifact has the git tree of the
commit, `git rev-parse HEAD^{tree}`. The merge queue of `main` tests
the tree of each merge group, and that tree is the commit on `main`. So
a commit of `main` and its merge group have the same tree, and the same
artifacts. Often its pull request has the same tree too, but a push to
`main` takes no artifact of a pull request:

| Artifact | Holds |
|---|---|
| `gate-TREE` | The pass of the Gate of a run that ran the tests and `macOS` on the tree |
| `tests-TREE` | The test binaries, and the manifest that names them |
| `static-dev-TREE` | The static `riff` and `riff-server` of the profile `dev` |
| `static-release-TREE` | The static `riff` and `riff-server` of the profile `release` |
| `macos-riff-TREE` | `riff` and `riff-server` of the profile `release` for a Mac with Apple silicon |
| `mac-session-riff-TREE` | The static Linux riff of the sessions of a Mac |

The job `Plan` asks for the artifacts of the tree first. Each job
builds only what is missing. When `gate-TREE` is there, no test runs
again. The job `Build` of a pull request runs the code of its tree, and
that code did not merge. So a push to `main`, a merge group and a tag
take the artifacts of a tree only from a merge group or a push to
`main`:

```mermaid
flowchart LR
    P["pull request: Build,<br/>tests and macOS"] --> Q{"merge queue<br/>on?"}
    Q -- yes --> G["merge group: Build,<br/>tests and macOS once"]
    G -- "gate-TREE" --> N["push to main: no test,<br/>the release build once"]
    Q -- no --> O["push to main: Build, tests,<br/>macOS and the release build once"]
    N --> M["the commit on main<br/>and its artifacts"]
    O --> M
    M --> S["Static riff and Stage<br/>take the static binaries"]
    M -- "same tree" --> R["tag: the release files,<br/>no build"]
    R --> D["Deploy: image from the static riff-server,<br/>deploy with the static riff"]
    M -- "same tree" --> X["real-session test: the static riff of the commit"]
```

- A pull request builds the test binaries and the profile `dev`, with
  a cache. It builds no release binary.
- A merge group takes no artifact of its pull request. It builds its
  tree and tests it once, as a pull request does, and keeps its
  artifacts and `gate-TREE`.
- A push to `main` takes the artifacts and `gate-TREE` of its merge
  group. It runs no test and no `macOS`. It builds the release of its
  tree once: see
  [The release build of each commit of main](#the-release-build-of-each-commit-of-main).
  `Static riff` and `Stage` run. With no merge queue, or after a push
  by hand, it has no `gate-TREE`: the run also builds and tests as a
  pull request does.
- A tree with the artifacts of a run whose Gate failed has no
  `gate-TREE`. The run takes the test binaries, and runs the tests
  again.
- A tag takes `static-release-TREE`, `macos-riff-TREE` and
  `mac-session-riff-TREE` of the push to `main` of its tree, and
  compiles nothing. The job `Static riff` checks the static binaries,
  and the jobs `Static riff release` and `macOS riff release` add the
  files to the release. When an artifact is not there, for example
  because it expired, the tag builds it as a push to `main` does. A tag
  needs no test binary.
- The jobs `Deploy` and `Stage` build no binary and no `riff`: see
  [Check that the image holds the release binary](#check-that-the-image-holds-the-release-binary).
- A person takes the same binaries for the real-session test: see
  [Take the static riff of CI](#take-the-static-riff-of-ci).

A job keeps its artifacts only after each of its steps passed. A run
gives the artifacts of a tree to another run only when each of these is
true:

- It is a run of the workflow `.github/workflows/ci.yml` on a branch of
  this repository. An artifact of a run on a fork does not count.
- Its job that made the artifact passed: `Gate` for `gate-TREE`,
  `macOS riff` for `macos-riff-TREE`, `Linux riff of a Mac` for
  `mac-session-riff-TREE`, and `Build` for the others.
- It is the run that asks, or the run that asks trusts it:
  - A push to `main`, a merge group, a tag and a run by hand trust only
    a merge group and a push to `main` whose commit has the tree in the
    name of the artifact.
  - A pull request, `just ci-test` and `just real-session` trust a
    merge group, a push to `main`, and a run whose head commit has the
    folders `.github/workflows` and `deploy` and the `justfile` of
    `main`. These files say what each job runs and how it names the
    artifacts.

So while the workflows, the scripts of `deploy` or the `justfile` of a
pull request differ from those of `main`, its artifacts count only for
its own run. Of the runs that give an artifact, the newest artifact
wins.

```mermaid
flowchart LR
    A["a run with the<br/>artifact"] --> W{"ci.yml on a<br/>branch of this<br/>repository?"}
    W -- no --> N["the artifact<br/>does not count"]
    W -- yes --> T{"the run<br/>that asks?"}
    T -- yes --> J{"the job that made<br/>it passed?"}
    T -- no --> K{"who asks?"}
    K -- "push to main, merge group,<br/>tag, run by hand" --> E{"merge group or<br/>push to main, with<br/>the tree of the artifact?"}
    E -- no --> N
    E -- yes --> J
    K -- "pull request, ci-test,<br/>real-session" --> F{"merge group, push<br/>to main, or the workflows,<br/>deploy and justfile of main?"}
    F -- no --> N
    F -- yes --> J
    J -- no --> N
    J -- yes --> C["the artifact counts"]
```

A binary that `Build` made for a pull request has the id of its code.
The squash commit on `main` has the same tree, so its build has the same
id. The time of a build is the time of the last commit that changed the
code. Only the version decides which builds can talk (see
[Builds](how-it-works.md#builds)).

#### The release build of each commit of main

Each commit of `main` gets one release build, and one release test of
its binaries. The push to `main` runs three jobs of the build, each
only when the plan finds no artifact of its name for the tree:

| Job | Builds | Artifact |
|---|---|---|
| `Build` | The static `riff` and `riff-server` for Linux on x86-64, profile `release`, no cache | `static-release-TREE` |
| `macOS riff` | `riff` and `riff-server` for macOS, profile `release`, no cache | `macos-riff-TREE` |
| `Linux riff of a Mac` | The static `riff` for Linux on arm64 | `mac-session-riff-TREE` |

So a second run of the same tree, for example a run again of the push,
builds nothing. Then the job `Static riff` checks the static binaries,
runs the release test on them, and sets the status `riff/release-test`
of the commit (see [Run the release test](#run-the-release-test)). No
test binary runs on the release binaries. At the end of the wave, the
tag of a commit of `main` takes its three artifacts, and compiles
nothing:

```mermaid
flowchart LR
    Q["merge group: tests,<br/>profile dev"] --> M["push to main:<br/>a commit of main"]
    M --> B["Build: static riff,<br/>profile release"]
    M --> MR["macOS riff"]
    M --> LR["Linux riff of a Mac"]
    B --> S["Static riff: the check<br/>and the release test"]
    S --> ST["status riff/release-test<br/>of the commit"]
    B -- "static-release-TREE" --> T["tag of the commit:<br/>no build"]
    MR -- "macos-riff-TREE" --> T
    LR -- "mac-session-riff-TREE" --> T
    T --> R["GitHub release vX.Y.Z"]
```

The jobs of a Mac have `continue-on-error`. When one of them fails, it
keeps no artifact, and the next run of the tree builds it again, for
example the tag.

### See the build id of a checkout

To see the id and the time that a build of your commit gets, run the
script that the image build and the static build use:

```sh
deploy/build-id.sh
```

It prints two lines. Each commit with the same code gives the same
`RIFF_BUILD`:

```text
RIFF_BUILD=422706bd93b5
RIFF_BUILD_TIME=2026-11-06T07:00:05Z
```

### See what Build would build

To see which artifacts exist for the tree of your commit, what `Build`
would build, and if the tests would run, run the script of the job
`Plan`. You need `gh` signed in. `PROFILE` is `dev` or `release`:

```sh
GH_REPO=como-technologies/riff PROFILE=dev deploy/build-plan.sh
```

The plan prints one line `name=value` for each of `tree`, `run_tests`,
`passed_run`, `build_tests`, `tests_run`, `build_static`,
`static_profile`, `static_run`, `build_macos_riff`, `macos_riff_run`,
`build_mac_session_riff` and `mac_session_riff_run`. Its other lines
say why. For a tree whose pull request passed its Gate:

```text
tree=3cb7dddbeb60394627c1d84282741051f80ee960
build-plan: gate-3cb7dddb… is in run 42167961348: the tree passed its Gate, so no test build and no test.
run_tests=false
passed_run=42167961348
build_tests=false
tests_run=
build-plan: static-dev-3cb7dddb… is in run 42167961348: no static build.
build_static=false
static_profile=dev
static_run=42167961348
build_macos_riff=false
macos_riff_run=
build_mac_session_riff=false
mac_session_riff_run=
```

With no `GITHUB_EVENT_NAME`, the plan takes the artifacts that a pull
request takes. A push to `main` and a tag have the event `push`. A push
to `main` wants the profile `release`, and the files of a Mac. To see
its plan:

```sh
GITHUB_EVENT_NAME=push GH_REPO=como-technologies/riff PROFILE=release deploy/build-plan.sh
```

For a commit of `main` whose push made its release build, each
`build_` line says `false`, and each `_run` line names the run of the
push:

```text
build-plan: static-release-3cb7dddb… is in run 42170112233: no static build.
build-plan: macos-riff-3cb7dddb… is in run 42170112233: no build of macos_riff.
build-plan: mac-session-riff-3cb7dddb… is in run 42170112233: no build of mac_session_riff.
```

A tag wants the same, and needs no test binary:

```sh
GITHUB_EVENT_NAME=push GH_REPO=como-technologies/riff PROFILE=release TESTS=false deploy/build-plan.sh
```

### See which run gives an artifact

To see the run whose artifact the plan takes, give the name of the
artifact, for example `tests-TREE`. The script prints the run, or
nothing. For each run whose artifact does not count, it says why:

```sh
GH_REPO=como-technologies/riff deploy/artifact-run.sh tests-TREE
```

```text
artifact-run: tests-27c04e42… of the run 43065681019 does not count: its head commit eaa70cbf… does not have the .github/workflows, the deploy and the justfile of main.
```

### See which run gives an artifact to main

A push to `main`, a merge group and a tag take an artifact only from a
merge group or a push to `main`. To see the run that a push to `main`
or a tag takes, give their event:

```sh
GITHUB_EVENT_NAME=push GH_REPO=como-technologies/riff deploy/artifact-run.sh tests-TREE
```

```text
artifact-run: tests-41d5b2b3… of the run 43074661715 does not count: it is a run of pull_request on worktree-issue-1969, and a run of push takes only a merge group or a push to main.
```

### Keep the actions up to date

Dependabot checks the actions of `.github/workflows` each week
(`.github/dependabot.yml`). When an action has a newer version, it
opens a pull request. Merge it like any other pull request.

### Run one part of the tests

The Gate runs the tests in 4 parts. Each part lists the tests of each
test binary. It runs only the tests whose name falls in its part. The
hash of the name gives the part. `Build` runs the doc tests. So the 4
parts and `Build` together run each test, and a new test moves no
other test.

To run one part on your machine, for example a part that failed on
GitHub:

```sh
just test-part 2/4
```

It first prints one line:

```text
just test-part 2/4 runs 571 of 2280 tests
```

This run builds the tests with cargo, as you do for a change. To run
the part in the session image, as a session runs it:

```sh
just session-test --part 2/4
```

### Run a part from the test binaries of Build

The Gate builds the test binaries one time, in the job `Build`, and
each part runs from them. To do the same in the session image, build
once. This runs the checks of `Build`, the test build and the doc
tests, and packs the test binaries into `target/test-archive`:

```sh
just session-test --build
```

Then run each part from the archive. It compiles nothing:

```sh
just session-test --archive 2/4
```

The first line says that the part runs from the archive:

```text
just test-part 2/4 runs 695 of 2734 tests of the archive
```

On a machine with no container, build and run the same way with the
tools of your machine:

```sh
just test-build
just test-archived 2/4
```

A test binary reads files with the path of the build. So the archive
runs only in a checkout at the path that built it. At another path the
run fails and says so. `just session-test` puts the checkout at
`/var/tmp/riff-ci/riff` in the container, on each machine and in CI. To
run a test of the artifact of a CI run, see [Run a test of the build of
CI](how-it-works.md#run-a-test-of-the-build-of-ci).

### Run the tests of the job macOS on a Mac

The job `macOS` runs the lint and the tests of `riff`, `riff-client`
and `riff-core` on a Mac with Apple silicon. riff does not support a
Mac with Intel. To run the same checks on your Mac, install Rust with
rustup, and `just`. Then run this in your clone:

```sh
just test-macos
```

It needs no podman and no session image. A test that needs Linux, for
example a test of podman, of systemd or of the daemon with its
sessions, does not run on macOS. On macOS, the daemon runs under
launchd, and starts no session yet. A fake `launchctl` stands in for
launchd in the tests.

### Choose the runner of CI

Each job of CI but `macOS` runs on the runner that the repository
variable `RIFF_RUNNER` names. With no variable, the runner is
`ubuntu-latest`: it has 4 cores for a public repository. The job
`macOS` always runs on `macos-latest`. To use a larger runner, set the
variable to the label of that runner. LABEL is the label, for
example the name of a larger runner of your organization:

```sh
gh variable set RIFF_RUNNER --body LABEL
```

The next run uses it. To see the variable:

```sh
gh variable list
```

To use `ubuntu-latest` again:

```sh
gh variable delete RIFF_RUNNER
```

## Run one test many times

A test that fails only on a busy machine has a race: it waits for a
fixed time, or it races with another test thread. To find it, run that
test by its name many times on a busy machine.

A test waits for the fact that it checks, for example a message or a
line in a log, with a generous time limit.

### Run a test on a busy machine

`just stress` builds the test, starts 8 busy loops, and runs the test
50 times. The words after `stress` go to `cargo test`. This example
runs one test of `crates/riff/tests/hosts.rs`:

```sh
just stress -p riff --test all hosts::the_host_reads_no_input
```

Each run prints one line: `pass`, or `FAIL` with the file that holds
its output, in `target/stress`. The last line counts the runs that
passed. The command fails when a run failed. It stops the busy loops at
its end, also on Ctrl-C.

To change the number of runs or of busy loops:

```sh
STRESS_RUNS=20 STRESS_LOAD=16 just stress -p riff --lib device::
```

A busy loop takes one core. On a machine that other people or workers
share, keep the load low, and stop the command when you have the fail.

## Write a test

A test runs `riff` and `riff-server` only through the crate
`isolated`. It waits for the fact that it checks.

### Use a riff-server with a sign-in

An integration test of a command that calls riff-server starts
`common::start_signed()` (in `crates/riff/tests/common/mod.rs`). The
server needs a sign-in. A command that forgets `Api::signed_in` sends
no token, the server refuses it with 401, and the test fails when it
ends, even when the command hides the error.

Sign in the command with `common::sign_in(&server, home, user)`. For a
client in the test process, use `common::api(&server, user, session)`.
The users are `brett` (admin), `mike` (admin) and `bob` (member).

```rust,ignore
let server = common::start_signed().await;
common::sign_in(&server, &home, "brett");
let api = common::api(&server, "mike", Some("a1"));
```

### Write a fake program

A test that runs a fake program, for example a fake `gh` or `podman`,
writes it with `isolated::write_program`. A child process writes the
file. So no child of another test thread holds the file open to
write, and the run cannot fail with `ETXTBSY` ("Text file busy"). To
copy a program, use `isolated::copy_program`, not `std::fs::copy`. To
give a program a new text, write it again with
`isolated::write_program`:

```rust,ignore
let gh = isolated::write_program(bin.join("gh"), "#!/bin/sh\necho '[]'\n");
isolated::write_program(&gh, "#!/bin/sh\necho '[{\"number\": 40}]'\n");
let sleep = isolated::copy_program("/bin/sleep", bin.join("sleep"));
```

The rule holds for each test: an integration test, a unit test and a
doc test. A test of the crate `isolated` reads each file under
`crates/*/tests`, and each `#[cfg(test)]` item and each doc test of a
file under `crates/*/src`. It fails on each line that writes a program
in the test process: a mode 755, a text that starts with `#!`, a write
to a program that the test made with the helper, or a `std::fs::copy`
from or to a file of a program. A file of a program has no extension,
or the extension `sh`. The error names the file and the line. Run it
by its name:

```sh
cargo test -p isolated --test check no_test_writes_a_program_in_the_test_process
```

### Change the answer of a fake program

A fake program often reads its answer from a file, for example the
state of a CI run for a fake `gh`. When riff can run the program while
the test changes the file, write the file with `isolated::write_whole`,
not with `std::fs::write`. `std::fs::write` makes the file empty first:
a program that reads it at that time gets no answer. For the fake `gh`
of the watch of a deploy, an empty state is a run that failed.
`isolated::write_whole` writes a new file in the same folder, and
renames it to the path. So the program reads the old text or the new
text:

```rust,ignore
let state = isolated::write_whole(tmp.join("state"), "running");
isolated::write_whole(&state, "success");
```

### Register a watch again in a test

At the end of a watch, the daemon posts its messages first, and
removes the watch after. A test that sees the message and registers the
same watch again at once can do it before the removal. Then
`Watches::register` keeps the old watch, adds none, and gives
`Registered::Kept`, and the removal leaves no watch. So the test tries
again until it gets `Registered::New`, as `watch_deploy` in
`crates/riff/tests/daemon_hosts.rs` does:

```rust,ignore
until("a new watch of the deploy", || async {
    let registered = Watches::new(dir).register(repo, op(), now_ms()).unwrap();
    (registered == Registered::New).then_some(())
})
.await;
```

### Time a step in a test

A test that runs slow on a busy machine has not failed. So a test does
not compare the wall clock with a tight limit. It measures a
`Span` of the crate `isolated`:

```mermaid
flowchart LR
    W[wall time over the limit] --> C{CPU, IO or memory pressure 10 % or more?}
    C -- yes --> S[slow under load: pass until 60 s]
    C -- no --> F[fail]
```

- To wait for a fact, use `span.within(LIMIT)` in the loop and in its
  assert. For a future, use `isolated::in_time(LIMIT, future)` in
  place of `tokio::time::timeout`.
- To check that a step returns at once, use `span.within(LIMIT)`
  after the step. A low CPU time does not pass a check: a step that
  waits uses no CPU time.
- Each check fails after 60 s (`isolated::HANG`): that is a hang.

```rust,ignore
let span = isolated::Span::start();
while !log().contains("listens on") {
    assert!(span.within(Duration::from_secs(10)), "no open port");
    std::thread::sleep(Duration::from_millis(50));
}
```

When a check passes only because of the load, the test prints one
line `slow under load` with the highest pressure: CPU, IO or memory.
To see it, run the test with its output:

```sh
cargo test -p riff --test all hosts:: -- --nocapture 2>&1 | grep 'slow under load'
```

### End each process of a test

A test can start a process that outlives it: a fake `systemctl`
starts a `riff daemon` in the background, a fake `podman` starts a
`riff relay`, and a fake `gh` can wait. Each command of an `Isolated`
environment has the variable `ISOLATED_DIR`, and each child gets it
too. When the environment drops at the end of the test, it ends each
process with its `ISOLATED_DIR`. The shared environment never drops.
So a test that starts such a process uses an environment of its own,
`Isolated::new()`, not `Isolated::shared()`:

```mermaid
flowchart LR
    T[the test] --> R["riff, with ISOLATED_DIR"]
    R --> S[a fake systemctl]
    S --> D["riff daemon"]
    T -- "the end of the test:<br/>the environment drops" --> K["a SIGKILL to each process<br/>with that ISOLATED_DIR"]
    K --> D
```

A guard test of the binary `all` runs a sample of such tests, and fails
on each process that they left. It names each process with its
command. Add a new test of that kind to the sample in
`crates/riff/tests/leftovers.rs`, and run the guard:

```sh
cargo test -p riff --test all leftovers::
```

## Run the tests of one file

The integration tests of a crate are one test binary, `all`. Each file
of `tests` is a module of `tests/all.rs`. One binary links one time, so
a build writes much less to the disk. To run the tests of one file,
name its module:

```sh
cargo test -p riff --test all chat::
```

Three files of `riff` are test binaries of their own, because their
tests change a thing of the whole process: `back_in` and `join_a_riff`
set the keyring store, and `isolation` listens on the port of the riff
of the machine. Run them by their names:

```sh
cargo test -p riff --test back_in
```

```mermaid
flowchart LR
    A[tests/all.rs] --> M1[mod chat]
    A --> M2[mod hosts]
    A --> M3[mod ...]
    M1 & M2 & M3 --> B[one binary: all]
    K[tests/back_in.rs] --> C[binary: back_in]
    I[tests/isolation.rs] --> D[binary: isolation]
```

### Add a test file

Write the file in `tests` of the crate. Then add its module to
`tests/all.rs` of the crate, for example `mod my_feature;`. The file
reaches the helpers with `use crate::common;`. A test fails when a file
of `tests` is in no test binary. To run that check:

```sh
cargo test -p hygiene --test all test_files::
```

The dev and test builds keep only the line tables of the code of the
workspace, and no debug info for the dependencies. A backtrace still
names the file and the line.

## Build riff from your clone

Do [Start a Riff](start-a-riff.md), with one change: in step 1, build
from your clone. Then the binaries have your changes:

```sh
just install
```

`riff tail` shows the messages of the thread of your repository.

## How riff is built and installed

riff ships as one static binary. The binary has musl in it, so it
needs no shared library. So it runs on each Linux of its CPU, also in
a session image with an older libc, where the daemon runs it as
`riff relay`. A `cargo build` on your machine links the libc of your
machine, and that binary does not start in a session image with an
older libc.

| Where riff comes from | What it is |
|---|---|
| `riff update` on Linux x86-64 | The static `riff` and `riff-server` of the GitHub release. riff checks the SHA-256 of each file against `SHA256SUMS` of the release, and that each one is static. Then it puts them in the bin folder of cargo (`~/.cargo/bin`). |
| `riff update` on a Mac with Apple silicon | The files of a Mac of the GitHub release: `riff` and `riff-server` for macOS, and the static Linux riff of the sessions. See [Update riff on a Mac](#update-riff-on-a-mac). |
| `riff update` on another machine, or for a release with no files for the machine | A build with `cargo install --git` of the release tag, as before. |
| `cargo install`, `just install` | A build that links the libc of your machine. It is not static: `riff init` fails its check of the riff binary, and the riff daemon starts no session with it. Run `riff update` to get the static riff. |
| `just static` | The static `riff` and `riff-server` of your clone, in `target/static`. |

```mermaid
flowchart LR
    P["push to main"] --> J["CI job Build<br/>in rust:CHANNEL-alpine,<br/>profile release, no cache"]
    J -- "artifact static-release-TREE" --> K["CI job Static riff:<br/>check, name the files"]
    T["tag vX.Y.Z, same tree"] --> K
    K -- "riff-x86_64-unknown-linux-musl<br/>riff-server-…, SHA256SUMS" --> R["GitHub release vX.Y.Z"]
    R -- "riff update:<br/>check SHA-256 and ELF" --> B["~/.cargo/bin/riff"]
    B -- "bound at /opt/riff/riff" --> C["session container:<br/>riff relay"]
```

The CI job `Build` builds the static binaries of each pull request and
each merge group, with the profile `dev`. It keeps a cache of the build
and of the downloaded crates, so it compiles only the crates of riff
again. The job `Static riff` checks them. The push of each commit to
`main` builds the profile `release` with no cache, so each release
binary comes from a clean build. The tag of a commit of `main` has the
same tree, so its jobs take those binaries, check them and add them to
the release. They build nothing (see
[Build once for each tree](#build-once-for-each-tree) and
[Make a release](#make-a-release)).

### The files of a Mac

A release also has the files of a Mac with Apple silicon. riff has no
files for a Mac with Intel.

| File | What it is |
|---|---|
| `riff-aarch64-apple-darwin` | `riff` for macOS. |
| `riff-server-aarch64-apple-darwin` | `riff-server` for macOS. |
| `riff-aarch64-unknown-linux-musl` | The static Linux riff that the riff daemon on a Mac binds at `/opt/riff/riff` in each session: a binary of macOS does not run on Linux. |
| `SHA256SUMS-aarch64-apple-darwin` | The SHA-256 of each file above. |

Three jobs of CI make them. For each commit of `main`, the push builds
them once (see
[The release build of each commit of main](#the-release-build-of-each-commit-of-main)).
`macOS riff` builds `riff` and `riff-server` of the profile `release`
on a Mac with Apple silicon, with no cache. `Linux riff of a Mac` runs
`deploy/static/build.sh release` on Linux for arm64, and checks that
the riff is static. For a release tag, `macOS riff release` takes the
files of the tree, waits for the release, as `Static riff release`
does, and adds the files to it, the sums last.

These jobs have `continue-on-error`, and no job of Linux needs them.
So a failed build for the Mac does not stop the files of Linux, the
run of the tag or the deploy. `SHA256SUMS` and each file of Linux stay
as they were. A Mac then finds no files of a Mac in the release, and
`riff update` builds riff with `cargo`.

```mermaid
flowchart LR
    G["push to main"] --> M["macOS riff<br/>on macos-latest"]
    G --> A["Linux riff of a Mac<br/>on ubuntu-24.04-arm"]
    M -- "macos-riff-TREE" --> P["macOS riff release<br/>of the tag vX.Y.Z"]
    A -- "mac-session-riff-TREE" --> P
    P -- "riff-aarch64-apple-darwin, riff-server-…,<br/>riff-aarch64-unknown-linux-musl,<br/>then SHA256SUMS-aarch64-apple-darwin" --> R["GitHub release vX.Y.Z"]
    G --> L["the jobs of Linux"]
    L -- "riff-x86_64-unknown-linux-musl,<br/>riff-server-…, SHA256SUMS" --> R
```

riff has no Developer ID of Apple and no notarization. The linker signs
each binary ad hoc. A file that `riff update` or `curl` downloads has
no quarantine, so macOS runs it. A browser puts the quarantine on a
file, and macOS then refuses it.

### Update riff on a Mac

On a Mac with Apple silicon, `riff update` downloads the files of a
Mac of the release. It checks the SHA-256 of each file against
`SHA256SUMS-aarch64-apple-darwin`, that `riff` and `riff-server` are
binaries of macOS for Apple silicon, and that the Linux riff is
static. Only then does it put `riff`, `riff-server` and
`riff-aarch64-unknown-linux-musl` in `~/.cargo/bin`. When the release
has no files of a Mac, `cargo` builds `riff` and `riff-server`, with no
Linux riff. For the first install, see
[Install riff on a Mac](start-a-riff.md#install-riff-on-a-mac).

```sh
riff update
```

To see that the Linux riff of the sessions is in place, run this. It
names `ARM aarch64` and `static`:

```sh
file ~/.cargo/bin/riff-aarch64-unknown-linux-musl
```

### Build the static riff

`just static` builds the static `riff` and `riff-server` of your clone
in a container of the image `rust:CHANNEL-alpine`, where CHANNEL is the
channel of `rust-toolchain.toml`. It uses podman, else docker. Then it
checks them: each ELF has no interpreter, and `riff --version` runs in
the session image that `riff.toml` pins:

```sh
just static
```

The binaries are in `target/static/release`. The profile `dev` builds
with no optimization, so the build is faster. Its binaries are in
`target/static/debug`:

```sh
just static dev
```

### Run the release test

The release test is a smoke test of the static `riff` and
`riff-server`. It runs the binaries as a person runs them, and runs no
test binary. The job `Static riff` of CI runs it after the check. It
fails at the first step that fails, and names it:

1. `riff --version` and `riff-server --version` run, and name the same
   build. A binary that does not start fails here.
2. `riff-server` starts with no store and no sign-in, on a free port of
   `127.0.0.1`, and serves within 30 seconds.
3. `riff server` finds the same build there, and that it serves.
4. `riff post` puts a message in the thread `smoke`, and `riff read`
   shows it.
5. `riff-server` stops on SIGTERM within 30 seconds, with the exit
   code 0.

Each binary runs with a new home and a clean environment, so the test
reads no setting and no keyring of your machine. To run it on the
binaries of `just static`:

```sh
deploy/static/smoke.sh release
```

For the binaries of `just static dev`:

```sh
deploy/static/smoke.sh dev
```

To run it on the binaries in another folder, name the folder in
`RIFF_STATIC_DIR`, for example the binaries of `cargo build`. The test
needs only bash, so this also works on a Mac:

```sh
RIFF_STATIC_DIR=target/debug deploy/static/smoke.sh dev
```

The last line says that the test passed:

```text
The release test of /home/you/riff/target/static/release passed.
```

### See the release test of a commit

For each push to `main`, and for each tag, the job `Static riff` sets
the status `riff/release-test` of the commit from the release test of
its release binaries: `success` when the check and the release test
passed, else `failure`. Its link is the run. No rule of `main` needs
it. To see it for the newest commit of `main`:

```sh
gh api repos/como-technologies/riff/commits/main/status \
  --jq '.statuses[] | select(.context == "riff/release-test") | "\(.state): \(.description) \(.target_url)"'
```

### Build riff for a check

A check after a merge can need a new build of riff, for example of
the daemon. Build it in the one check clone of the machine,
`~/.cache/riff/check`. The repository needs `[release]` in `riff.toml`
(see [Turn on the release cycle](#turn-on-the-release-cycle)). Run this
command in a clone or a worktree of the repository:

```sh
riff build
```

When the folder is not there, riff clones the `origin` of your folder
into it. Then it fetches `origin`, puts the clone on the default
branch, and runs `just static`. It prints the path of the riff of the
build. A session in a worktree cannot run git steps in the check
clone: Claude Code refuses them. `riff build` is one riff command, so
the session can run it.

Call the riff of the build by its full path:

```sh
~/.cache/riff/check/target/static/release/riff daemon install
```

To use another `just`, give its path:

```sh
riff build --just ~/bin/just
```

### Build riff on another host

The lead builds riff on a host with `--host`, through riff-server. The
daemon of the host builds in its own check clone, and prints the path
of the riff:

```sh
riff build --host thelio
```

Only you in a terminal and your lead can ask. The daemon refuses a
worker.

### Keep the crates of the static build in a folder

The static build keeps the crates that it downloads in the volume
`riff-static-cargo` of podman or docker. To keep them in a folder of
your own, give its absolute path in `RIFF_STATIC_CARGO`. Podman needs
the folder to exist:

```sh
mkdir -p ~/.cache/riff-static-cargo
RIFF_STATIC_CARGO=$HOME/.cache/riff-static-cargo just static dev
```

To see that a binary is static, look for the interpreter. A static
binary has none, so this command prints nothing:

```sh
readelf -lW target/static/release/riff | grep interpreter
```

## Change the session image

riff runs each session in a container from the session image of
the repository. The file `riff.toml` at the root of the repository pins
the image by its digest. A digest names one image, but a tag can move,
so riff refuses a tag. The image of this repository comes from three
folders, each `FROM` the one before it by digest. `riff-base` and
`riff-rust` are the images that other projects build `FROM` too (see
[Build the image of a project](start-a-riff.md#build-the-image-of-a-project)).

```mermaid
flowchart LR
    B["deploy/base/Dockerfile<br/>riff-base"] -- "FROM digest" --> R["deploy/rust/Dockerfile<br/>riff-rust"]
    R -- "FROM digest" --> S["deploy/session/Dockerfile<br/>riff-session"]
    S -- "its digest" --> T["riff.toml of your branch"]
    T -- "the merge" --> M["riff.toml on origin/main"]
    M -- "the merged pin" --> E["each session"]
```

| Folder | Image | What it adds |
|---|---|---|
| `deploy/base/` | `ghcr.io/como-technologies/riff-base` | Debian, `bash`, CA certificates, `git`, `curl`, `procps`, `gh` and `claude`. No language. |
| `deploy/rust/` | `ghcr.io/como-technologies/riff-rust` | The C linker, and the Rust channel of `rust-toolchain.toml` with `rustfmt` and `clippy`. |
| `deploy/session/` | `ghcr.io/como-technologies/riff-session` | What only riff needs: `just`, `mdbook`, `sccache`, `rust-analyzer`, the Rust target of a Mac for `just lint-macos`, D-Bus and the keyring of the tests. |

To see the image that your working tree pins:

```sh
riff image
```

### Only a merged pin counts

The sessions use only the merged pin: the image that `riff.toml` pins
on the default branch of `origin`. riff first asks `origin` for that
branch, fetches it, and sets `origin/HEAD` of the main clone to it: see
[Where the clone of a session lives](how-it-works.md#where-the-clone-of-a-session-lives).
The waves of the daemon, `riff host join`, `riff run`, the start of a
lead and the update steps of the daemon use the merged pin. An edit of
`riff.toml` that is not merged changes no session, also an edit in the
main clone. When `riff.toml` of the main clone pins another image, riff
tells you in one line, and uses the merged pin:

```text
/home/mike/src/riff/riff.toml pins ghcr.io/como-technologies/riff-session@sha256:ff…, but the merged pin of origin/main is ghcr.io/como-technologies/riff-session@sha256:01…. riff uses the merged pin.
```

To see the merged pin:

```sh
git fetch origin
git show origin/HEAD:riff.toml
```

`riff image`, `riff init` and the image of this folder in
`riff update --check` read your working tree. To try the pin of your
branch in one session before the merge, give it to `riff run`:

```sh
riff run issue-12 --image "$(riff image)"
```

When riff cannot ask `origin` and the main clone has no `origin/HEAD`,
riff cannot find the merged pin, and stops. Set `origin/HEAD` in the
main clone:

```sh
git remote set-head origin --auto
```

### Edit and build the images

Change the Dockerfile of the folder that holds the part you change:

- `deploy/session/`: a tool that only riff needs.
- `deploy/rust/`: the Rust channel. When you change
  `rust-toolchain.toml`, also change the line `ARG RUST_CHANNEL` and the
  `--component` flags of `deploy/rust/Dockerfile` and
  `deploy/session/Dockerfile`, in the same commit. A test fails when
  they do not agree.
- `deploy/base/`: a tool that each project needs. Change the version
  of `claude` or `gh` only when riff needs a newer one, or for a fix of
  security. The two lines `ARG CLAUDE_VERSION` and `ARG GH_VERSION` are
  the least versions that riff needs. A daemon tells the lead of each
  project whose image has an older one (see
  [Build the image again for a new riff-base](start-a-riff.md#build-the-image-again-for-a-new-riff-base)).
  A new base reaches all projects, so change it rarely.

Build the image on your machine, and try it. The Dockerfile of a folder
builds `FROM` the digest of the folder before it, so podman pulls that
image from the registry:

```sh
podman build -t localhost/riff-session:test deploy/session
podman run --rm localhost/riff-session:test claude --version
```

### Check the contract of an image

`deploy/contract.sh` checks in a container that an image of riff has
its contract. For `base`: each tool of `riff-base` at its version, and
no language. For `rust`: Rust at the channel of `rust-toolchain.toml`,
with `rustfmt`, `clippy` and a linker that builds a program. The
container runs as a user that is not root, with no network, as a
session does. The workflow runs it on each `riff-base` and `riff-rust`.
To run it on the image that your branch pins:

```sh
deploy/contract.sh base "$(sed -n 's/^FROM //p' deploy/rust/Dockerfile | head -n 1)"
deploy/contract.sh rust "$(sed -n 's/^FROM //p' deploy/session/Dockerfile | head -n 1)"
```

### Pin the new digests

Push your branch and open the pull request. The workflow "Session
image" has one job for each folder, in this order. Each job builds its
image and pushes it to the package of the image, with the tag `tree-ID`.
ID is the git tree of the folder. A folder that did not change has its
image already, so its job builds nothing. Before a job builds, it checks
that the `FROM` of its Dockerfile pins the digest of the job before it.
When it does not, the job fails, and its error gives the new `FROM`
line. The last job fails when `riff.toml` pins another digest than the
image of `deploy/session/`. To see the errors and the summaries, find
the run, and show it:

```sh
gh run list --workflow session-image.yml --branch "$(git branch --show-current)" --limit 1
gh run view RUN_ID
```

Fix the first error, push, and read the next one. A change of
`deploy/session/` alone needs only the pin in `riff.toml`. A change of
`deploy/rust/` also needs the `FROM` of `deploy/session/`, and a change
of `deploy/base/` also needs the `FROM` of `deploy/rust/`. For example,
the `FROM` of `deploy/session/`:

```sh
sed -i "s|^FROM .*|FROM ghcr.io/como-technologies/riff-rust@sha256:DIGEST|" deploy/session/Dockerfile
git add deploy/session/Dockerfile
git commit -m "Pin the riff-rust of the session image"
git push
```

Write the last line in `riff.toml`. Commit it, and push:

```sh
git add riff.toml
git commit -m "Pin the session image"
git push
```

The workflow runs again. The registry has the images of the folders
now, so the jobs build nothing and pass. The packages are public, as the
repository is. Check that podman pulls the image by its digest, with no
sign-in:

```sh
podman pull "$(riff image)"
```

The workflow builds the image of a folder one time only. To build it
again, for example for new Debian packages, change a line of the
Dockerfile, for example a version.

### Release the images

The workflow "Release images" runs on each release tag. It reads the
`riff-base` in the `FROM` of `deploy/rust/Dockerfile` and the
`riff-rust` in the `FROM` of `deploy/session/Dockerfile`, as the
release pins them. First it checks with an anonymous pull that both
packages are public. If a package is private, the job fails and names
the page of its settings: make the package public there, and run the job
again. Then the job adds the tags `X.Y.Z`, the version of the release,
and `latest` to the two images, and adds their digests to the notes of
the GitHub release under the heading "Images". A project pins a digest,
so the tags are for people.

```mermaid
flowchart LR
    T["the release tag vX.Y.Z"] --> P["both packages public?<br/>an anonymous pull"]
    P -- yes --> G["tags X.Y.Z and latest<br/>on the two digests"]
    G --> N["the digests in the notes<br/>of the GitHub release"]
    P -- no --> F["the job fails:<br/>make the package public"]
```

### Run the tests in the session image

A session runs the tests of riff in its container, not on your
machine. So a test can pass on your machine and fail in a session.
`just session-test` runs the tests of `crates/riff` in a container of
the image that `riff.toml` pins, as a session runs them: with an init
process, as your user, with a home of its own, and with 4 CPUs and
8 GB: a runner of the Gate has 4 CPUs. A session gets the caps of its
host, 8 CPUs and 8 GB by default (see
[Set the caps of a container](#set-the-caps-of-a-container)). It uses
podman, else docker. With docker, it gives your user an entry in the
passwd and group files of the container, as podman does. The build
goes to `target/session`:

```sh
just session-test
```

To run one test, give its name:

```sh
just session-test run::riff_lead_start_runs_the_lead_with_a_terminal_and_attaches_to_it
```

The job `Build` of the Gate builds the tests of the workspace in the
session image, and the jobs `Tests 1/4` to `Tests 4/4` run them there,
for each pull request (see [How the Gate runs](#how-the-gate-runs)).
When you pin a new digest, they run the tests in the new image. To run
one part of them, see
[Run one part of the tests](#run-one-part-of-the-tests).

A session container with the token of an App has a git config and a
sign-in of `gh`: five `GIT_CONFIG_*` keys and a `GH_CONFIG_DIR` with
the sign-in of the bot. The tests clear them. The helper crate
`isolated` gives each `riff` of a test no `GIT_CONFIG_*` key and an
empty `GH_CONFIG_DIR`. A test that sets its own git config in the test
process clears the keys first. So `just check` passes in a session
container. `just test` and `just check` give each test run the same
five keys, and the sign-in of a test bot in
`crates/isolated/session-gh`, on your machine and on the Gate too. Its
token is not real. So a test that depends on them fails on your
machine, not only in a session:

```mermaid
flowchart LR
    J["just test:<br/>the git config and the gh sign-in<br/>of a session container"] --> T["the test process"]
    T -- "isolated: no GIT_CONFIG_*,<br/>an empty GH_CONFIG_DIR" --> R["the riff of the test:<br/>no git config, gh off"]
```

To see the variables of each test run:

```sh
just --evaluate test_env
```

## Set the env and the volumes of a session

riff sets no variable and no volume of a language or a tool in a
session. The repository gives them in `riff.toml`: the table
`[session.env]` for variables, and the table `[session.volumes]` for
named volumes. The key of a volume is its name, and its value is the
path in the container. `$HOME` in a value or in a path is the home of
the person. See [Where the env of a session comes
from](how-it-works.md#where-the-env-of-a-session-comes-from).

This is the build cache of riff in its own `riff.toml`: the cargo home,
sccache with a most size of 40G, and one volume for each. Without it, a
Rust session has no sccache and no cargo cache:

```toml
[session.env]
CARGO_HOME = "$HOME/.cargo"
SCCACHE_DIR = "$HOME/.cache/sccache"
SCCACHE_CACHE_SIZE = "40G"
RUSTC_WRAPPER = "sccache"
SCCACHE_IDLE_TIMEOUT = "0"
SCCACHE_IGNORE_SERVER_IO_ERROR = "1"

[session.volumes]
riff-cargo = "$HOME/.cargo"
riff-sccache = "$HOME/.cache/sccache"
```

The image must have the tool: `RUSTC_WRAPPER = "sccache"` needs sccache
in the image. A project of another language names its own variables and
volumes, for example `npm_config_cache = "$HOME/.npm"` and the volume
`my-npm = "$HOME/.npm"`. A volume is bound with write, and all sessions
of the host that name it share it. The value of a variable is in the
command line of podman: put no secret in `riff.toml`.

riff refuses a `riff.toml` that it cannot keep:

- A variable that riff sets itself: `HOME`, `USER`, `LOGNAME`,
  `GH_CONFIG_DIR`, `CLAUDE_CONFIG_DIR`, `CLAUDE_CODE_OAUTH_TOKEN`, and
  each name that starts with `GIT_CONFIG_` or `RIFF_`.
- `GH_TOKEN` and `GITHUB_TOKEN`: no session gets a token of GitHub in a
  variable. Each session gets the token of a GitHub App of the riff in
  the folder of `GH_CONFIG_DIR`.
- `ANTHROPIC_MODEL`: see
  [Set the model of the sessions](#set-the-model-of-the-sessions).
- A volume name that podman could read as a path. A name starts with a
  letter or a digit, and has letters, digits, `_`, `.` and `-`.
- A path that is not absolute, or that has a colon or a comma.

The error names the key and the file. To check your working tree, run
`riff image`. It prints the image, or the error:

```sh
riff image
```

Only the merged `riff.toml` counts, as for the image (see [Only a merged
pin counts](#only-a-merged-pin-counts)). Merge your change with a pull
request. A new session reads it at its start, and a session that runs
keeps its env. `riff run --image` changes the image only: the env and
the volumes still come from the merged file. To see what the sessions
get:

```sh
git fetch origin
git show origin/HEAD:riff.toml
```

### The folders of the home above a volume

Before the start of each container, riff makes each folder between
`$HOME` and each volume or bind under it, owned by the session user. For
the volume `riff-sccache = "$HOME/.cache/sccache"`, that folder is
`~/.cache`. riff also makes `~/.cache`, `~/.local`, `~/.local/share` and
`~/.local/state` in each session. Each of these folders is a tmpfs of
its own, in memory, as the home is. So a tool of the session makes its
own folder in them, with no `XDG_CACHE_HOME` and no `XDG_STATE_HOME`.
Each holds 1 GiB at most: see [The home of a session is in
memory](how-it-works.md#the-home-of-a-session-is-in-memory).
riff makes no folder in a volume: the folders in it belong to the
volume.

To see the owner of each folder, run this in a session:

```sh
ls -ld ~/.cache ~/.local ~/.local/share ~/.local/state
```

## Set the model of the sessions

riff starts the lead, each work item and each verify of a repository
with `claude --model MODEL`. The model comes from the key `model` in the
table `[session]` of `riff.toml`. With no key, the model is `opus`. The
`riff.toml` of riff has this line:

```toml
[session]
model = "opus"
```

A model is a name that `claude --model` takes: an alias, for example
`opus`, `sonnet` or `haiku`, or a full name, for example
`claude-opus-5-5`. riff refuses a model that is empty, that has a space,
or that starts with `-`. The error names the key and the file. To check
your working tree, run `riff image`.

`[session.env]` cannot set the model: the key `model` in `[session]` is
its only place. riff refuses `ANTHROPIC_MODEL` in `[session.env]`. The
error names the key and the file, and says what to write in its place:

```text
riff.toml: [session.env] ANTHROPIC_MODEL: riff sets the model itself, with claude --model. Put model = "opus" in [session]
```

To move the model, remove the line of `ANTHROPIC_MODEL` from
`[session.env]`, and put its value in the key `model` of `[session]`, as
above.

Only the merged `riff.toml` counts, as for the image. Merge your change
with a pull request. A new session reads the model at its start. A
session that runs keeps its model: in the lead, use `/model` to change
it. `riff run` shows the model of the session in its line
`start: model claude-opus-5-5, permission mode auto`. To see the models
that did the work of an issue, with the tokens of each claim:

```sh
riff usage 12
```

## Start the riff daemon

The riff daemon owns the containers of `riff run` on your machine. On
Linux, the systemd user unit `riff.service` runs it. On a Mac, the
launchd agent `io.github.como-technologies.riff` runs it, and it starts
no session yet (see
[Install the daemon on a Mac](#install-the-daemon-on-a-mac)). `riff run`
asks the daemon to run each session. See
[Sessions in containers](how-it-works.md#sessions-in-containers) for
the picture.

```mermaid
flowchart LR
    subgraph M["your machine"]
        R["riff run issue-12"] -- "control socket" --> D["riff daemon<br/>riff.service"]
        D -- "podman run" --> C
        subgraph C["container riff-issue-12-ID8"]
            L["riff relay"] --> K["claude -p"]
        end
        L -- "/run/riff/riff.sock:<br/>its own socket" --> D
    end
```

The daemon gives each container a socket of its own, at
`/run/riff/riff.sock`. The socket tells the daemon which session asks.
No container sees the socket of another session, or the control
socket. The sockets are in `~/.local/share/riff/daemon`.

The daemon also gives each container your riff binary, with no write.
`riff relay` is the entrypoint of the container. It starts `claude`
with the riff tools, gives `claude` its input, and sends each event of
`claude` to the daemon on the socket.

Your riff binary must be static, because a session image can have an
older libc than your machine. Before each start, the daemon reads the
binary. When it is not static, the daemon starts no container, and
its error names `riff update`. See
[Get the static riff](start-a-riff.md#get-the-static-riff).

The daemon keeps no state of the riff, and has no key of its own.
riff-server holds the claims, the messages and the wakes of its
sessions. The old riff of peers kept its state in
`~/.local/share/riff/daemon`. The daemon does not read, change or
delete it: see
[What the old riff of peers left on a machine](#what-the-old-riff-of-peers-left-on-a-machine).

### Install the daemon

`riff init` installs the daemon at the first run (see
[Get ready to run an item](#get-ready-to-run-an-item)). It keeps a
daemon that runs. To install the daemon again, run this command in a
shell that finds `podman`:

```sh
riff daemon install
```

It writes the unit `~/.config/systemd/user/riff.service`, enables it,
and starts it. The unit gets the `PATH` of your shell, so the daemon
finds the same `podman`. After each update of riff, run the command
again: it starts the daemon again with the new riff.

#### When the daemon starts

On a machine with a desktop, the daemon starts after the desktop of
each login. Before the desktop, the keyring cannot show its unlock
prompt. On a machine with no desktop, for example a server or WSL2,
the daemon starts with the user manager of systemd.

```mermaid
flowchart LR
    L["your login"] --> U["the user manager of systemd"]
    U -- "no desktop" --> D["riff daemon"]
    L --> G["your desktop:<br/>graphical-session.target"]
    G -- "a desktop" --> D
```

`riff daemon install` looks for the desktop when you run it: the
desktop is there when `graphical-session.target` is active. So run it
in a terminal of your desktop, not over `ssh`. To see when the daemon
starts:

```sh
systemctl --user is-active graphical-session.target
grep -E '^(After|WantedBy)=' ~/.config/systemd/user/riff.service
```

On a desktop, the first command says `active`, and the unit has
`After=graphical-session.target` and
`WantedBy=graphical-session.target`. A unit on a desktop with only
`WantedBy=default.target` is from an older install: run `riff daemon
install` again at the desktop. It moves the start of the daemon.

#### Install the daemon on a Mac

On a Mac with Apple silicon, launchd runs the daemon. Run these
commands in Terminal, as the person who is signed in to the Mac:

```sh
riff daemon install
riff daemon status
tail -f ~/Library/Logs/riff/daemon.log
```

`riff daemon install` writes the agent
`~/Library/LaunchAgents/io.github.como-technologies.riff.plist`. Then
it loads the agent in the domain `gui/UID` of your login with
`launchctl bootstrap`, and launchd starts the daemon. launchd starts
it again at each login, and after a failure. The agent gets the
`PATH` of your shell. The daemon writes its log to
`~/Library/Logs/riff/daemon.log`.

```mermaid
flowchart LR
    I["riff daemon install"] -- "writes" --> P["the plist in<br/>~/Library/LaunchAgents"]
    I -- "launchctl bootstrap gui/UID" --> L["launchd"]
    L -- "RunAtLoad, and at each login" --> D["riff daemon"]
    D -- "stdout and stderr" --> G["~/Library/Logs/riff/daemon.log"]
    D -. "a start of a session" .-> N["an error: no session on a Mac yet"]
```

riff keeps its files in the same folders as on Linux: the daemon is in
`~/.local/share/riff/daemon`. The path of a socket on macOS has at most
103 bytes. When a folder is too long for a socket, the daemon stops,
and its error names the path and the limit.

The daemon on a Mac starts no session yet. Each start of a session
fails, and says that the sessions on a Mac come with
[#1649](https://github.com/como-technologies/riff/issues/1649).
`riff daemon install`, `riff daemon status`, `riff daemon restart` and
`riff daemon uninstall` work.

To see the agent as launchd has it:

```sh
launchctl print gui/$(id -u)/io.github.como-technologies.riff
```

### See the daemon

```sh
riff daemon status
```

It shows the process ID, the build and the sessions of the daemon. It
also shows the limit of the host and the free disk, with a folder on
that disk:

```text
Disk: 47 GB free of 915 GB, at /home/mike/.local/share/riff/daemon. The floor is 20 GB.
```

Below the floor, the daemon starts no session, and the line says so:
see [Set the floor of free disk](#set-the-floor-of-free-disk).
Just after a start or a restart, the daemon does not listen yet: while
systemd says that the unit is active, riff tries again for 5 s. When
no daemon answers, it shows the state of the unit, and exits with 1.
On a Mac, the state comes from `launchctl print`, in the same words:
`active`, `activating`, `failed` or `inactive`. To follow the log of
the daemon on Linux:

```sh
journalctl --user -u riff -f
```

On a Mac:

```sh
tail -f ~/Library/Logs/riff/daemon.log
```

To read its last lines, also from the lead, see
[Read the log of the daemon](#read-the-log-of-the-daemon).

#### When riff cannot read the answer of the daemon

The daemon can run another riff than your terminal, for example just
after an update. Then `riff daemon status` and `riff ps` can get an
answer that they cannot read. They say that the daemon runs, name the
two builds and the step, and exit with 1:

```text
The riff daemon runs, but this riff cannot read its answer: invalid type: string "724", expected u32. The riff daemon runs the build 3.2.0 929605821e54 2026-09-27T22:03:01Z, and this riff is the build 3.3.0 7213825ab1c2 2026-09-28T20:10:44Z. The daemon starts again on the new riff when it runs no session. Start it at once: riff daemon restart. See its log: journalctl --user -u riff
```

| The daemon runs | The step |
|---|---|
| an older build | wait for its new start after its last session, or start it at once with `riff daemon restart` |
| a newer build | run the riff of the daemon, or update your riff with `riff update` |
| the same build | a fault of riff: file an issue with the line |
| no build that riff can read | read its build in its log: the daemon names it at its start |

The daemon runs, so `riff daemon install` does not repair it. To see
the build of your riff:

```sh
riff --version
```

`riff daemon status` and `riff ps` wait at most 20 seconds for each
answer of the daemon, on the host and in a container. This includes
the status that gives the build of the daemon when its first answer
names none. A daemon that takes the connection and gives no answer in
that time, for example a daemon that waits for a lock, counts as a
daemon that does not answer. riff says so, shows the state of the unit
and exits with 1:

```text
The riff daemon gave no answer in 20 s.
The unit riff.service is active. Start it: riff daemon install. See its log: journalctl --user -u riff
```

When the unit is active, read the log of the daemon, and start it
again: see [Restart or stop the daemon](#restart-or-stop-the-daemon).
In a container, riff shows only the first line.

```mermaid
flowchart LR
    S["riff daemon status<br/>riff ps"] --> A{"the daemon answers<br/>in 20 s?"}
    A -- "yes, and riff reads it" --> OK["the status"]
    A -- "yes, and riff cannot read it" --> B["the daemon runs:<br/>the two builds and the step"]
    A -- no --> U["the state of the unit:<br/>Start it: riff daemon install"]
```

### Read the log file of the daemon

On a busy host, the journal can drop old lines in a few hours. So on
Linux, the daemon also writes each line of its log to a file of its
own, with the time in UTC first:

```sh
less ~/.local/share/riff/daemon/daemon.log
```

When the file has 10 MB, the daemon moves it to `daemon.log.1` and
starts a new file. So the two files hold the last 10 to 20 MB of lines.
The file is in the folder of the daemon: `riff daemon status` shows the
folder.

### Read the log of the daemon

`riff daemon log` prints the newest lines of the two log files, with
the time in UTC first:

```sh
riff daemon log --since 02:12 --grep issue-12
```

| Flag | The lines that show |
|---|---|
| `--since TIME` | The lines at or after TIME. A time of the day, for example `02:12`, is in your local time: the last 02:12 before now. A date and a time has its zone, for example `2026-11-14T07:12Z`. |
| `--grep TEXT` | The lines that have TEXT. With more than one `--grep`, the lines that have one of the texts. |
| `--lines N` | At most N lines, the newest ones. See [See more lines of the log of the daemon](#see-more-lines-of-the-log-of-the-daemon). |

riff reads the files itself, so it works also while the daemon is down.
It takes these secrets out of each line first. So `--grep` finds no
part of them:

- a token of GitHub and a key of Anthropic;
- the rest of the line after the word `Bearer`, and after the `=` of a
  `NAME=` when NAME has the text `TOKEN`, `KEY`, `SECRET` or `PASSWORD`
  in any place and in any case: `{"env":"DB_PASSWORD=a b"} x` shows as
  `{"env":"DB_PASSWORD=[secret]`;
- the secrets in the environment of riff, and in the sign-in file of
  claude;
- the token of `riff claude-token`;
- each value of the `env` and the `headers` of the MCP servers of the
  host (`riff daemon mcp add`).

riff finds each secret of this list on the line as the daemon wrote
it. Then it puts one `[secret]` in place of each run of secrets. So a
secret goes whole, also when another rule finds a part of it. For
example, with the MCP value `sessionid=8f2kq9x7ab; csrftoken=Zt0k3n`,
the line `Cookie: sessionid=8f2kq9x7ab; csrftoken=Zt0k3n` shows as
`Cookie: [secret]`.

When riff cannot read the file of the MCP servers, it shows no line:
fix the file, or remove it. When riff cannot read the OS keyring, it
shows no line too: unlock the keyring. On a Mac, launchd writes the log
of the daemon: `riff daemon log` names that file.

### See more lines of the log of the daemon

`riff daemon log` shows at most 200 lines, the newest ones. When more
lines match, its first line says how many. Ask for up to 2000 lines:

```sh
riff daemon log --lines 2000 --grep issue-12
```

A line shows with at most 1000 characters: a longer line ends with `…`.
`--grep` looks in the whole line, also after the cut. The lines of one
answer have at most 768 KiB as JSON text. So the answer of another host
fits in one post on riff-server. When the lines have more bytes, the
oldest lines go first. In JSON, a `"`, a `\` or a control character
has more bytes than in the log.

### Find an older line of the log of the daemon

At 2000 lines, or at 768 KiB, a larger `--lines` shows no more lines.
The first line then names the limit, for example:

```text
riff daemon log: 1603 older lines match too, but one answer holds at most 768 KiB of lines. Ask for fewer with --since or --grep.
```

Ask for fewer lines: give the text of the line that you look for to
`--grep`. In `"` or `'`, a text can have spaces:

```sh
riff daemon log --lines 2000 --grep "claims issue-12"
```

### Read the log of the daemon from the lead

The lead runs in a container. It cannot read the journal or the log
files of a host. It asks the daemon of the host with `--host`:

```sh
riff daemon log --host thelio --since 02:12 --grep issue-12
```

The daemon of thelio reads its own log files, takes each secret out,
and replies through riff-server, as for `riff daemon status --host`.
With no `--host`, the daemon of the host of the lead answers on the
socket of the lead. In the container of the lead, a time of the day is
in the time zone of the container. Give the zone to be sure, for
example `--since 2026-11-14T07:12Z`. Only you in a terminal and your
lead in this repository can use `--host`. The daemon of HOST refuses
each other session, for example a worker.

```mermaid
sequenceDiagram
    participant L as riff daemon log in the lead
    participant S as riff-server
    participant D as riff daemon on thelio
    L->>S: daemon log --since 2026-11-14T07:12:00Z --grep issue-12
    S->>D: wake: the direct message
    D->>D: read daemon.log.1 and daemon.log, take each secret out
    D->>S: a direct note to the lead: the lines
    S-->>L: riff prints the lines
```

### See the riff processes of this host

```sh
riff ps
```

It shows the riff processes of this host as a tree. Use it to find the
process behind a caller of `riff daemon status`. For example, a `watch`
that runs `riff wave list` each second uses the GitHub limit, and
`riff daemon status` names only the caller `waves`.

```text
Daemon:
  812  3d  riff daemon
Containers:
  riff-issue-12-1a2b3c4d  work item  issue-12  session 1a2b3c4d-0000-4000-8000-000000000000
    1  10m  /opt/riff/riff relay -- claude -p
    └─ 14  9m  claude -p
       └─ 90  5s  riff pr wait  GitHub, last hour: 2 calls, 2 points
Outside a container:
  3001  2h  watch -n 1 riff wave list
  └─ 3002  1s  riff wave list  GitHub, last hour: 12 calls, 24 points
```

Each line has the process ID, the run time and the command line. riff
cuts the command line to the width of your terminal. It cuts nothing
when you send the output to a pipe.

- **Daemon** is the riff daemon.
- **Containers** lists each session container: its name, its kind
  (lead, work item or verify), its session ID and the processes in it.
  The process IDs are those in the container. A container with more
  than 60 processes shows the first 60. The daemon asks podman for the
  list of each container at the same time. When podman gives no list
  in 5 s, the container shows why, and the others show.
- **Outside a container** lists each riff command on the host, for
  example `riff`, `riff top` or `riff wave list`. Each shows its
  parents up to the first process that is not riff, for example
  `watch`, a shell or `tmux`.

A process that called GitHub shows its calls and its GraphQL points of
the last hour. See
[See how the daemon uses the GitHub limit](#see-how-the-daemon-uses-the-github-limit)
for the points. A process that ended shows no more.

```mermaid
flowchart LR
    H["riff ps on the host"] -- "control socket" --> D["riff daemon"]
    L["riff ps in the container of the lead"] -- "socket of the session" --> D
    D -- "reads /proc" --> P["riff processes outside a container"]
    D -- "podman top" --> C["processes of each container"]
    D -- "the count of the gh calls" --> G["calls on each process"]
```

The daemon reads the processes of your own user, so `riff ps` works in
the container of the lead too. A session that is not the lead gets a
refusal: the answer holds command lines of the host.

When no daemon answers, `riff ps` says so, shows the state of the unit
and exits with 1. Start the daemon with `riff daemon install`. For how
long riff waits, and for a daemon that runs and gives an answer that
riff cannot read, see
[When riff cannot read the answer of the daemon](#when-riff-cannot-read-the-answer-of-the-daemon).

### Restart or stop the daemon

```sh
systemctl --user restart riff
systemctl --user stop riff
```

On a Mac, the first command starts the daemon again, and the second
stops it until `riff daemon install` or your next login:

```sh
launchctl kickstart -k gui/$(id -u)/io.github.como-technologies.riff
launchctl bootout gui/$(id -u)/io.github.como-technologies.riff
```

launchd reads the plist only when it loads the agent. So a new start
for a new riff, for example by `riff daemon restart`, unloads and loads
the agent: `launchctl bootout`, then `launchctl bootstrap`.

A stop or a restart of the daemon stops no container. conmon, the
monitor of podman, holds each container. While the daemon is away,
`riff relay` keeps `claude` running and keeps its events. A new daemon
takes up each session that runs, and the relay sends it the kept
events. No event is lost. Each container also keeps its network:
`pasta`, the network process of podman, runs in a scope of systemd of
its own, not in the cgroup of `riff.service`.

An update of riff is the one case where riff stops a container for you:
it starts an idle lead again on the new riff. See
[The lead starts again on the new riff](how-it-works.md#the-lead-starts-again-on-the-new-riff).

`riff run` says that the daemon went away, and waits up to 10 minutes
for a new daemon. Then it shows the session again from the next event.
When no daemon comes back in that time, `riff run` says so, and
releases the item. The session runs on.

### Check that a session keeps its network

The test starts a container from a unit of systemd, as the daemon does.
It stops the unit, and looks up `api.anthropic.com` in the container.
It needs rootless podman, the manager of systemd for your user, the
session image of this repository and a DNS. Else it says `skip:` and
why:

```sh
cargo test -p riff --test all network:: -- --nocapture
```

### Fix a session that lost its network

A container that an older riff started has `pasta` in the cgroup of
`riff.service`. A start of the daemon again ends `pasta`, and the
container runs on with no network: `claude` cannot reach its API, and
`gh` and `git` fail.

A new daemon looks at each container that it takes up. It looks up
`api.anthropic.com` in the container, and waits 15 s at most. riff does
the rest for a worker, and tells you about a lead:

```mermaid
flowchart TD
    T["the daemon takes up a session"] --> L{"the container reaches the network?"}
    L -- yes --> K["nothing to do"]
    L -- no --> W{"a lead?"}
    W -- no --> F["the daemon frees the item and stops the container: the wave starts the item again"]
    W -- yes --> C["one line in riff chat and in riff daemon status"]
```

A worker or a verify with no network needs nothing from you. For a
lead, the line says what to do. `riff daemon status` shows it as long as
the lead runs:

```text
The lead of como-technologies/riff lost its network at the restart of the daemon: run podman stop riff-lead-como-technologies-riff, then riff lead start, then /resume.
```

Stop the container of the lead, and start the lead again in a terminal
with no session. Use the name `riff-lead-OWNER-REPO` of your
repository:

```sh
podman stop riff-lead-como-technologies-riff
riff lead start
```

In the new lead, `/resume` finds the old conversation. The notes of the
lead stay.

### Uninstall the daemon

```sh
riff daemon uninstall
```

It stops and disables the unit `riff.service`, deletes the unit file
that `riff daemon install` wrote, and reloads systemd. Each container
runs on: conmon holds it. The folder of the daemon,
`~/.local/share/riff/daemon`, stays. When no unit is
installed, the command says so. To use the daemon again, run
`riff daemon install`.

On a Mac, the command unloads the agent with `launchctl bootout`, and
deletes its plist in `~/Library/LaunchAgents`. The log of the daemon
stays.

### Run the daemon in a terminal

With `RIFF_HOME` or `RIFF_DATA` set, `riff daemon install` installs
nothing, and `riff daemon uninstall` removes nothing.
`RIFF_HOME`. `RIFF_DATA` moves only the data folder of riff: the folder
of the daemon and the session folders. Your settings and your secrets
stay where they are. The real-session test sets it (see
[When a riff daemon runs already](#when-a-riff-daemon-runs-already)).
Run the daemon of that folder in a terminal:

```sh
riff daemon
```

Press Ctrl-C to stop it. Its containers run on.

### What the old riff of peers left on a machine

The old riff of peers made state on each machine. The daemon does not
read, change or delete it. DIR is the folder of the daemon: `daemon`
in the data folder of riff.

| The state | Where it is |
|---|---|
| The key of the daemon | The secret `daemon-key DIR` in the OS keyring |
| The records and the riffs of the daemon | The folder `state` in DIR, and each folder `state.lost-MS` beside it |
| The invites | `invites.json` in DIR |
| The main clones of the claims | `forges.json` in DIR |
| The claims of `--peers` | The refs `refs/riff/claims/ITEM` on GitHub |

## Run one item in a container

`riff run ITEM` does one work item in a rootless podman container. It
claims the item, wakes the lead and releases the item. The riff
daemon runs the container. The container does the work: `claude -p` in a
clone of its own in the container, with your sign-in of `claude`: see
[Where the clone of a session lives](how-it-works.md#where-the-clone-of-a-session-lives).
For git and `gh`, the session gets a token of a GitHub App of the riff,
never your token: see
[Who acts on GitHub for each role](how-it-works.md#who-acts-on-github-for-each-role).

```mermaid
flowchart LR
    subgraph M["your machine"]
        R["riff run issue-12"] -- "run the session" --> D["riff daemon"]
        D -- "podman run" --> C
        L[("the objects of the main clone, origin-refs: no write")] --- C
        subgraph C["container riff-issue-12-ID8"]
            Y["riff relay: the clone, a volume"] --> K["claude -p"]
        end
        Y -- "the events, the riff tools" --> D
    end
    R -- "claim, verify request, release" --> S["riff-server"]
    K -- "push, pull request" --> G["GitHub"]
```

### Get ready to run an item

1. Use Linux: `riff run` starts nothing on another OS. Install podman,
   and run `riff init` in your clone (see
   [Get this machine ready](start-a-riff.md#get-this-machine-ready)). It
   checks rootless podman, starts the riff daemon and gets the
   session image. With no daemon, `riff run` stops before the claim:

   ```sh
   riff init
   ```

2. Sign in to `gh`:

   ```sh
   gh auth status
   ```

   Then give the sessions a sign-in of `claude`: see
   [Give the container sessions a long-lived sign-in of claude](#give-the-container-sessions-a-long-lived-sign-in-of-claude).

### Give the container sessions a long-lived sign-in of claude

Do this one time on each machine that runs the riff daemon. First get
a long-lived token of `claude`. It opens the browser: sign in there.
It prints the token:

```sh
claude setup-token
```

Then give the token to riff, in a terminal on the same machine. Paste
the token, and press Enter. riff shows no echo:

```sh
riff claude-token
```

riff keeps the token in the OS keyring, under the name
`claude setup-token`, and in no file. The token goes to no riff-server,
no message, no log and no clone. An agent session cannot run `riff
claude-token`: it refuses when stdin is not a terminal.

```mermaid
flowchart LR
    P["claude setup-token"] -->|"paste"| R["riff claude-token"]
    R --> F[("OS keyring")]
    F --> D["riff daemon"]
    D -->|"-e CLAUDE_CODE_OAUTH_TOKEN"| C["each new container session"]
```

The daemon gives each new container session the token in
`CLAUDE_CODE_OAUTH_TOKEN`. podman gets only the name of the variable.
With a token, a session starts also when the sign-in of `claude` on
the machine ends soon.

With no token, the daemon binds your `~/.claude/.credentials.json`
into each container with no write. A container cannot refresh that
sign-in, so the daemon starts no session while it has less than 60
minutes left. See
[When the sign-in of claude ends soon](#when-the-sign-in-of-claude-ends-soon).

To see whether a token is set:

```sh
riff daemon status
```

It shows `claude token: set.`, `claude token: not set.` with the step,
`claude token: refused.` or `claude token: keyring locked.`. The part
`Hosts` of `riff who` shows `claude token set`, `not set`, `refused`
or `keyring locked` for each host. riff never
shows the value.

When `claude` refuses the token, because it ended or you revoked it,
the session fails with the words `claude refused the token of riff
claude-token`. The daemon starts no new session, and your lead gets one
message. Run `claude setup-token` and `riff claude-token` again. The
wave starts the work by itself at its next look.

### A locked keyring stops the sessions of the daemon

The daemon reads the token from the OS keyring at each container
start. When the keyring is locked, or does not answer, the daemon
starts no session. It does not use the sign-in of `claude` on the
machine. Your lead gets one message. Unlock the keyring at the desktop
(`gh` uses the same keyring, so `gh` stops too). The wave starts the
work by itself at its next look. Check it:

```sh
riff daemon status
```

It shows `claude token: keyring locked.` until the keyring answers.
The daemon asks for no unlock prompt: see
[At a login with a security key](#at-a-login-with-a-security-key).
When the keyring does not answer at all, see
[When the keyring does not answer](#when-the-keyring-does-not-answer).

### Run an item

In your clone of the repository:

```sh
riff run issue-12
```

### Run an item with a local image

To try a change of the image, build it (see
[Edit and build the image](#edit-and-build-the-image)), and give it
with `--image`:

```sh
riff run issue-12 --image localhost/riff-session:test
```

### Run an item with no GitHub

A session gets a token of a GitHub App of the riff, never your token.
A riff with no sign-in, for example the riff of the real-session test,
gives no such token. Then run an item that needs no GitHub with
`--no-github`:

```sh
riff run issue-12 --no-github
```

The daemon asks riff-server for no token. The container gets no
`GH_TOKEN` and no `hosts.yml`, so `gh`, `git fetch` and `git push` do
not work there. For the clone of such a session, see
[Where the clone of a session lives](how-it-works.md#where-the-clone-of-a-session-lives).
When an earlier session pushed the branch of the item, `riff run` also
fetches that branch from `origin` into your clone before the start,
with your git, and the session goes on from it. When that fetch fails,
no session starts. The start text holds the body of the issue. The
session commits on its branch, and pushes nothing. `riff whoami` in the
session shows `github   none`. Its clone goes with its container, so
when `claude` ends, `riff relay` writes the commits of the branch in a
bundle: `out/worktree-issue-12.bundle` in the folder of the session.

The session can write the folder `out/`, so `riff run` trusts no file
there. It opens the bundle with no link, and reads its first line: that
of a git bundle. It copies at most 1 GiB to `worktree-issue-12.bundle`
in the folder of the session, where no session writes. Then it runs
`git bundle unbundle` on the copy in your clone, into a folder of
objects that goes after: git checks the commits that the bundle needs,
and each object in it. Your clone gets no object. `riff run` takes the
bundle also when the branch has an open pull request, and then it
sends the verify request too, as for each session. Then it names the
copy and the commands that push the branch. Run them in your clone:

```sh
git fetch origin
git fetch ~/.local/share/riff/sessions/issue-12-ID8/worktree-issue-12.bundle worktree-issue-12
git push origin FETCH_HEAD:refs/heads/worktree-issue-12
```

With no bundle, the session made no commit that `origin` does not
have, and `riff run` says so. When the relay cannot write the bundle,
the session ends with 1. When the file in `out/` is no git bundle, for
example a link or a `gitdir:` file, or has more than 1 GiB, `riff run`
runs no git on it, says why, and ends with 1. When git refuses the
copy, for example a bundle that is cut, `riff run` says why, and ends
with 1.

```mermaid
flowchart LR
    R["riff run issue-12 --no-github"] --> F["your clone: git fetch origin main worktree-issue-12"]
    F --> D["the daemon: no token, no GH_TOKEN"]
    D --> C["the session commits on worktree-issue-12"]
    C --> B["riff relay: out/worktree-issue-12.bundle"]
    B --> T["riff run: the copy worktree-issue-12.bundle, with its checks"]
    T --> P["you, in your clone: git fetch COPY, git push"]
```

In the container of the lead, `riff run` takes no `--no-github`.

### Run an item from the container of the lead

The lead runs `riff run` in its container too. The container has no
control socket of the daemon and no main clone of the host. So the lead
asks the daemon through the socket of its session (see
[Start the lead](#start-the-lead)). In the container of the lead, run:

```sh
riff run issue-12
```

The daemon runs the item as a job of the wave of the repository: it
does the steps of [What riff run does](#what-riff-run-does), in the
room of the limit of the host. `riff run` answers at once and shows no
event. See the session with `riff daemon status`.

```mermaid
sequenceDiagram
    participant L as riff run issue-12 (lead container)
    participant D as riff daemon (host)
    participant S as riff-server
    L->>D: run issue-12 (socket of the session)
    D-->>L: asked
    D->>S: claim, as a new worker session
    D->>D: wait for room, run the container: the session clones there
    D->>S: verify request to the lead, release
```

- Only the lead can ask. The daemon refuses a worker.
- `--image` works only on the host. The daemon takes the image that the
  repository pins.
- The daemon must know the repository: run `riff host join` in the
  clone on the host, or let a lead run there.
- When the job does not start, for example when a hold keeps the item,
  the riff is paused, or a fact of the host fails, the lead gets a
  message with the reason. The item stays free.

### What riff run does

First, riff asks the daemon for the image: the daemon pulls it when
it must. riff checks the sign-in of `gh` and of `claude`, and the wave
of the issue. A failed check takes no claim. Then riff does these
steps:

1. It starts a worker session, and claims the item.
2. It looks for the branch `worktree-ITEM` on `origin` from your
   clone, and makes no clone: the session clones in its container
   from your clone, and fetches `origin` with its token. When `origin`
   has the branch, the session goes on from it. See
   [Where the clone of a session lives](how-it-works.md#where-the-clone-of-a-session-lives).
3. It asks the daemon to run the session. When the host has no room,
   the start waits: see
   [Set the limit of the host](#set-the-limit-of-the-host). In the
   container, `riff relay` makes the clone, then starts `claude -p`
   with the riff tools. riff shows
   each event: the text, each tool call, each tool that failed, each
   call that the rules refused, the push, the end of the turn, and the
   background tasks that `claude` waits for after it. The session
   pushes the branch and opens the pull request. The session acts on
   GitHub with a token of the session App. With no such token, no
   container starts, and riff says the fix: see
   [Repair riff with claude on the host](how-it-works.md#repair-riff-with-claude-on-the-host).
4. It finds the pull request of the branch, and sends a verify request
   to your lead. It sends none when the issue has the label
   `no-verify`, or when a lead holds `verify-ITEM`, and it says why
   (see
   [Keep the verify of an item from the workers](how-it-works.md#keep-the-verify-of-an-item-from-the-workers)).
5. It releases the item, and ends the session.

When riff-server does not answer in steps 4 and 5, for example while
a new instance of the server starts, riff tries again for up to 10
minutes. You see `(waits for riff-server…)`. The session keeps its
claim while riff waits.

To stop the wait, press Ctrl-C. A SIGTERM does the same. riff sends no
more step, says which steps it did not send, and ends with the exit
code 1. riff-server frees the claim when the session stops:

```text
riff run stopped at a signal. It did not send the verify request, the release, the end of the session. riff-server frees the claim of issue-12 when the session stops.
```

The folder of the session is
`~/.local/share/riff/sessions/ITEM-ID8`. It holds the Claude folder of
the session and its `events.jsonl`, with each event and no secret: the
daemon writes it. It holds the file `repo`, with the repository of the
session, and `origin-refs`, with the branches of `origin` of your clone
at the start: riff writes both before the start. With `--no-github`, it
also holds `out/` and the copy of the bundle. The clone of the session
is in its container only: see
[Where the clone of a session lives](how-it-works.md#where-the-clone-of-a-session-lives).
The folder stays until the work of the branch is over.
Then the daemon removes the folder: see
[Remove the folders of old sessions](#remove-the-folders-of-old-sessions).

### Stop a session

Press Ctrl-C. riff asks the daemon to stop the container with
`podman stop`, and releases the item. The branch keeps the work that
the session pushed.

A second Ctrl-C while the container stops also stops the end steps:
riff sends no verify request and no release, as in
[What riff run does](#what-riff-run-does).

### When a session stays up after its result

`claude -p` does not end while one of its background tasks runs, for
example a Monitor or a command in the background. The end of each task
starts a new turn. So a session can stay up after the end of its turn.
`riff run` then shows each task that `claude` waits for:

```text
end: success, 12 turns, 640 s, 1.20 USD
wait: claude waits for 1 background task: wait for just check
```

The start text tells the session to stop each background task before
its last reply. When the session gives no event for 30 minutes after
its result, the daemon stops its container, and `riff run` says why.
Then `riff run` sends the verify request and releases the item, as
after each other end. The limit is longer than the longest check of a
session: a `just ci` can take 15 minutes.

To see what a session waits for from another terminal, show its
events. To end the wait earlier, stop the session (see
[Stop a session](#stop-a-session)).

```sh
riff daemon events riff-issue-12-1a2b3c4d
```

### See the events of a session

`riff run` shows each event of its session. To see a session from
another terminal, find the name of its container, and show its
events:

```sh
riff daemon status
riff daemon events riff-issue-12-1a2b3c4d
```

`riff daemon events` shows each event from the start of the session,
and each new event until the session ends. It also shows the lines of
the daemon, for example why it stops the session. Press Ctrl-C to stop
the view: the session goes on. The file `events.jsonl` in the folder
of the session also has each event, with no secret.

The daemon keeps the end of a session for 5 minutes. In that time,
`riff daemon events` shows the events and the end of a session that
ended.

Your lead can run `riff daemon events` in its container, with the same
command and the same lines. The riff daemon of the host answers on the
socket of the lead: you do not have to do a step on the host. Only the
lead can: the daemon refuses each other session. To see the events of a
session on another host, add `--host` (see [See a session on another
host](#see-a-session-on-another-host)).

#### See the events in the TUI

The Session log of the Reports tab of the TUI shows the same lines,
with the same code. Run riff with no command, select a worker in the
Sessions tab, and press `Enter`:

```sh
riff
```

- The Session log follows the session while it shows, up to the end
  of the session. It keeps the last 2000 lines.
- The window follows the end. Press `↑` to scroll up, and `End` or `G`
  to follow the end again.
- Under 80 columns or 24 rows, `Enter` first shows the detail of the
  session on the whole screen. Press `Enter` there for its log.
- A worker on another host of yours works too: the TUI asks the
  daemon of that host through riff-server, as `--host` does.
- When the session ended, `r` shows its events again from the start.

### Remove the folders of old sessions

The folder of a session holds the transcripts of `claude` in
`claude/`, the event log `events.jsonl` and some small files. The
clone of the session goes with its container. A folder of an older
riff also holds a clone with its `target`: often some GB. At the end of
a session, the daemon removes the build of such a clone: see
[The build of a session that ended](#the-build-of-a-session-that-ended).
The daemon removes the folder of each session that does not run when
the work of its branch is over. It removes the clone in the folder of a
work session when its work is on `origin`. It does this at its start,
then each 10 minutes, also when no wave runs. You do not have to do a
step.

The daemon runs no git in the folder of a session: a session can write
the git config of a clone, and a git config can name a program that
git runs. So the sweep decides from facts that no session can write:

- The file `repo` of the folder: the repository of the session. riff
  writes it before the start. The container does not see it.
- The file `head` of the folder: the last commit of the clone. At the
  end of `claude`, git reads it in the container, and the daemon
  writes the file. When the clone has a change of a tracked file that
  the session did not commit, there is no file `head`.
- GitHub: the pull requests of the branch `worktree-ITEM`, the state of
  the issue, and whether the branch holds the commit of `head`.
- The age of the folder: the time since the last change of the folder
  and of its `events.jsonl`.

```mermaid
flowchart TD
    F["the folder of a session that does not run"] --> A{"a change in the last 30 days?"}
    A -- "no" --> D["the daemon removes the folder"]
    A -- "yes" --> R{"the file repo"}
    R -- "none" --> W["the folder stays, and riff says why"]
    R -- "OWNER/REPO" --> P{"the branch worktree-ITEM"}
    P -- "an open pull request" --> H{"a work session, and the branch<br/>holds the commit of its file head?"}
    H -- "yes" --> C["the daemon removes the clone:<br/>claude/ and events.jsonl stay"]
    H -- "no" --> K["the folder stays"]
    P -- "a merged or a closed pull request" --> D
    P -- "no pull request" --> I{"the issue"}
    I -- "open" --> H
    I -- "closed" --> D
```

While `riff run` runs, its folder stays, also while its start waits
for room. A verify session has the fate of the branch of its item.
After the end of a session, the folder stays until the daemon did each
step after the end, for example the report of a verify.

The daemon asks GitHub with `gh`. When `gh` gives no answer in 30
seconds, the daemon stops it and keeps the folder. The next sweep
tries again.

To remove the folders now, for example when the disk is full:

```sh
riff daemon sweep
```

It prints each folder and each clone that the daemon removed, with the
reason:

```text
riff removed the folder /home/mike/.local/share/riff/sessions/issue-735-7788e301: the pull request #738 closed with no merge.
```

### The clone of a session that pushed its work

A folder of an older riff can hold the clone of its session. Each
round of fixes and each rebase of a pull request is a new session with
a folder of its own. The daemon removes the clone of such a folder soon
after the end of its session: when the branch `worktree-issue-N` on
`origin` is at the last commit of the clone, or after it. It does not
wait for the merge. The transcripts in `claude/`, the event log
`events.jsonl` and the small files of the folder stay. They go with the
folder when the pull request merges or closes, or after 30 days with
no change. The folder of a verify pushes no work, so its clone stays
until the pull request merges or closes. To run the sweep now:

```sh
riff daemon sweep
```

```text
riff removed the clone of the folder /home/mike/.local/share/riff/sessions/issue-735-7788e301: its last commit 1a2b3c4 is on the branch worktree-issue-735 of origin. Its transcripts and its event log stay.
```

### The build of a session that ended

The build of a session is in its clone, so it goes with its container.
A folder of an older riff can hold a clone with its build folder
`clone/target`: often 9 to 18 GB. At the end of each work session and
each verify, the daemon removes that build folder, before the steps
after the end. The clone, the transcripts and the event log stay. The
lead keeps its build. To see each build that the daemon removed:

```sh
riff daemon log --grep "riff removed the build"
```

```text
2026-11-15T19:12:40Z riff removed the build /home/mike/.local/share/riff/sessions/issue-735-7788e301/clone/target of the container riff-issue-735-7788e301: its session ended. The clone stays.
```

### Where the work of a removed folder goes

A folder holds no clone of its session: the clone is in the container
(see
[Where the clone of a session lives](how-it-works.md#where-the-clone-of-a-session-lives)).
riff pushes nothing from a session. Each session pushes its own work,
as WIP commits when it must stop. Only the folder of a session with no
GitHub holds work: the copy of its bundle, until the folder goes. See
[Run an item with no GitHub](#run-an-item-with-no-github).

The daemon deletes each old branch `riff-kept/*` of `origin` after 30
days: an older riff pushed the work of removed folders there. It posts
one note to the lead with each branch that it deleted.

### Get back the work of a clone of an older riff

A folder of an older riff can hold the clone of its session. While the
clone is there, fetch its work into a clone of your own. Do not run
git in the clone of the session on your machine: its git
config can name a program. A fetch from it runs no program of its
config only with a git that has the fixes of May 2024: 2.45.1 or later,
or in an older line 2.39.4, 2.40.2, 2.41.1, 2.42.2, 2.43.4 or 2.44.1 or
later. `riff init` checks it: see
[Get a git with the fixes of May 2024](start-a-riff.md#get-a-git-with-the-fixes-of-may-2024).
A riff command that runs git refuses in that folder, and says why.

```sh
git -C ~/src/riff fetch ~/.local/share/riff/sessions/issue-735-7788e301/clone worktree-issue-735
git -C ~/src/riff log FETCH_HEAD --not origin/main
git -C ~/src/riff switch -c rescue FETCH_HEAD
```

A file that the session did not commit is a plain file in the clone:
copy it with `cp`.

### When a folder stays

The daemon keeps a folder when `gh` gives no answer, and when the
folder has no file `repo`, for example a folder of an older riff.
`riff daemon sweep` prints each such folder with the reason, and the
next sweep tries again:

```text
riff kept the folder /home/mike/.local/share/riff/sessions/issue-735-7788e301: it has no file repo, so riff does not know its repository. It goes after 30 days with no change, or remove it with riff daemon sweep --remove issue-735-7788e301 --force.
```

### Remove one folder on purpose

To remove one folder of an ended session now, give its name:

```sh
riff daemon sweep --remove issue-1136-5fcf04cb
```

riff removes the folder when the pull request of its work merged. A
clone of an older riff in the folder goes with it, with its work that
is not on `origin`. When the work is not on a merged branch, riff keeps
the folder and says so. To lose that work on purpose:

```sh
riff daemon sweep --remove issue-1136-5fcf04cb --force
```

riff never removes the folder of a session that runs. Only that
folder counts, with its ID: the folder of an ended session of an item
that runs again can go. For example, `issue-1136-5fcf04cb` ended, and
`issue-1136-9a8b7c6d` runs now: riff removes `issue-1136-5fcf04cb`,
and refuses `issue-1136-9a8b7c6d`. To see which session of an item
runs:

```sh
riff daemon status
```

For a folder on another host, add `--host thelio`.

### Remove only the clone of a folder

A folder of an older riff can hold the clone of its session, with most
of the size of the folder. To remove only the clone, with its build,
and keep the transcripts in `claude/` and the event log
`events.jsonl`, add `--clone-only`:

```sh
riff daemon sweep --remove issue-1136-5fcf04cb --clone-only
```

The checks are the same as in
[Remove one folder on purpose](#remove-one-folder-on-purpose): with no
`--force`, the pull request of its work must have merged. The work of
the clone that is not on `origin` goes with the clone. To lose that
work on purpose, for example when you know that the session pushed it:

```sh
riff daemon sweep --remove issue-1136-5fcf04cb --force --clone-only
```

```text
riff removed the clone of the folder /home/mike/.local/share/riff/sessions/issue-1136-5fcf04cb: the person gave --force. Its transcripts and its event log stay.
```

The rest of the folder goes as before: when the pull request merges or
closes, or after 30 days with no change.

### What the container gets

- An empty volume for the clone of the session, on the disk: the
  session clones there, and the volume goes with the container. No
  folder of your machine with a git tree has write.
- The objects of your main clone, and the list of the branches of its
  `origin`, with no write: see
  [Where the clone of a session lives](how-it-works.md#where-the-clone-of-a-session-lives).
- For a session with no GitHub, the folder `out/` of the folder of the
  session, with write: the bundle of its branch goes there.
- Your `~/.gitconfig`, with no write. No `~/.config/gh`.
- The token of a GitHub App of the riff for the session, in the folder
  `gh` of the session with no write, and `GH_CONFIG_DIR`. git gets it
  from `gh auth git-credential`. See
  [Who acts on GitHub for each role](how-it-works.md#who-acts-on-github-for-each-role).
- Never your token of `gh`: no `GH_TOKEN`. With no token of an App, no
  worker and no verify starts, and the lead starts with no token on
  GitHub. See
  [Repair riff with claude on the host](how-it-works.md#repair-riff-with-claude-on-the-host).
- With the token of an App, the author of each commit: `user.name` and
  `user.email` of the bot in `GIT_CONFIG_*`. They win over your
  `~/.gitconfig`. See
  [Find the commits of a session](#find-the-commits-of-a-session).
- A Claude folder of its own. `claude` runs in the auto permission
  mode.
- The token of `riff claude-token` in `CLAUDE_CODE_OAUTH_TOKEN`, by
  name only. With no token, your sign-in file of `claude` with no
  write.
- The first-run answers of `claude` in the `.claude.json` of that
  Claude folder: the onboarding, your theme from `~/.claude.json`, and
  the trust of the clone. So a takeover asks no first-run question. See
  [Take over a session](#take-over-a-session).
- The setting `includeCoAuthoredBy: false` in the `settings.json` of
  that Claude folder. `claude` adds no attribution line, so the
  trailers end each commit and each pull request body. riff does not
  read your own Claude settings.
- The setting `"tui": "default"` in the same `settings.json`. `claude`
  draws with its classic renderer, and takes no mouse. So you select
  text in the terminal of a takeover or of the lead as in a plain
  terminal. A `tui` that is there stays.
- The permission rules of the steps of a session in the same
  `settings.json`, for example `Bash(gh issue view *)` and
  `Bash(gh pr create *)`. So the auto mode check does not refuse a step
  of the start text. The lead in a container gets them at each start.
- The auto mode settings of riff in the same `settings.json`: no
  dialog of `/auto-mode-setup`, and the places of riff work. See "The
  auto mode settings of a session" in [How it
  works](how-it-works.md#the-auto-mode-settings-of-a-session).
- A home of its own in memory. Each other write goes when the
  container ends.
- The env and the volumes that `riff.toml` names, for example the build
  cache. riff sets none of its own. See [Set the env and the volumes of
  a session](#set-the-env-and-the-volumes-of-a-session).
- The caps of the host: `--cpus` and `--memory`. The defaults are 8
  CPUs and 8 GB. See
  [Set the caps of a container](#set-the-caps-of-a-container).
- The lowest CPU priority: nice 19, and the CPU weight 1 in
  `riff.slice`. See
  [The priority of a session](#the-priority-of-a-session).
- The folder of its own socket of the daemon at `/run/riff`, with no
  write, and `RIFF_SOCKET=/run/riff/riff.sock`.
- Your riff binary at `/opt/riff/riff`, with no write. Its
  `riff relay` is the entrypoint of the container. So the riff in a
  session is the riff of your machine.
- The riff tools that talk, through the relay: `whoami`, `who`,
  `threads`, `read`, `post`, `tell`, `status` and `blocked`. They act
  on your riff-server as the worker session of `riff run` or of the
  wave, which holds the item: see
  [The riff tools of a session](#the-riff-tools-of-a-session). The
  session gets no tool that acts on your machine or on a claim: riff
  refuses `claim`, `release`, `leave`, `move` and the tools of the
  lead. `riff run` or the daemon does the claim, the release and the
  verify request.
- The other MCP servers that you chose for the sessions of the host.
  See
  [Choose the MCP servers of the container sessions](#choose-the-mcp-servers-of-the-container-sessions).

A commit of the session has the bot of its GitHub App as its author,
no signature, and a `Riff-Session:` trailer. See
[Find the commits of a session](#find-the-commits-of-a-session). The
table of what sessions share is in
[What sessions share](how-it-works.md#what-sessions-share).

### Find the commits of a session

Each commit of a session in a container has the bot of the GitHub App
of its role as its author and its committer, for example
`riff-como-technologies[bot]`. The email is the noreply address of the
bot, for example
`1101+riff-como-technologies[bot]@users.noreply.github.com`. So GitHub
links the commit to the App. The trailer `Riff-Session:` of each commit
names the session. A session of `riff run --no-github` has no bot: its
commits keep your git identity of `~/.gitconfig`.

The squash merge makes one commit on `main`. The body of a session ends
with two trailers: `Riff-Session:` with the session ID, and
`Co-authored-by:` with your account on GitHub. `riff verify pass` gives
the squash message to the auto-merge: the title and the body of the
pull request, with the trailers as the last paragraph. See
[The squash message of a pass](how-it-works.md#the-squash-message-of-a-pass).
So GitHub shows you as a co-author of the commit on `main`.

```mermaid
flowchart LR
    B["a commit on the branch<br/>author: riff-como-technologies[bot]<br/>Riff-Session: 21c026a1-…"] --> P["the pull request of the session<br/>by riff-como-technologies[bot]"]
    P -- "riff verify pass: the squash message" --> M["the commit on main<br/>Riff-Session: 21c026a1-…<br/>Co-authored-by: you"]
```

To find the commits of one session on its branch, search for its
trailer with the start of its session ID, for example the 8 characters
at the end of the name of its container, `riff-issue-12-21c026a1`.
`riff who --long` shows the whole ID:

```sh
git log --grep 'Riff-Session: 21c026a1' origin/worktree-issue-12
```

To find the commit on `main` of the same session:

```sh
git log --grep 'Riff-Session: 21c026a1' origin/main
```

To find the commits of each session on a branch, search by the name of
the bot. With `-F`, git reads the name as plain text, not as a
pattern:

```sh
git log -F --author='riff-como-technologies[bot]' origin/worktree-issue-12
```

### The riff tools of a session

The riff tools of a session of the daemon act on the riff-server of
the session. Each session of `riff run`, of a wave and
of a lead has your riff-server. So the lead of the project
sees each post of a session, and `riff relay watch` of that session
wakes on a message of riff-server.

```mermaid
flowchart LR
    S["a session of the daemon: post, read, tell, status"] --> D["the riff daemon"]
    D -- "as the worker session of the item" --> R["your riff-server: the lead of the project sees it"]
    R -- "a message to the session" --> W["riff relay watch of that session wakes"]
```

### Choose the MCP servers of the container sessions

Each container session of the host loads only the `riff` MCP server.
To give each new session one more server, name a server of your Claude
Code config. `claude mcp list` shows the names. Run `add` in a clone
of the repository: riff looks for the program of a stdio server in the
session image of that repository, and refuses the server when the
image does not have it. A server with a URL needs no program.

```sh
riff daemon mcp add docs
```

To see the servers:

```sh
riff daemon mcp
```

To take a server away:

```sh
riff daemon mcp remove docs
```

`riff` always stays. riff copies the config of the server into
`mcp.json` in the folder of the daemon, which only you can read. After
a change of the server in your Claude Code config, add it again. A
session that runs keeps its servers. `riff daemon status` shows the
list. For the secrets that riff hides in the events, see
[The secrets in the events of a session](how-it-works.md#the-secrets-in-the-events-of-a-session).

```mermaid
flowchart LR
    C["your Claude Code config"] -- "riff daemon mcp add NAME" --> F[("mcp.json")]
    F -- "each new session" --> D["the riff daemon"]
    D --> R["riff relay: claude gets riff and NAME"]
```

## Let riff run the wave

The riff daemon can run the current wave of a repository with no
person. It starts one session for each free item of the wave, and one
for each pull request that waits for a verify. Each session does one
item in a container of its own, as `riff run` does, and ends. A verify
is a session too. No session waits idle.

```mermaid
flowchart LR
    subgraph M["your machine"]
        D["riff daemon"] -- "room? a look at the wave" --> D
        D -- "podman run" --> B["container: issue-12"]
        D -- "podman run" --> V["container: verify of issue-9"]
    end
    D -- "claim, verify request, result, release" --> S["riff-server"]
    D -- "free work, full check, report" --> G["GitHub"]
    B -- "push, pull request" --> G
```

### Run the wave

Get ready as for `riff run` (see
[Get ready to run an item](#get-ready-to-run-an-item)). Then, in your
clone of the repository:

```sh
riff host join
```

`riff host join` gives this host the part workers in the repository:
the daemon serves the repository and runs its wave. First riff asks
riff-server whether the repository is a project that allows this host.
When it is not, `riff host join` names the fix, and asks the daemon
nothing (see
[A wave and a lead only for a project](how-it-works.md#a-wave-and-a-lead-only-for-a-project)).
Then the daemon must have the session image that the repository pins.
It pulls the image when it is not on the machine. When podman does not
run, or the pull fails, `riff host join` says why, and the daemon runs
no wave.

The wave reads the default branch of the repository from GitHub. Below,
`main` is that branch, also when it has another name (see
[Use any default branch](start-a-riff.md#use-any-default-branch)).

The daemon keeps the wave, also over its own restart and over an
update, until you run `riff host leave` (see
[Stop the wave](#stop-the-wave)). The rollout of your lead starts
no wave for you on a host that never joined: see
[Let the rollout of the lead run the wave](#let-the-rollout-of-the-lead-run-the-wave).

The wave starts no session while the repository has no live lead: see
[The wave waits for its lead](how-it-works.md#the-wave-waits-for-its-lead).

To run the wave on another host of yours too, with no login there:

```sh
riff host join --host thelio
```

See [Add a host to the wave](#add-a-host-to-the-wave).

The daemon also looks at the forge for the wave, each minute while the
wave has work or a session (see
[See how the daemon uses the GitHub limit](#see-how-the-daemon-uses-the-github-limit)).
It tells your lead when a pull request stops (see
[When a pull request stops](how-it-works.md#when-a-pull-request-stops))
or when `main` breaks (see
[When main breaks](how-it-works.md#when-main-breaks)).
When the wave runs on more hosts, see
[Know which notices come from each host](#know-which-notices-come-from-each-host).

A pull request with auto-merge on can get a conflict with `main` when
`main` moves. Then it cannot merge, also after its verify passed. The
wave starts a build session for its item. The session rebases the
branch on `main`, resolves the conflict, runs `just check`, and pushes
to the same pull request. Then a new Gate runs, and a new session
verifies the new commit. The wave starts no verify of a commit with a
conflict. Of the pull requests whose heads conflict, only the next of
the order of the verifies gets its rebase (see
[The order of the verifies of a wave](how-it-works.md#the-order-of-the-verifies-of-a-wave)).
A pull request whose head conflicts only with `main` waits for no
other: its rebase starts at once.

A verify waits until GitHub knows that the pull request has no
conflict. After a push, and after `main` moves, GitHub does not know it
for a short time: it gives the state `UNKNOWN`. The wave starts no
verify at that look. At the next look GitHub gives `MERGEABLE`, and the
verify starts, or it gives `CONFLICTING`, and the rebase starts.

```mermaid
flowchart LR
    C["pull request: auto-merge on, a conflict"] --> R["a session rebases the branch"]
    R -- "push" --> V["a new Gate, then a new verify"]
    R -- "no push" --> L["a note, then one message to your lead"]
    U["GitHub gives UNKNOWN"] -- "next look: MERGEABLE" --> W["the verify"]
    U -- "next look: CONFLICTING" --> C
```

The wave starts one session for each head commit with a conflict.
When that session ends with no push, your lead gets a note:

```text
issue-12: the rebase session of the wave ended with no push (session 9f8e7d6c). PR #40, branch worktree-issue-12, still has the head commit 1a2b3c4 with the conflict with main. The riff daemon sends no verify request, and the wave starts no second rebase of this commit: a message with the fix follows. The item is free.
```

Then the wave does not start the rebase of that commit again. Your lead
gets one message with the cause and the fix:

```text
PR #40 of issue-12 has a conflict with main at commit 1a2b3c4, and the riff daemon of thelio will not start its rebase again: the rebase of this commit started in this run of the wave, and the conflict is still there. The last session ended: exit code 0, and pull request #40 is open. Start the rebase again with riff host join on thelio, or on another machine with riff host join --host thelio
```

To start the rebase of the same commit again, see
[Start the rebase of a conflict again](#start-the-rebase-of-a-conflict-again).

#### See why a verify waits

The wave starts the verify of a pull request when the full check of its
head commit is done. The full check is each check that the ruleset of
`main` requires, but `riff/verify`. It is done when each of them has a
run, and each newest run ended. A check with no run is not done: the
job `Gate` has no run until the other jobs end. A failed check next to
a check with no run is not done either.

Only a failed check that the ruleset of `main` requires holds the
verify, or a failed job that such a check needs, as the Gate needs
`macOS` (see
[See a failed job that the Gate needs](#see-a-failed-job-that-the-gate-needs)).
It gets its fix before the verify, because the verify of a head
with a failed required check can only fail. The wave starts no verify
of that head. It starts a session that fixes the failed checks (see
[See a pull request that cannot merge](#see-a-pull-request-that-cannot-merge)).
After its push, the new head gets a new full check, and then its verify.

Another failed check holds no verify: `riff verify pass` needs only
the required checks. The verify goes on,
and your lead gets one message for the check (see
[See a failed check that no rule requires](#see-a-failed-check-that-no-rule-requires)).

```mermaid
flowchart TD
    P["pull request: no verify yet"] --> F{"a required check of the head failed?"}
    F -- yes --> X["a session fixes the checks:<br/>no verify of this head"]
    F -- no --> D{"each required check has a run<br/>and each newest run ended?"}
    D -- no --> W["the verify waits for the next look"]
    D -- yes --> V["the verify starts"]
    X -- "a push" --> P
```

To see the checks of a pull request, and the check that has no run yet:

```sh
gh pr checks 40
```

A verify also waits while another pull request that changes the same
files goes first (see
[The order of the verifies of a wave](how-it-works.md#the-order-of-the-verifies-of-a-wave)).

#### See how the daemon uses the GitHub limit

Each session, each look and each lead of one person use the token of
that person. GitHub gives that token 5,000 GraphQL points an hour. When
the points are gone, each `gh` call with GraphQL fails until the
counter starts again, also the report of a verify. One query of the
daemon costs 1 or 2 points for each 100 items that it reads.

So the daemon keeps its use low. It has a target: the looks and the
watches of two waves with no work use at most 300 points an hour, and
one wave with 8 sessions uses at most 1,500.

- The loop of the wave, the look at the pull requests and `main`, and
  the sweep read the same open issues and pull requests. One read
  serves them all. The loop of the wave reads the forge itself. When
  nothing changed, it asks GitHub first and reads nothing (see
  [Know how an idle wave reads GitHub](#know-how-an-idle-wave-reads-github)).
- With the events of the GitHub App, the loop of the wave reads only
  the issue or the pull request that a wake names, and reads in full
  each 30 minutes: the safety look (see
  [How riff learns of a change on GitHub](how-it-works.md#how-riff-learns-of-a-change-on-github)).
- The watch of the wave looks each 5 minutes while it is the only
  watch. A watch of a release, or a new watch, makes it look each
  minute.
- A wave with no work, no session and no change since its last look
  looks each 5 minutes, or each 30 minutes with the events of the GitHub
  App. It looks each minute again when something changes. A session that
  ends, a job that ends, a new `riff host join` in your clone, a change
  of the plan on riff-server and a wake of GitHub make it look at once
  (see
  [Which host takes a free item](how-it-works.md#which-host-takes-a-free-item)).
- The default branch and its rules are read one time in 10 minutes. The
  message of a commit is read one time.
- The sweep asks GitHub about a folder that stays one time in 10
  minutes. A branch with an open pull request needs no call.

```mermaid
flowchart LR
    W["the loop of the wave<br/>each minute, each 5 minutes when idle"] -- "reads" --> R["one reply of GitHub:<br/>issues, pull requests, queue"]
    E["a wake of GitHub"] -- "gh pr view N" --> R
    L["the look at the pull requests and main"] -- "takes it" --> R
    S["the sweep of the folders"] -- "takes it" --> R
    W --> C["the count of the calls"]
    L --> C
    S --> C
    C --> D["riff daemon status"]
```

To see the events of the GitHub App and the dropped events:

```sh
riff daemon status
```

The daemon prints one line for each repository with a wake: the age of
the last wake, the time of the safety look, and the count of the
dropped events of the last day, with the last one:

```text
GitHub events of o/r: the last wake 2m ago, the safety look each 30 minutes, 3 dropped events in the last day, the last of pull request #41, check_run, 14m ago.
```

A dropped event is a change that the safety look found, and that no
event of GitHub told. The log of the daemon names each one. A few
dropped events in a day are normal. Many of them tell you to look at the
webhook of the App with `riff github events`. A repository with no wake
for a day shows `no wake for 1d`: its wave reads GitHub as with no
events, with the two cheap reads before each full read.

A dropped event with no wake after it turns the events off. Then the
wave reads GitHub in full at each look until the next wake (see
[The safety look and the dropped events](how-it-works.md#the-safety-look-and-the-dropped-events)),
and the line says so:

```text
GitHub events of o/r: off, as no wake came after the last dropped event, so the wave reads GitHub in full at each look until a wake comes. The last wake 12h ago, 12 dropped events in the last day, the last of pull request #2079, check_run, 8m ago.
```

The daemon is not the only caller. The token of your account also pays
for `riff top`, `riff pr wait`, `riff verify`, `riff run`,
`riff project init`, the release commands, and each `gh` that a session
runs in its container. Each of them counts its calls too, and the
daemon adds them to its own. Each `gh` call of riff has a caller
name, and a test fails on a `gh` with none. A command on the host writes
its calls to the folder `gh-calls` in the folder of the daemon. A
session in a container sends them to the daemon on its socket. In a
container, the `gh` is the binary of riff, which the daemon binds at
`/usr/local/bin/gh`: it counts the call and runs the real `gh` at once.
It changes nothing of the call. A count never fails or delays a `gh`.

```mermaid
flowchart LR
    D["the loops of the daemon"] --> S["riff daemon status"]
    H["riff top, riff pr wait, riff verify, ...<br/>on the host"] -- "gh-calls folder" --> S
    C["gh in a container session"] -- "the socket of the session" --> S
    S --> O["other: what the counter used<br/>less what riff counted"]
```

The count needs the daemon to bind its `gh` at `/usr/local/bin/gh`. An
image that has its own `gh` at that path would lose it under the bind.
So, before the first session of an image, the daemon runs
`/usr/local/bin/gh --version` in that image. When it works, the daemon
binds nothing there: the `gh` of the image runs as it is, and riff
counts none of its calls. An image with its `gh` at `/usr/bin/gh`, as
the images that come from `riff-base`, or at another place on the
`PATH`, gets the count.

```mermaid
flowchart TD
    S["a session starts"] --> Q{"does /usr/local/bin/gh --version<br/>work in the image?"}
    Q -- "no" --> B["the daemon binds the binary of riff there:<br/>riff counts the calls of gh"]
    Q -- "yes: the image has its own gh" --> K["no bind: the gh of the image runs as it is,<br/>no count"]
```

To see what riff spent in the last hour, and the points that GitHub
says are left:

```sh
riff daemon status
```

The last lines of the answer show the use of GitHub:

```text
GitHub, last hour: 75 calls, 111 GraphQL points.
  wave      issue list                   12 calls       48 points
  top       pr list                      12 calls       24 points
  pr wait   pr view                      30 calls       30 points
  session   pr view                       9 calls        9 points
  look      api commits/_/check-runs     12 calls        0 points
GraphQL points left: 2,222, the counter starts again at 23:00:17 UTC (read 2m ago).
Other callers: 2,670 GraphQL points since 22:00:17 UTC, about 95 a minute. At 22:28:17 UTC the counter used 2,778, and riff counted 108.
```

Each row has the caller and the kind of the call. The caller is `wave`
(the loop and the jobs of the wave), `look` (the look of the daemon),
`watches`, `sweep`, `usage`, `clone` (the clone of a repository that
the daemon starts to serve), `release test` (the real-session test of a
release), `token` (the token of a session on GitHub: the push right of
the person and the revoke), or the command of `riff` that made the
call: `top`, `pr open`, `pr wait`, `verify`, `release`, `waves` (`riff
wave ...`), `audit`, `questions`, `run`, `project init`, `claim` (the
pull request line of a claim), `github` (`riff github create` and
`install` read the account), `council` (`riff council show`, see
[See the council of a pull request](how-it-works.md#see-the-council-of-a-pull-request)),
`tui` (the Waves tab of the TUI, see
[See the open items of a wave](waves.md#see-the-open-items-of-a-wave)),
or `chat` (the list of `#` of `riff chat`, see
[Pick an issue with #](how-it-works.md#pick-an-issue-with)).
The caller `session` is a `gh` that a session runs in its
container. A call of REST costs no GraphQL point. The points of a row
are an estimate: riff takes them from a table of the cost of each query
that `gh` sends (see
[Measure the cost of a query again](#measure-the-cost-of-a-query-again)).
The line with the points left comes from GitHub: it is the counter that
answered. GitHub keeps more than one counter for one token, so two
reads can differ.

The last line, `Other callers`, shows what riff does not see. It
compares two numbers from one time, the time of the last reading of the
counter (22:28:17 UTC here). At that time the counter had used 2,778
points since it started, and riff had counted 108 of them. The other
2,670 points went to a caller that is not a riff process: a script, an
editor, another tool, or riff on another machine, with the same token.
A reading can be old (see "read 2m ago" above), so the line says the
time of the reading, and not the time of the status. The line shows
only while the counter has not started again.

To find the process behind a caller, see
[See the riff processes of this host](#see-the-riff-processes-of-this-host).
It shows the calls and the points of the last hour on each process.

An image with its own `gh` at `/usr/local/bin/gh` has a line in the
answer. riff counts no `gh` call of a session of that image, so the
`session` rows have none of its calls:

```text
riff counts no gh call of a session of these images, as they have their own gh at /usr/local/bin/gh: ghcr.io/o/image@sha256:3f1a…
```

When the points are gone, see
[Know what the daemon does when the GitHub limit runs out](#know-what-the-daemon-does-when-the-github-limit-runs-out).

#### Know why riff counted more than GitHub used

Sometimes riff counts more points than the counter used. Then the last
line does not say 0 points for the other callers, because it cannot
know them:

```sh
riff daemon status
```

```text
GraphQL points left: 4,668, the counter starts again at 23:02:33 UTC (read 12m ago).
Other callers: not known. riff counted more than GitHub used: the points of riff are estimates. At 22:10:00 UTC the counter used 332, and riff counted 1,201.
```

GitHub keeps more than one counter for one token, and each call lands
on one of them. A reading shows one counter, but riff counts the calls
of all of them. So the points of riff are estimates, and they can be
higher than the use of the one counter that answered. The next reading
can come from another counter, and the line can change.

```mermaid
flowchart LR
    R["the calls of riff:<br/>1,201 points counted"] --> A["counter A"]
    R --> B["counter B"]
    A --> S["the reading:<br/>counter A used 332"]
    S --> L["riff counted more than GitHub used:<br/>the points of riff are estimates"]
```

#### Measure the cost of a query again

The points of `gh pr list` and `gh issue list` come from a record of
what GitHub says: the `cost` of the query in `rateLimit(dryRun: true)`
for each page. The record is `crates/riff/src/ghcalls/costs.txt`. A
test compares the points of riff with it. To ask GitHub again, with a
`gh` that is signed in (it makes about 40 calls of 1 point each):

```sh
cargo test -p riff --test all gh_costs:: -- --ignored --nocapture
```

The test fails when GitHub changes a cost. Then change the record and
the table of `points_of`.

#### Know how an idle wave reads GitHub

A full look reads all open issues and pull requests with GraphQL. So the
look of the wave asks GitHub a cheap question first: did anything
change? It sends two reads of REST. One names the issue that changed
last, and one names the pull request that changed last. Each read sends
the `ETag` of its last answer. When GitHub answers `304 Not Modified` to
both, the look reads nothing else. It uses the facts of its last full
read, and it costs no GraphQL point.

With the events of the GitHub App, the look makes no cheap read: a wake
names what changed, and the look reads only that (see
[How riff learns of a change on GitHub](how-it-works.md#how-riff-learns-of-a-change-on-github)).

```mermaid
flowchart TD
    L["a look of the wave"] --> A["two cheap reads:<br/>the newest issue, the newest pull request"]
    A --> C{"both 304, no pull request open,<br/>last full read less than 30 minutes ago?"}
    C -- yes --> K["the facts of the last full read:<br/>no GraphQL point"]
    C -- no --> F["the full read"]
```

The look reads in full in these cases:

- An issue or a pull request changed.
- A pull request is open. The checks and the merge state of a pull
  request do not change its update time, so GitHub cannot tell that they
  changed.
- The last full read is 30 minutes old, whatever GitHub answers. A
  rename of a wave on GitHub changes no issue, so the look sees it at
  this read.
- A cheap read failed, or GitHub sent no `ETag`.

To see the cheap reads in the count of the daemon:

```sh
riff daemon status
```

The rows `api issues` and `api pulls` of the caller `wave` are the cheap
reads. They cost no point. An idle wave has few other rows of the caller
`wave`: one full read each 30 minutes.

```text
GitHub, last hour: 54 calls, 22 GraphQL points.
  watches   issue list                   12 calls       12 points
  wave      issue list                    2 calls        4 points
  wave      pr list                       2 calls        4 points
  wave      api graphql                   2 calls        2 points
  wave      api issues                   12 calls        0 points
  wave      api pulls                    12 calls        0 points
  look      api commits/_/check-runs     12 calls        0 points
GraphQL points left: 4,978, the counter starts again at 15:00:35 UTC (read 2m ago).
```

The watch of the wave (`watches`) reads its own list of the open items,
so it still costs one point at each look.

#### Know what the daemon does when the GitHub limit runs out

When the points of GitHub are gone, the daemon does not try again each
minute. Each try costs a call, and the limit stays out until the
counter starts again. So the daemon finds the time of the reset, and
waits for it. GraphQL and REST have a limit each. Until the reset, the
daemon makes no call of the resource that ran out.

- The wave makes no look until the reset. The look at the pull requests
  and `main` waits too. The watches make no look and tell no fault.
- Your lead gets one message for the outage, with the reset time. A
  second call that fails in the same outage gives no new message.
- A verify that ends in this time keeps its result in the folder of its
  session. After the reset, the wave reports it: the comment on the pull
  request, the status `riff/verify`, and the result to the holder of the
  item and to your lead. Your lead gets a note when the verify keeps its
  result.
- A build session that ends in this time cannot read its pull request.
  Your lead gets a note, and the wave looks at the pull request after
  the reset.
- A kept result counts only for its commit. When the pull request has a
  new head commit, or it is not open, the wave drops the result and
  starts a new verify.

GitHub keeps more than one counter for one token. A read of your points
can answer from a counter that still has points, while the call that
failed used the counter that is out. So the daemon takes the reset from
the call that failed, in this order:

1. The header `x-ratelimit-reset` in the answer of the call.
2. A secondary limit of GitHub has no reset. When it starts an outage,
   the daemon waits one minute, and reads no counter. When it comes
   again in the same outage, the daemon waits no new minute: steps 3
   and 4 give the wait.
3. A counter that shows no points left. The daemon reads
   `gh api rate_limit`, and for GraphQL it reads `rateLimit` some times,
   because each read can land on another counter.
4. When no read shows a counter that is out, the daemon waits for the
   latest reset that it saw: the end of the hour of that counter. It
   says that this time is a guess.

An outage lasts while the calls fail on the limit. A call that fails
less than one minute after the end of the last wait is in the same
outage. Its wait has a new reset, but your lead gets no new message.
So your lead gets one message for the outage, also when GitHub gives a
later reset at each try.

```mermaid
flowchart TD
    C["a call of gh fails:<br/>the limit is out"] --> H{"the reset<br/>in its answer?"}
    H -- yes --> W["no call of that resource<br/>until the reset"]
    H -- no --> S{"a secondary limit<br/>that starts an outage?"}
    S -- yes --> O["one minute"]
    O --> W
    S -- no --> R{"a counter with no points:<br/>gh api rate_limit, rateLimit reads?"}
    R -- yes --> W
    R -- no --> G["the end of the hour of the counter<br/>that the daemon saw: a guess"]
    G --> W
    W --> M["your lead gets one message<br/>for the outage"]
    W --> K["a verify that ends now<br/>keeps its result"]
    W --> A["the reset comes"]
    A --> L["the wave looks again<br/>and reports each kept result"]
    L -- "a call fails again less than<br/>a minute later: the same outage" --> H
```

To see the wait:

```sh
riff daemon status
```

The last lines of the answer name the resource and the reset time:

```text
GitHub, last hour: 12 calls, 14 GraphQL points.
  wave      issue list                    4 calls        8 points
  look      pr list                       8 calls        6 points
GitHub GraphQL limit: out. riff makes no call of it until 15:00:35 UTC (in 41m).
```

Your lead gets this message one time for the outage:

```text
como-technologies/riff: the GitHub GraphQL limit is out. riff makes no call of it until 15:00:35 UTC. The wave starts nothing before then, and a verify that cannot report its result keeps it.
```

When the daemon finds no counter that is out, the status and the
message add that the time is a guess:

```text
GitHub GraphQL limit: out. riff makes no call of it until 15:00:49 UTC (in 7m). riff cannot read the reset: this time is the end of the hour of the counter that it saw.
```

When a verify ends in this time, your lead also gets this note:

```text
verify-issue-12: riff could not report the verify of pull request #40: gh pr view 40 --json headRefOid,body,title,autoMergeRequest: GraphQL: API rate limit already exceeded for user ID 1. riff keeps the result, and reports it after the reset.
```

After the reset, the wave looks again at once, and the status line goes.

#### Merge the pull requests of a wave with a merge queue

When `main` moves after each merge, the other pull requests of a full
wave get a conflict one after the other, and each rebase costs a new
Gate and a new verify. A repository can have a merge queue on `main`
instead. This repository has one: see
[Turn the merge queue on or off](#turn-the-merge-queue-on-or-off).

A pull request with auto-merge on enters the queue when its checks and
its verify passed. GitHub builds a merge group for it: `main` and the
pull request. The Gate and Hygiene run on the merge group, and the job
`Verify of the merge group` sets `riff/verify` on it from the passed
verify of the head commit of the pull request. No new verify starts.
GitHub squash-merges the group when the checks pass. The merge group
takes no artifact of the pull request: its Gate builds and tests its
tree once, and the push to `main` takes its tests and their pass (see
[Build once for each tree](#build-once-for-each-tree)).

```mermaid
flowchart LR
    P["pull request: verify passed,<br/>checks passed, auto-merge on"] --> Q["GitHub adds it to the queue"]
    Q --> G["merge group: main and the pull request"]
    G --> C["Gate and Hygiene run on the group,<br/>riff/verify comes from the head"]
    C -- pass --> M["squash merge into main"]
    C -- "fail, or a conflict" --> R["GitHub removes it from the queue"]
    R -- "a conflict with main" --> B["the wave starts a rebase session"]
    R -- "other reason" --> L["a message to your lead"]
```

The wave leaves a pull request in the queue alone. It starts no
rebase, no verify and no message for it, also when GitHub reads a
conflict or auto-merge is off: the queue decides.

When GitHub removes a pull request from the queue, and nobody pushed to
it since, the wave acts one time for the head commit:

- The pull request has a conflict with `main`: a session rebases it, as
  above, also when auto-merge is off. The session turns auto-merge on
  again after its push.
- Another reason, for example a failed check of the merge group: your
  lead gets one message with the reason of GitHub, and no session
  starts. See
  [Queue a pull request that the queue removed](#queue-a-pull-request-that-the-queue-removed).

### Turn the merge queue on or off

`riff project init` turns the queue on in a repository with `[release]`
in `riff.toml`, as this one. `just github` turns it on too: see
[Set up the repository](#set-up-the-repository). You need the rights of
an admin of the repository. In a plain terminal, not in a container, in
your clone of `como-technologies/riff`:

```sh
riff project init
```

`riff project init` puts the rule `merge_queue` in the ruleset that
requires `riff/verify`, here `main`, and changes no other rule. A second
run finds the queue and changes nothing. The queue merges with the
method `squash`, builds up to 5 merge groups at the same time, and waits
60 minutes for the checks of a group. The checks `Gate`, `Hygiene` and
`riff/verify` of the ruleset run on each merge group.

To turn the queue off for a time, run the script. It changes no other
rule, and it prints the file with the ruleset as it was:

```sh
deploy/merge-queue.sh off como-technologies/riff
```

To turn it on again:

```sh
deploy/merge-queue.sh on como-technologies/riff
```

To use another ruleset than `main`, give its name last:

```sh
deploy/merge-queue.sh on acme/app riff
```

Turn the queue on only when the `main` of the repository has the event
`merge_group` in its workflows. Else the queue waits for checks that
never start, and it removes each pull request after 60 minutes. The
workflows of this repository have it: the Gate and Hygiene run on the
merge group, and the job `Verify of the merge group` sets `riff/verify`
on it. So `riff project init` puts no merge queue in a repository with
no `[release]`.

### Add a host to the wave

A host runs the wave of a repository when it has the part workers in
it: it joined, and did not leave. You do not log in to the host and you
do not clone the repository there. The daemon of the host makes the
main clone itself, with the `gh` of your user on that host. Run this in
your clone of the repository, or let your lead run it in its container:

```sh
riff host join --host thelio
```

```mermaid
sequenceDiagram
    participant L as lead on pangolin
    participant S as riff-server
    participant D as riff daemon on thelio
    L->>S: riff host join --host thelio
    S->>D: wake: the request
    D->>D: gh repo clone, once, into its folder clones
    D->>D: serve the repository, get the part workers, run its wave
    D->>S: a direct note to the lead: the reply
    S-->>L: riff prints the reply
```

The daemon of thelio does three steps:

1. It clones the repository into `clones/OWNER/REPO` in its folder.
   It clones nothing when it serves the repository already.
2. It serves the repository, so the other `--host` commands reach it.
3. It gives the host the part workers, and runs the wave, as `riff host
   join` does there.

A second call changes nothing: the daemon keeps its clone, its session
and its wave. To take the workers from that host again, see
[Stop the wave](#stop-the-wave).

The host needs a riff daemon of your user that serves another
repository already, and a `gh` that is signed in and can clone the
repository. Else do the steps of
[Use a second machine](#use-a-second-machine) there once. Only you in a
terminal and your lead in this repository can use `--host`. The daemon
of HOST refuses each other session, for example a worker.

In the container of your lead, `riff host join` with no `--host` gives
no workers: the container has no daemon of its own. It names the hosts
of yours with a daemon that does not serve the repository, and exits
with 1:

```text
riff: a lead container gives no workers itself. Your hosts that give no workers to como-technologies/riff: thelio. To add one, run riff host join --host thelio.
```

#### Know which notices come from each host

When the wave runs on more hosts, each host looks at the forge. Your
lead gets each notice about the repository one time, not one time for
each host:

- an issue with no `Done when:` line;
- a pull request that is stuck (see
  [See a pull request that cannot merge](#see-a-pull-request-that-cannot-merge));
- a pull request with a conflict, or with no verify (see
  [When a pull request stops](how-it-works.md#when-a-pull-request-stops));
- `main` that is broken, and `main` that passes again (see
  [When main breaks](how-it-works.md#when-main-breaks));
- "Wave N is complete";
- a fault when riff cannot read the state of the forge (see
  [See the watches of the daemon](#see-the-watches-of-the-daemon)).

A notice about one host comes from each host, because each host has its
own fact:

- the host waits for a fact, for example a sign-in of `claude` that ends
  soon;
- the pull of the session image failed;
- a job of the wave failed;
- an item started 3 times and is still free work.

```mermaid
sequenceDiagram
    participant A as daemon on pangolin
    participant B as daemon on thelio
    participant S as riff-server
    participant L as your lead
    A->>S: issue 12 has no Done when: line
    S->>L: the notice
    B->>S: issue 12 has no Done when: line
    Note over S: it has this notice: it drops the post
    A->>S: the sign-in of claude ends soon
    S->>L: the notice
    B->>S: the sign-in of claude ends soon
    S->>L: the notice
```

A new start of a daemon sends none of the notices of the first list
again. riff-server keeps the key of a notice while the notice is one of
the last 200 messages of the repository thread. A wave that completes
again after a new item closes gets no new "Wave N is complete" in that
time.

### See a pull request that cannot merge

A pull request can stop on its way to the merge, before or after its
verify. At each look, the wave reads each open pull request of an item
and acts for it, one time for each head commit. You do not have to
check them. When the wave runs on more hosts, your lead gets each
message one time, not one time for each host. The same holds for the
messages about a broken `main`, and for the note when `main` passes
again (see [When main breaks](how-it-works.md#when-main-breaks)).

```mermaid
flowchart TD
    P["open pull request of an item"] --> Q{"in the merge queue?"}
    Q -- yes --> W["the wave does nothing:<br/>the queue merges it"]
    Q -- no --> C{"a conflict with main,<br/>auto-merge on or<br/>removed from the queue?"}
    C -- yes --> R["a session rebases the branch"]
    C -- no --> F{"verify passed or waits,<br/>a required check failed?"}
    F -- yes --> G{"a run of<br/>GitHub Actions?"}
    G -- yes --> B["a session fixes the check"]
    G -- "no, another app" --> N["a message to your lead:<br/>the check, its app, its link"]
    F -- no --> D{"verify passed,<br/>removed from the queue?"}
    D -- yes --> M2["a message to your lead:<br/>the reason of GitHub"]
    D -- no --> A{"verify passed,<br/>auto-merge off?"}
    A -- yes --> M["a message to your lead"]
    A -- no --> V{"verify passed,<br/>GitHub needs a review?"}
    V -- yes --> M3["a message to your lead:<br/>the review to approve"]
    V -- no --> U{"verify passed,<br/>a run of a fork waits<br/>for approval?"}
    U -- yes --> M4["a message to your lead:<br/>each run to approve"]
    U -- no --> OK["it merges by itself"]
```

| The pull request | What the wave does | In `riff top` |
|---|---|---|
| A conflict, auto-merge on | A session rebases it at its turn (see [Run the wave](#run-the-wave)). After a rebase that did not fix the conflict, the wave does not start the rebase of that commit again: your lead gets one message, and `riff host join` starts it again (see [Start the rebase of a conflict again](#start-the-rebase-of-a-conflict-again)) | `stuck: #12 (conflict)`, then `stuck: #12 (conflict, its rebase was tried: riff host join starts it again)` |
| The verify passed or waits, a required run of GitHub Actions failed, or a job that a required check needs | A session fixes the check. The wave starts no verify of this commit (see [See why a verify waits](#see-why-a-verify-waits) and [See a failed job that the Gate needs](#see-a-failed-job-that-the-gate-needs)) | `stuck: #12 (checks)` |
| The verify passed or waits, a required check of another app failed | Your lead gets one message for the check. No session starts (see [Fix a failed check of another app](#fix-a-failed-check-of-another-app)) | `stuck: #12 (checks)` |
| The verify passed or waits, a check that the ruleset does not require failed | Your lead gets one message for the check. The verify goes on, and no session starts (see [See a failed check that no rule requires](#see-a-failed-check-that-no-rule-requires)) | not stuck |
| The verify passed, auto-merge off | Your lead gets one message. No session starts | `stuck: #12 (auto-merge off)` |
| The verify passed, the merge queue removed it | A conflict: a session rebases it. Else your lead gets one message (see [Queue a pull request that the queue removed](#queue-a-pull-request-that-the-queue-removed)) | `stuck: #12 (removed from queue)` |
| The verify passed, GitHub needs a review | Your lead gets one message. No session starts (see [Approve a pull request that needs a review](#approve-a-pull-request-that-needs-a-review)) | `stuck: #12 (review)` |
| The verify passed, a run of a fork waits for approval | Your lead gets one message for each run. No session starts (see [Approve the run of a pull request from a fork](#approve-the-run-of-a-pull-request-from-a-fork)) | `stuck: #12 (approve run)` |
| A release, a check failed | Your lead gets one message. No session builds a release | `stuck: #7 (checks)` |

A check failed when its run ended with `failure`, `timed_out` or
`startup_failure`, or when its status is `failure` or `error`. The
status `riff/verify` is the verify, not a check. A cancelled or skipped
check did not fail. Only a check that the ruleset of `main` requires
stops the pull request: the wave reads the ruleset when a head has a
failed check. Only the newest run of a check
counts: a check can run more than one time on one commit, for example
after a rerun, and an old failed run does not count when a newer run of
the same check passed. A pull request with a conflict
gets the rebase first: its new head has new checks.

The session for a failed run of GitHub Actions gets the names of the
runs. It reads
the log of the failed run, fixes the work, and pushes to the same pull
request. New checks and a new verify of the new commit follow. For a
known flake, it runs the job again one time and pushes nothing. When
the only failure of a check is the pull of the session image, it
changes no code, pushes nothing, and runs the failed jobs again one
time (see
[Run the failed jobs of a run again](#run-the-failed-jobs-of-a-run-again)).
Each head commit starts one such session in a run of the wave.

When that session ends with the same head commit, the daemon reads the
checks of the pull request. It sends no verify request. Your lead gets
a message when a check still fails:

```text
issue-12: the session of the wave for the failed checks of PR #40 ended with no push (session 9f8e7d6c). PR #40, branch worktree-issue-12, still has the head commit 1a2b3c4, and the check Gate still fails. The riff daemon sends no verify request, and the wave starts no second session for this commit. Give the item to a session to fix, or run riff host join to start the fix again. The item is free.
```

Your lead gets a note when no check fails because the session ran the
job again:

```text
issue-12: the session of the wave for the failed checks of PR #40 pushed nothing (session 9f8e7d6c). PR #40, branch worktree-issue-12, still has the head commit 1a2b3c4, and no check fails now: the job runs again. The riff daemon sends no verify request: the wave starts a verify of this commit when it has none. The pull request merges when its checks and its verify pass. When a check fails again, the wave starts no second session for this commit, and riff top shows stuck for the item. Run riff host join to start the fix again.
```

To see the stuck pull requests of the current wave, in your clone of
the repository:

```sh
riff wave list
```

```text
Wave 40  current  runs on thelio  4 open, 0 closed
  claimed: #11
  stuck: #12 (checks), #13 (auto-merge off)
```

An item with a session is in `claimed`, not in `stuck`.

#### Start the rebase of a conflict again

The wave starts one rebase for each head commit with a conflict in a
run of the wave. When that rebase ends and the conflict is still there,
the wave does not start it again. Your lead gets one message (see
[Run the wave](#run-the-wave)), and `riff wave list` names the cause on
the row of the item:

```text
Wave 59  current  runs on host-a  3 open, 9 closed
  stuck: #12 (conflict, its rebase was tried: riff host join starts it again)
```

Read why the session ended first (see
[See why a session ended with no pull request](#see-why-a-session-ended-with-no-pull-request)).
Then, on the host of the message, in your clone of the repository:

```sh
riff host join
```

On another machine, name the host of the message:

```sh
riff host join --host host-a
```

The starts of each item of the wave go back to 0, and the wave starts
the rebase at its next look. A new head with a conflict gets its own
rebase with no step of yours.

The row names each other cause that keeps a rebase from its start, and
your lead gets one message for each pull request, head commit and
cause:

| The row | Why no rebase starts | What starts it |
|---|---|---|
| `conflict, its rebase was tried: riff host join starts it again` | The rebase of this commit ran in this run of the wave | `riff host join`, or `riff host join --host HOST` |
| `conflict, its item is held: riff plan free starts its rebase` | Your lead holds the item | `riff plan free issue-12` |
| `conflict, its issue has the label question: the rebase waits for the answer` | The issue waits for the answer of a person (see [Ask the person a question](#ask-the-person-a-question)) | The answer, then `gh issue edit 12 --remove-label question` |
| `conflict, a session of the daemon still has its item: see riff daemon status` | A session of the daemon of the host still has the item, with no claim on riff-server | The end of that session |

A rebase that waits for its turn is in the group `rebase waits for #N`,
not in `stuck`. Your lead gets one message for it too (see
[The order of the verifies of a wave](how-it-works.md#the-order-of-the-verifies-of-a-wave)).

`riff daemon status` shows the same causes in the line of the wave:

```sh
riff daemon status --host host-a
```

```text
Waves:
  como-technologies/riff  no free work now
    no rebase of #12: its rebase was tried: riff host join starts it again
```

#### Turn on auto-merge for a pull request

A pass turns auto-merge on. `riff verify pass` gives the squash message
with `gh pr merge --auto --squash`, also for a pull request whose
auto-merge a person turned off (see
[The squash message of a pass](how-it-works.md#the-squash-message-of-a-pass)).
So auto-merge off does not keep a pull request from the merge: see
[Hold a pull request for a check on a host](#hold-a-pull-request-for-a-check-on-a-host).

Auto-merge can go off after the pass, for example when a person turns
it off. Then the pull request never merges, and nothing turns it on
again. Your lead gets one message for each head commit:

```text
PR #41, branch worktree-issue-13, passed its verify at commit 1a2b3c4, but auto-merge is off, so it never merges. Turn it on: gh pr merge --auto --squash 41
```

In the merge queue, GitHub shows no auto-merge for a pull request. So
before this message, the wave asks GitHub again for the pull request.
A pull request that merged, that is in the queue, that has auto-merge
on, or that has a new head commit gets no message. When the ask fails,
the wave sends no message, and asks again at the next look.

Turn it on with the command of the message:

```sh
gh pr merge --auto --squash 41
```

A conflict gets the rebase at the next look. A pull request of a
release, for example the pull request of the next version, gets a
message of the same form when a check failed: it names the checks, and
says that no session fixes it. Read the checks with
`gh pr checks 298`. Fix a check of the text of the pull request with
`gh pr edit 298`. Fix a check of the code with a push to the branch.

#### Approve a pull request that needs a review

A pull request whose verify passed can wait for a review of a person. A
rule of the branch can ask for it: GitHub says `REVIEW_REQUIRED`. Your
lead gets one message for each head commit:

```text
PR #40, branch worktree-issue-12, passed its verify at commit 1a2b3c4, but GitHub needs an approving review of a person before it merges. No session approves a pull request, so it waits for you. A person other than the author approves it: gh pr review 40 --approve
```

The rule "require extra approval for unattributed changes" can ask for
a review when the count of reviews is 0. A commit with an author who has
no GitHub account, for example a co-author that is no person on GitHub,
needs one approving review then. GitHub shows no review rule for it: it
says only that the merge is `BLOCKED`. When no required check failed,
no check goes and no run waits, the wave says that a review is the
likely cause. A failed check that the ruleset of `main` does not
require blocks no merge, so it does not stop this message:

```text
PR #40, branch worktree-issue-12, passed its verify at commit 1a2b3c4, but no required check failed, no check goes, and GitHub blocks the merge. A review is the likely cause: a commit can have an author with no GitHub account, and the rule of the branch then asks one approving review of a person. No session approves a pull request, so it waits for you. See the merge box: gh pr view 40 --web. A person other than the author approves it: gh pr review 40 --approve
```

Look at the merge box to see what GitHub waits for. Then a person other
than the author of the pull request approves it. GitHub refuses the
approval of the author:

```sh
gh pr view 40 --web
gh pr review 40 --approve
```

#### Approve the run of a pull request from a fork

A run of a pull request from a fork waits for the approval of a
maintainer. Until then it is in the state `action_required`. It makes no
check, so the merge box shows the required check as "Expected" and
"Waiting for status to be reported". The merge stays blocked although
the verify passed and auto-merge is on. A new run waits again after an
edit of the pull request, when a workflow runs on `edited`. GitHub
counts the newest run of a required check, so the older run that passed
does not help.

The wave reads the runs of a verified pull request that GitHub blocks
with no check open. Your lead gets one message for each run that waits,
with the run and the command:

```text
PR #40, branch worktree-issue-12, passed its verify at commit 1a2b3c4, but the run Hygiene (run 40151174504) of a pull request from a fork waits for the approval of a maintainer, so GitHub counts its required check as not reported and blocks the merge. No session approves a run, so it waits for you. Link: https://github.com/como-technologies/riff/actions/runs/40151174504. Press Approve and run in the Actions tab, or run: gh api -X POST repos/como-technologies/riff/actions/runs/40151174504/approve
```

Approve the run with the command of the message, or press "Approve and
run" in the Actions tab:

```sh
gh api -X POST repos/como-technologies/riff/actions/runs/40151174504/approve
```

#### Fix a failed check of another app

The session for a failed check reads the log with `gh run view`. That
works for a run of GitHub Actions only. A repository whose CI is
CircleCI, Buildkite or another app has checks that are no run of
Actions. The wave starts no session for such a check. Your lead gets one
message for each check and head commit, with the name of the check, its
app and its link:

```text
PR #40, branch worktree-issue-12, cannot merge at commit 1a2b3c4: the check ci of the app app.circleci.com failed. It is not a run of GitHub Actions, so no session fixes it, and it waits for you. Fix the cause with a push to worktree-issue-12, or run the check again in its app. Link: https://app.circleci.com/workflow/9
```

The app is the host of the link. A check with no link says so, and
points to `gh pr checks`. A pull request with a failed run of Actions
and a failed check of another app gets the session for the run, and the
message for the other check.

Open the link, and read the log in the app. Fix the cause with a push to
the branch, or run the check again in its app. To read the checks of the
pull request:

```sh
gh pr checks 40
```

##### Review a CodeQL alert

The check `CodeQL` of a pull request is no run of Actions. It is the
code scanning of GitHub, and its link goes to `github.com`. It fails
when the scan finds a new alert in the change. When the ruleset of
`main` requires the check `CodeQL`, your lead gets the message above,
with the app `github.com`. When the ruleset does not require it, your
lead gets the message of
[See a failed check that no rule requires](#see-a-failed-check-that-no-rule-requires),
and the merge goes on. Only the lead and a person can read and dismiss
an alert. A worker has no right on the alerts (see
[Who acts on GitHub for each role](how-it-works.md#who-acts-on-github-for-each-role)).

To see the open alerts of the pull request 40, put the repository in
place of `OWNER/REPO`:

```sh
gh api 'repos/OWNER/REPO/code-scanning/alerts?pr=40&state=open' --jq '.[] | [.number, .rule.id, .most_recent_instance.location.path, .most_recent_instance.location.start_line, .html_url] | @tsv'
```

Open the link of each alert, and read the flow of the scan. Then do one
of three things:

```mermaid
flowchart TD
    A["an alert of CodeQL"] --> F{"is the flow real?"}
    F -- yes --> X["fix the code:<br/>push to the branch"]
    F -- no --> N{"does a wrong name<br/>mislead the scan?"}
    N -- yes --> R["rename it:<br/>push to the branch"]
    N -- no --> D["dismiss the alert<br/>with the reason"]
```

1. Fix it. Change the code so that the flow is gone, and push to the
   branch. GitHub closes the alert when the scan no longer finds it.
2. Rename it. A name can mislead the scan, for example a value with the
   name `token` that holds no secret. Give the value its correct name,
   and push to the branch. Do not rename a value that has its correct
   name: dismiss the alert.
3. Dismiss it. For a false positive, or for code that runs only in
   tests, dismiss the alert. Give the reason of GitHub: `false
   positive`, `used in tests` or `won't fix`. Write why in the comment,
   in at most 280 characters. A dismissed alert with no comment stops
   the cut of a release (see [Cut the release](#cut-the-release)).

Do not dismiss an alert on a fake secret of a test, for example on a
webhook secret or a key: fix the test. A test takes each webhook secret
and each key from the helper `isolated::fake_secret()`. It gives a new
secret at each call, from random bytes of the OS, so the scan finds no
hard-coded key. A key that the test parses is the test key of a file
of `testdata`.

```rust
let secret = isolated::fake_secret();
let header = riff_server::hooks::signature(&secret, &body);
```

A test of the crate `isolated` fails on each string literal for a
webhook secret or a key in a test. To run it:

```sh
cargo test -p isolated --test check
```

To dismiss the alert 128 as a false positive:

```sh
gh api -X PATCH repos/OWNER/REPO/code-scanning/alerts/128 -f state=dismissed -f dismissed_reason="false positive" -f dismissed_comment="A session ID is a public random ID. riff who and each message show it. Nothing takes it as a credential."
```

The next scan still finds the flow of a dismissed alert, but GitHub
keeps the alert dismissed and opens no new alert for it.

#### See a failed job that the Gate needs

The ruleset of `main` requires the Gate, not `macOS`. But the Gate needs
`macOS`, and fails when `macOS` fails. So the wave counts a failed job
that a required check needs as a failed required check. The look reads
the workflow of the run at the head commit, and follows `needs:` from
the job of each required check, also through other jobs.

A failed `macOS` holds the verify, and a session fixes it, as for a
failed Gate. That starts at once, also while the Gate waits for the
tests. `riff top` shows `stuck: #12 (checks)`. A failed job that no
required check needs, for example `Crate audit`, keeps the message of
[See a failed check that no rule requires](#see-a-failed-check-that-no-rule-requires).

```mermaid
flowchart LR
    M["macOS failed"] --> N{"does a required check<br/>need its job?"}
    N -- "yes: the Gate needs macOS" --> F["a session fixes it:<br/>no verify of this head"]
    N -- "no: Crate audit" --> L["a message to your lead:<br/>the verify goes on"]
```

To see the jobs that the Gate needs, and the checks of the pull request
40:

```sh
grep -n "needs:" .github/workflows/ci.yml
gh pr checks 40
```

When the look cannot read the workflow, it fails, and says why. The
wave starts no work at that look, and reads again at the next one.

#### See a failed check that no rule requires

A check that the ruleset of `main` does not require, and that no
required check needs, blocks no merge (see
[See a failed job that the Gate needs](#see-a-failed-job-that-the-gate-needs)).
An example is a new workflow whose secret is not there yet. Its failure
holds no verify, and no session fixes it. The verify goes on, and the
pull request merges when its required checks and its verify pass. Your
lead gets one message for each such check and head commit, with the
name of the check and its link:

```text
PR #40, branch worktree-issue-12, has the failed check knurl adapter at commit 1a2b3c4. The ruleset of main does not require it, so the verify and the merge go on, and no session fixes it. Fix the cause with a push to worktree-issue-12, or run the check again. Link: https://github.com/como-technologies/riff/actions/runs/9/job/1
```

`riff top` does not show the pull request in `stuck`. To see each check
of the pull request, and then only the checks that the ruleset
requires:

```sh
gh pr checks 40
gh pr checks 40 --required
```

When the failure of the check must stop the merge, add the check to the
required checks of the ruleset of `main`. Then a failed run of it gets
a session that fixes it, and holds the verify.

#### Queue a pull request that the queue removed

The merge queue removes a pull request when its merge group fails, for
example when the Gate fails on the merge group, or when the pull request
conflicts with a pull request that merged before it. With a conflict
with `main`, the wave starts a rebase session. For each other reason,
your lead gets one message for the head commit, with the reason of
GitHub:

```text
PR #40, branch worktree-issue-12, passed its verify at commit 1a2b3c4, but the merge queue removed it (reason: CI_FAILURE). No session fixes it, so it waits for you. See why in the run of the merge group in the Actions of the repository. Queue it again: gh pr merge --auto --squash 40
```

Open the run of the merge group in the Actions of the repository, and
read why it failed. Fix the cause with a push to the branch: a new
commit has a new verify and a new Gate. When the cause was a flake,
queue the pull request again with the command of the message:

```sh
gh pr merge --auto --squash 40
```

### Answer a failed verify with a new request

A verify can fail only on the body of the pull request, for example
Hygiene refuses the first line. The fix is a new body, with no new
commit. The status `riff/verify` of the head stays `failure`. After the
fix, the session that claims the item, the lead or the person sends a
new verify request for the same commit: the wave counts a request of
another sender as a plain message (see
[Who may send a verify request and a
result](how-it-works.md#who-may-send-a-verify-request-and-a-result)).
The wave then starts a verify of that commit, not a build, when the Gate
and Hygiene of the head pass. With no new request, a failed verify is
free work as a build. A push makes a new head, and a new verify
follows as always.

When the new verify passes, the wave starts no build and no verify of
that commit. GitHub can show the old failure for a short time after
the pass: the PASS in the thread counts over it.

```sh
riff post --to lead=true "verify request: issue-12, PR #40, branch worktree-issue-12, commit 1a2b3c4"
```

Only a request that comes after the FAIL in the thread counts. When the
new verify fails too, send a new request after that FAIL. The wave
starts no new verify of a failed commit with no new request, also
before the event of the failure comes from GitHub, and also when a look
of the wave read the thread before the FAIL came. When the daemon stops
such a verify at its read of the status before the claim, its log has a
line for it:

```sh
riff daemon log --grep 'no new verify request'
```

```text
The wave of como-technologies/riff: the head 1a2b3c4 of verify-issue-12 has a riff/verify failure, and no new verify request after it. riff starts no verify of it, and the start does not count.
```

### When a session of the wave ends with no push

A session of the wave must commit and push before its end, and must
leave no background task. The daemon helps with the time:

```mermaid
flowchart LR
    R["result of the session"] --> T{"does a background task run?"}
    T -- "yes" --> Q{"an event within 30 min?"}
    T -- "no" --> G{"an event within 60 s?"}
    Q -- "yes" --> T
    G -- "yes" --> T
    Q -- "no" --> S
    G -- "no" --> S["the daemon stops the container, the item is free"]
    S --> P{"an open pull request?"}
    P -- "no" --> W["one note to your lead: only the pushed work stays"]
    P -- "yes" --> N["the usual steps"]
```

- After the result, the container has 60 seconds. When no event comes
  in that time, the daemon stops it, and frees the item. It does not
  wait 30 minutes.
- A running background task holds the container. While `claude` has one
  task or more, for example a `just check` in the background, the
  container has 30 minutes, as for each other session. The end of the
  task starts a new turn, and that turn can push. When the last task
  ends, the 60 seconds start. A task that never ends costs the 30
  minutes, and the session then has no push.
- When the branch of the item has no open pull request, the daemon
  commits nothing and pushes nothing. It tells your lead the branch:

```text
issue-12: the session of the wave ended, and no open pull request has the branch worktree-issue-12. Its clone went with its container: only the work that it pushed stays. riff commits and pushes nothing. The item is free.
```

### When the sign-in of claude ends soon

With no token of `riff claude-token`, a session needs the sign-in of
`claude` on the machine with 60 minutes or more left. When it has
less, the wave starts no item, and no start of an item counts. The
wave waits, and looks again each minute. Your lead gets one message:

```text
The riff daemon starts no session for the wave of como-technologies/riff now: The sign-in of claude on this machine ends in 42 minutes. A session needs 60 minutes or more. Run claude on this machine to refresh it. To end this rule, run claude setup-token, then riff claude-token, on this machine. No start of an item counts. The wave looks again each minute, and starts the work by itself when the fact is good. See it: riff daemon status
```

The same occurs when the sign-in of `gh` fails. To refresh the
sign-in, run `claude` on that machine, and then end it:

```sh
claude
```

You do not have to run `riff host join` again. At its next look, the
wave starts the work. While it waits, `riff daemon status` shows the
wave with the words `waits for this machine` and the reason.

To end this rule, give the sessions a token: see
[Give the container sessions a long-lived sign-in of claude](#give-the-container-sessions-a-long-lived-sign-in-of-claude).

### See why a session ended with no pull request

A session of a wave can end with no open pull request. The daemon then
leaves one record in the thread `ends` on riff-server: the exit code, or
the signal, the tool calls that auto mode denied, and the last 50 lines
of the output. You read it from any machine. The lead reads it in its
container: the riff daemon of the host reads riff-server for it.

```sh
riff session why issue-1203
```

It shows one line for each session of the item that ended with no pull
request, and the last lines of the output of the last one. The message
"started 3 times" to your lead names the same reason. A session that
ends with an open pull request leaves no record. Then the reason in the
message names that pull request, for example `exit code 0, and pull
request #41 is open`. When riff cannot read the pull request of the
branch, for a limit of GitHub or another fault, your lead gets a note
with the cause. Then riff leaves no record, the reason says nothing of a
pull request, and the wave reads the pull request again at its next
look.

A verify session can end with no PASS or FAIL. Your lead gets the
message "ended with no PASS or FAIL", and the pull request waits for a
new verify. When the pull request merged or closed before that end, your
lead gets a note instead: the pull request is not open, so no verify
waits. The daemon leaves a record for it too, under the item
`verify-issue-N`. It shows the same facts as the record of a build, and
the head commit that the session tested: see
[See why a verify stopped for a head](#see-why-a-verify-stopped-for-a-head).

```sh
riff session why verify-issue-1203
```

```mermaid
flowchart LR
    V["a verify session ends"] --> R{"a PASS or a FAIL<br/>in its result?"}
    R -- yes --> P["riff reports it on the pull request"]
    R -- no --> N["a record in the thread ends,<br/>and a message to your lead<br/>(a note when the pull request is not open)"]
    N --> W["riff session why verify-issue-N"]
```

### See why a verify stopped for a head

The wave counts the starts of a verify for each head commit of the pull
request. A pull request that gets a new head, for example after a
rebase, starts a new count. A verify with a PASS or a FAIL that riff put
on the pull request does not count. The wave starts a verify of one head
3 times at most in a run of the wave, and only the sessions that ended
with no PASS or FAIL use these starts. riff refuses a PASS whose result
has no line for a member of the council (see
[The findings of the council](how-it-works.md#the-findings-of-the-council)).
Such a PASS counts as no PASS or FAIL, and its session leaves a record
too. This is also true when riff kept the PASS for a limit of GitHub
and refuses it after the reset (see
[Know what the daemon does when the GitHub limit runs out](#know-what-the-daemon-does-when-the-github-limit-runs-out)).
Then the message "started 3 times" names the reason of that record.

```mermaid
flowchart TD
    H["a pull request has a head commit"] --> S["a verify session starts:<br/>the count of the head is +1"]
    S --> R{"riff put a PASS or a FAIL<br/>on the pull request?"}
    R -- yes --> B["the count of the head is -1:<br/>the verify does not count"]
    R -- no --> C{"the count of the head is 3?"}
    C -- no --> S
    C -- yes --> M["one message that names the head,<br/>and no more start for this head"]
    N["a new head"] --> H
```

When 3 sessions of one head ended with no PASS or FAIL, your lead gets
one message. It names the head. The wave sends it after the last
session ended, and only for the head that the pull request has then, so
your lead gets none for an old head:

```text
The riff daemon started verify-issue-1597 3 times for the head 988cb7b of its pull request #1600, and it is still free work. The last session ended: exit code 0, and no PASS or FAIL. It starts no more session for this head until riff host join again. A new head starts a new count. Read why: riff session why verify-issue-1597
```

To read each of these sessions, run this on any machine:

```sh
riff session why verify-issue-1597
```

It shows one line for each session, with its session ID and the head
commit that it tested, and the last lines of the output of the last one:

```text
verify-issue-1597: 3 sessions ended with no PASS or FAIL.
- 1a2b3c4d, for the head 988cb7b, ended: exit code 0, and no PASS or FAIL.
- 5e6f7a8b, for the head 988cb7b, ended: exit code 0, and no PASS or FAIL.
- 9c0d1e2f, for the head 988cb7b, ended: exit code 0, and no PASS or FAIL.
The last one is 9c0d1e2f. Its last 2 lines of output:
...
```

The wave starts the verify of a new head by itself. To start the verify
of the same head again, see
[Start a spent item again](#start-a-spent-item-again).

### Start a spent item again

The wave starts one item at most 3 times in a run of the wave. Then
your lead gets a message, and the wave starts no more session for the
item. A verify counts for each head commit of its pull request: see
[See why a verify stopped for a head](#see-why-a-verify-stopped-for-a-head).

The fix of a pull request after a FAIL of its verify counts for each
head commit too. A fix that pushes a new head counts as no failed
start. The FAIL of the new head starts a new count, and the wave goes
on with no `riff host join`. Three fixes that leave the same head stop
the fix of that head only.

```mermaid
flowchart LR
    F["the verify of head A fails"] --> X["the wave starts a fix of A"]
    X --> Q{"the fix pushed<br/>a new head B?"}
    Q -- yes --> V["the verify of B,<br/>and a new count for B"]
    Q -- no --> C["one start of the fix of A:<br/>3 stop the fix of A"]
```

For a spent item, read the cause first: [See why a session ended with
no pull request](#see-why-a-session-ended-with-no-pull-request). For a
spent fix, see [Start a spent fix again](#start-a-spent-fix-again).
When you fixed the cause, run this in your clone of the repository:

```sh
riff host join
```

The wave goes on, and the starts of each item go back to 0. The
sessions that run go on. The rebase of a pull request with a conflict
starts again too, also for the same commit (see
[Start the rebase of a conflict again](#start-the-rebase-of-a-conflict-again)).

#### Start a spent fix again

For a spent fix, the message to your lead names the pull request, the
head and the end of the last session. For example, for pull request 41:

```text
The riff daemon started issue-1 3 times to fix the head 988cb7b of its pull request #41 after the FAIL of its verify, and the pull request still has that head. The last session ended: exit code 0, and pull request #41 is open. It starts no more fix of this head until riff host join again. A new head starts a new count. Read the FAIL: gh pr view 41 --comments
```

1. Read the FAIL on the pull request:

   ```sh
   gh pr view 41 --comments
   ```

2. Fix the cause. When you push a new head to the pull request, the
   wave verifies the new head, with no `riff host join`. When its verify
   fails, the fix of the new head gets a new count of 3.
3. To start the fix of the same head again, run this on the host of
   the wave, in your clone of the repository:

   ```sh
   riff host join
   ```

   On another machine, or in the container of your lead, name the host
   of the wave. The line of the wave in `riff wave list` names it, for
   example `runs on host-a`:

   ```sh
   riff host join --host host-a
   ```

### Add a Done when line to an issue

The wave starts a build only for an issue whose body has a line that
starts with `Done when:`, or a Markdown heading `Done when`, with or
without the colon. A session stops at once without that line. For an
issue with no such line, the wave starts nothing, and your lead gets one
message for it.

```mermaid
flowchart LR
    I["an issue of the current wave"] --> Q{"a line that starts<br/>with Done when:<br/>or a heading Done when?"}
    Q -- yes --> S["the wave starts a session"]
    Q -- no --> M["one message to your lead"]
    M --> A["you add the line"]
    A --> S
```

Add the line at the end of the body. This keeps the old text of the
body:

```sh
gh issue view 1264 --json body --jq .body > body.md
printf '\nDone when: riff who shows the wave of each claim.\n' >> body.md
gh issue edit 1264 --body-file body.md
```

A heading counts too. It has one to six `#`, a space, and `Done when`,
with or without the colon. Use it when the body lists the criteria under
a heading:

```sh
gh issue view 1264 --json body --jq .body > body.md
printf '\n## Done when\n\n- riff who shows the wave of each claim.\n' >> body.md
gh issue edit 1264 --body-file body.md
```

The wave will take the issue at its next look. A verify of a pull
request and a rebase need no such line. `riff wave move ITEM --to WAVE`
warns when an item has no line (see
[Move items to another wave](waves.md#move-items-to-another-wave)).

### Find the issues with no Done when line

`riff project init` counts the open issues that have no line that
starts with `Done when:` and no heading `## Done when`, and names them
in a note. A heading `## Done when` counts, with or without the colon,
as it does for the wave. A tracker and a release issue are not in the
note: no session does them. Run it in a clone of the repository.
`--check` changes nothing and enrolls nothing:

```sh
riff project init --check
```

The note comes after the list of the checks. It fails no check, and it
changes no exit code. It names the first 20 issues, and counts the rest.
For example:

```text
2 open issues of acme/app have no "Done when:" line and no "## Done when" heading, so the wave starts no session for them: #12, #13. Add the line to each issue. See "Add a Done when line to an issue" in the book.
```

```mermaid
flowchart LR
    I["riff project init"] --> L["gh issue list:<br/>the open issues"]
    L --> T{"a tracker, a release issue,<br/>a Done when: line,<br/>or a ## Done when heading?"}
    T -- yes --> O["not in the note"]
    T -- no --> N["named in the note"]
```

Add the line to each issue in the note: see
[Add a Done when line to an issue](#add-a-done-when-line-to-an-issue).
The note prints nothing when each open issue has the line. When `gh`
cannot list the open issues, the note says so.

### Let the rollout of the lead run the wave

You need no command for this on a host that joined. When the current
wave has free work, the rollout of your lead asks the riff daemon of its
machine to run the wave of the repository. It asks only when the host
has the part workers (`riff host join`) and no wave of the repository
runs there. On a host that never joined, or that left, the rollout asks
nothing and says nothing: a lead on it only watches. `riff lead start`
starts no wave and no lead.

```mermaid
flowchart LR
    R["the rollout of the lead"] -- "free work waits, the host has the part workers, and no wave runs" --> D["the riff daemon of its machine"]
    D -- "podman run" --> C["a container for each item"]
```

After the ask, your lead gets a note:

```text
thelio: the rollout asked the riff daemon to run the wave of como-technologies/riff: the daemon runs each free item and each verify in a container. See it: riff daemon status
```

When the daemon cannot run the wave, the lead gets one note with the
reason. For example, no daemon runs, the daemon gives no answer in 5
seconds, or the daemon cannot start a container of the session image.
The rollout asks again at its next look (see
[See why the rollout runs no wave](how-it-works.md#see-why-the-rollout-runs-no-wave)).
It looks each 10 seconds.

### Use a second machine

The rollout of your lead asks only the daemon of its own machine. A
second machine takes work in containers when its own daemon runs the
wave of the repository. When the daemon of that machine serves another
repository of yours already, see
[Add a host to the wave](#add-a-host-to-the-wave): you do not log in
there. Else get that machine ready as for `riff run` (see
[Get ready to run an item](#get-ready-to-run-an-item)). Then, in the
clone of the repository on that machine:

```sh
riff host join
```

The claims on riff-server keep the two machines from one item: each
item runs on one machine only. The limit of the containers of each
machine is the limit of its daemon (see
[Set the limit of the host](#set-the-limit-of-the-host)). To stop the
wave of that machine, run `riff host leave` there. Your lead can do
each of these steps from its own machine with `--host` (see
[Manage the daemon of another host](#manage-the-daemon-of-another-host)).

### See the wave

```sh
riff daemon status
```

It shows the limit of the host, each session, each start that waits
for room, and each wave with what it did last. To see the events of a
session, use `riff daemon events NAME` (see
[See the events of a session](#see-the-events-of-a-session)).

#### Watch the wave

For a live view, use `riff top`. It updates by itself, and it shows the
board of the current wave.

`riff wave list` shows the wave at one time. It keeps its read of GitHub
for 60 seconds for each repository on the host. Each run in that time
shows the same read and calls GitHub no more. So a
`watch riff wave list` does not use the limit of GitHub. A read that is
older than 10 seconds has its age on the last line. After 60 seconds, a
run asks GitHub first whether anything changed. A run reads in full, and
costs GraphQL points, in two cases:

- A pull request of the repository is open. GitHub cannot tell that its
  checks changed.
- The last full read is 30 minutes old or more.

In both cases a repository has one full read in 60 seconds at the most.
With no pull request open and no change, a run costs no GraphQL point.
To read GitHub at once, in your clone of the repository:

```sh
riff wave list --fresh
```

The steps that change the waves (`riff wave make`, `rename`, `end` and
`move`) delete the kept read of their repository, so the next
`riff wave list` shows them.

### See which wave runs, and where

In your clone of the repository:

```sh
riff wave list
```

The current wave has the mark `current`, and `runs on HOST` for each
host whose daemon runs its loop. Under each wave come its open items
in the groups of the board of `riff top`: `free`, `held`, `needs`,
`claimed`, `verify`, `stuck`, `tracker`, `question`, `merged` and
`live check`. A merged item has a pull request that merged with
`Refs #N`, and the wave does not start it (see
[What the wave does](#what-the-wave-does)). A held item has
the reason of the lead, and the wave does not start it. An item in
`needs` has its open needs, and the wave does not start it either (see
[Needs](waves.md#needs)). The wave never starts a tracker (see
[Track a group of items](waves.md#track-a-group-of-items)).
An item in `question` waits for the answer of a person (see
[Ask the person a question](#ask-the-person-a-question)). A verify that
waits for the merge of the pull request #N is in the group
`verify waits for #N`, and a rebase that waits for its turn after #N is
in the group `rebase waits for #N` (see
[The order of the verifies of a wave](how-it-works.md#the-order-of-the-verifies-of-a-wave)).
A stuck item has a pull request that cannot merge by itself (see
[See a pull request that cannot merge](#see-a-pull-request-that-cannot-merge)):

```text
Wave 33: Hosts  current  runs on thelio  5 open, 21 closed
  held: #1003 #1008 (VmLck reading at 19:40 UTC)
  claimed: #1103
  tracker: #1248
  question: #1596
  merged: #1104 (in #1120)
Wave 34  2 open, 0 closed
  free: #1106
  needs: #1107 (#1103)
Backlog  61 open, 4 closed
```

When the wave says "no free work now" while items are open, look at
the groups: the items are held, wait for their needs, claimed, in
verify, stuck, trackers, waiting for an answer, or merged.

The lead runs the same command in its container. There, riff reads
the sessions and the holds through the riff daemon of the host.

The list keeps its read of GitHub for 60 seconds (see
[Watch the wave](#watch-the-wave)).

#### Find why the list has no items

When riff cannot read the open issues, `riff wave list` shows the waves
with no items and no hosts. One line on stderr says why. When `gh`
fails, the line has the error of `gh`:

```text
riff: the list has no items and no hosts: gh issue list failed: GraphQL: API rate limit already exceeded for user ID 1.
```

Fix the fault of `gh`. For a rate limit, ask GraphQL for the points that
are left and the time of the reset. Wait for the reset. Then run the
command again:

```sh
gh api graphql -f query='{ rateLimit { remaining resetAt } }'
riff wave list
```

The line "gh gave no open issues of como-technologies/riff" means that
`gh` worked and the repository has no open issue.

`riff top` reads the issues in the same way. When `gh` fails, it keeps
the last issues, and its first line has the error of `gh`:

```text
riff: gh issue list failed: GraphQL: API rate limit already exceeded
```

The line goes at the next good read.

### See the parts of each host

A host has two parts in a repository: `workers` (it joined, and its
daemon runs the wave) and `lead` (a lead of yours runs there). To see
the parts of each host, in your clone of the repository:

```sh
riff who
```

The part `Hosts` of the answer has the line `parts` for each host:

```text
parts como-technologies/riff workers and lead
```

To see the parts of this host, or of another host:

```sh
riff daemon status
riff daemon status --host thelio
```

The daemon keeps the parts in the file `parts.json` of its folder, so a
join and a leave hold over a restart and over an update. At its first
start on a riff with parts, the daemon gives the part `workers` to each
repository whose wave it ran, and the part `lead` to each repository
with a lead on the host. So nothing stops.

```mermaid
stateDiagram-v2
    [*] --> none
    none --> workers: riff host join
    workers --> none: riff host leave
    none --> lead: a lead starts
    lead --> none: the lead ends
    lead --> both: riff host join
    both --> lead: riff host leave
```

### Stop the wave

In your clone of the repository:

```sh
riff host leave
```

The host loses the part workers. The daemon starts no new session for
the repository, and the rollout of your lead asks for no wave there. The
sessions that run go on to their end. The leave holds over a restart of
the daemon and over an update. To give the workers again, run
`riff host join`.

When the host has no other part in the repository, for example a lead,
its daemon also stops serving it. It removes the main clone that it made
for it: no session of the repository runs, and each session clones in
its container. It never removes a clone of yours.

#### See when the host is empty

After `riff host leave`, the sessions of the repository on the host go
on to their end. To see how many are left:

```sh
riff who
```

The block of the host names the repository and the count:

```text
  parts n8behavior/sens-o-matic workers
  leaving como-technologies/riff: 3 sessions go on to their end
```

When the last session ends, the line says `left como-technologies/riff`
until the next look of the daemon. Then the line goes away: the host is
empty. A host with no part in another repository goes away from
`riff who`. The Machines tab of the TUI shows `leaving riff: 3 to end`
under the row of the host: see
[See the hosts in the TUI](how-it-works.md#see-the-hosts-in-the-tui).

### End the sessions of a host now

To end the sessions that run, and free their items:

```sh
riff host leave --now
```

The daemon stops the container of each session of the repository but the
lead. It frees the item of each session on riff-server, so the item is
free work for another host.

```mermaid
flowchart TD
    L["riff host leave"] --> W["the host loses the part workers"]
    W --> N{"--now?"}
    N -- no --> G["the sessions that run go on to their end"]
    N -- yes --> E["the daemon frees the item of each session<br/>and stops its container"]
    G --> P{"another part in the repository?"}
    E --> P
    P -- "no" --> S["the daemon stops serving the repository<br/>and removes the main clone that it made"]
    P -- "yes: a lead" --> K["it serves the repository for the lead"]
```

To stop the work on each host at once, pause the repository with
`riff pause`, and resume it with `riff resume`:

```sh
riff pause
```

### Keep an item from the wave

The wave never starts a held item. A lead holds an item by its exact
name: a hold of `issue-12` stops the build, and a hold of
`verify-issue-12` stops the verify (see
[Hold an item by hand](how-it-works.md#hold-an-item-by-hand)). Run it
in the container of the lead, or in a terminal in the repository:

```sh
riff plan hold issue-12 waits for the word of Mike
```

A hold of `verify-issue-12`, or the label `no-verify` on the issue,
also stops the verify request after the build: the lead gets a note
with the reason (see
[Keep the verify of an item from the workers](how-it-works.md#keep-the-verify-of-an-item-from-the-workers)).

### Hold a pull request for a check on a host

Some checks run only on a host, not in CI: for example a test that
needs the hardware of the host. To keep a pull request from the merge
until that check passed, hold the verify of its item before the verify
starts. With no verify there is no pass, and with no pass there is no
merge:

```mermaid
flowchart LR
    H["riff plan hold verify-issue-12"] --> N["the wave starts no verify,<br/>also when the checks passed"]
    N --> T["you run the check on the host"]
    T --> F["riff plan free verify-issue-12"]
    F --> V["the wave starts the verify"]
    V --> P["the pass turns auto-merge on"]
    P --> M["the pull request merges"]
```

```sh
riff plan hold verify-issue-12 waits for the test on thelio
```

The wave starts no verify of a held item, also when the checks of the
pull request passed. Run the check on the host. When it passed, free
the hold. The wave starts the verify at its next look:

```sh
riff plan free verify-issue-12
```

Auto-merge off does not hold a pull request. The verify starts, and the
pass turns auto-merge on (see
[Turn on auto-merge for a pull request](#turn-on-auto-merge-for-a-pull-request)).
Then the pull request merges at once, also before your check on the
host.

A hold does not end a claim, so it does not stop a verify that runs.
When a verify of the item runs already, hold the item first. Then end
the session of the verify, for example `riff-verify-issue-12-1a2b3c4d`
(see [End one container session](#end-one-container-session)). The
hold keeps the wave from a new start:

```sh
riff plan hold verify-issue-12 waits for the test on thelio
riff daemon status
riff daemon end riff-verify-issue-12-1a2b3c4d
```

### Ask the person a question

A lead that needs a decision of a person asks in the issue, not in a
comment. It writes the questions in the body of the issue, in a section
"Questions for PERSON", as Q1, Q2, and so on. Then it adds the label
`question`:

```sh
gh issue edit 1596 --add-label question
```

From then on, riff waits for the answer:

- The wave starts no build of the issue, and no rebase or fix of its
  pull request. A verify of an open pull request of the issue goes on.
- `riff wave list` and the board of `riff top` show the issue in the
  group `question`, next to `held` and `tracker` (see
  [See which wave runs, and where](#see-which-wave-runs-and-where)).
  The Waves tab of the TUI shows it in each wave (see
  [See the questions of each wave in the TUI](how-it-works.md#see-the-questions-of-each-wave-in-the-tui)).
- riff posts no line in `riff chat` for the question. The Waves tab,
  the Decisions tab and `riff questions` show it (see
  [See all your open questions](#see-all-your-open-questions)).

The person answers in the body or in a comment, and can then mark the
questions as answered (see
[Mark the questions of an issue as answered](#mark-the-questions-of-an-issue-as-answered)).
The lead writes each answer in the body, and a decision as a
requirement. When no question is open, the lead removes the label:

```sh
gh issue edit 1596 --remove-label question
```

One open question keeps the label on. The wave takes the issue at its
next look after the label goes. `riff project init` makes the label in
a new repository, when it is not there.

```mermaid
flowchart LR
    L["the lead: the questions in the body,<br/>gh issue edit --add-label question"] --> G["the group question:<br/>no build"]
    L --> C["the Waves tab, the Decisions tab<br/>and riff questions show the question"]
    P["the person answers<br/>in the body or in a comment"] --> R["the lead records the answer,<br/>gh issue edit --remove-label question"]
    G --> P
    R --> F["the wave takes the issue"]
```

### See all your open questions

riff posts no line in `riff chat` for a question. Three places show
your open questions: the Waves tab of the TUI (see
[See the questions of each wave in the TUI](how-it-works.md#see-the-questions-of-each-wave-in-the-tui)),
the Decisions tab of the TUI (see
[Work through the decisions in the TUI](how-it-works.md#work-through-the-decisions-in-the-tui)),
and `riff questions`. To see each open question for you, in all your
projects, run this in any folder:

```sh
riff questions
```

It lists the open issues with the label `question` in your projects.
riff reads only the projects of the riff (see
[The projects of the riff](how-it-works.md#the-projects-of-the-riff)).
Your projects are the projects in these repositories that riff-server
knows for you:

- each repository where you have a session, live or gone
- each repository where you have a lead, or the notes of a lead
- each repository that a daemon of yours serves
- the repository of your folder

A repository that is no project adds nothing, also when you have a
session in it. The sessions of other people in the riff add no
repository. A project where you have the notes of a lead is there also
when it has no session now. Each line has the repository, the number,
the title and the link:

```text
como-technologies/riff  #1596  Which design for the board?  https://github.com/como-technologies/riff/issues/1596
o/other  #3  Who owns it?  https://github.com/o/other/issues/3
```

riff skips a repository with its issues turned off. When `gh` cannot
read a repository, riff writes no line for it at once. One last line on
stderr names all of them:

```text
riff could not read 2 repositories: A/a, B/b
```

The command exits with 0 when it read at least one repository. It exits
with 1 when `gh` failed for each repository. To see the same issues in
the browser, in one GitHub search over the same projects:

```sh
riff questions --web
```

```mermaid
flowchart LR
    S["riff-server: your sessions,<br/>leads and notes"] --> R["your repositories"]
    F["your folder"] --> R
    P["riff-server: the projects"] --> Y["your projects"]
    R --> Y
    Y -- "gh issue list --label question" --> L["the lines"]
    Y -- "--web" --> B["one search in the browser"]
```

#### Mark the questions of an issue as answered

When you answered the questions of an issue, in its body or in a
comment, tell riff. Run this in a clone of the repository, with the
number of the issue:

```sh
riff questions --answered 1596
```

In another folder, name the repository:

```sh
riff questions --answered 1596 --repo como-technologies/riff
```

riff removes the label `question` of the issue. Then a message wakes
your lead of the repository. The lead records each answer in the body
of the issue:

```text
Removed the label question of #1596 of como-technologies/riff. Posted message 41 to como-technologies/riff. Woke mike@pangolin:riff (4e54d4e5).
```

When the issue has no label `question`, riff changes nothing:

```text
#1596 of como-technologies/riff has no label question. Nothing changed.
```

In the Waves tab of the TUI, select the row of the issue and press `a`,
then `y` (see
[See the open items of a wave](waves.md#see-the-open-items-of-a-wave)).

```mermaid
sequenceDiagram
    participant P as you
    participant G as gh
    participant L as your lead
    P->>G: riff questions --answered 1596
    G-->>P: the label question goes
    P->>L: a message: you answered #1596
    L->>G: the answers go in the body
```

### Set the limit of the host

Each container has its own caps: `--cpus` and `--memory` (see
[Set the caps of a container](#set-the-caps-of-a-container)). These do
not limit the sum. So the daemon keeps one limit for the whole host:
the number of live sessions, a floor of free memory and a floor of
free disk. The daemon starts a session only when fewer sessions than
the limit live, and the free memory and the free disk are at or above
their floors. Each other start waits for room, in order, also a start
of `riff run`. The default is 3 sessions, a floor of 8 GB of memory
and a floor of 20 GB of disk.

To see the limit:

```sh
riff daemon limit
```

To set it, for example 2 sessions and a floor of 12 GB of free memory:

```sh
riff daemon limit --sessions 2 --floor 12
```

The daemon reads the limit at each start: a change counts at once.

### Set the floor of free disk

A build in a session writes its clone, and podman writes the layers of
each container and its volumes. On a full disk, these writes fail with
"No space left on device", and a verify can give a wrong result. So the
daemon starts no session while the free disk is below a floor: 20 GB
by default. The free disk is the free space of the disk of the folders
of riff, `~/.local/share/riff`, and of the storage of podman: the
folder of its images and of the layers of its containers. When they
are on two disks, the disk with less free space counts. When podman
does not say its storage, only the folders of riff count, and the log
of the daemon says why. The lead waits for no room: it starts also on
a full disk.

To see the folder of the storage of podman:

```sh
podman info --format '{{.Store.GraphRoot}}'
```

To set the floor, for example 40 GB:

```sh
riff daemon limit --disk 40
```

`riff daemon status` shows the free disk. Below the floor:

```text
Disk: 5 GB free of 915 GB, at /home/mike/.local/share/riff/daemon. It is below the floor of 20 GB: the daemon starts no session. Make room: riff daemon cache --clear, riff daemon sweep.
```

The line of each wave that waits says why, for example `waits for
room: 5 GB of disk is free, and the floor is 20 GB`. The daemon looks
at the disk each 30 seconds. When the free disk falls below the floor,
the lead of each repository of the host gets one note: the size of the
compile cache, and the folders of the sessions that do not run, at
most 20 of them. To make room:

```sh
riff daemon cache --clear
riff daemon sweep
```

The sweep removes each folder whose work is over, and a clone of an
older riff in each folder whose work is on `origin`: see
[The clone of a session that pushed its work](#the-clone-of-a-session-that-pushed-its-work).
See also [Show or empty the compile cache of the container
sessions](#show-or-empty-the-compile-cache-of-the-container-sessions),
[Remove one folder on purpose](#remove-one-folder-on-purpose) and
[Remove only the clone of a folder](#remove-only-the-clone-of-a-folder).
For another host, add `--host HOST` to each command. When the free disk
is at or above the floor again, the starts go on.

```mermaid
flowchart LR
    S["a start"] --> D{"free disk >= its floor?"}
    D -- no --> W["it waits: the line of the wave says why"]
    D -- yes --> R["the limit of the sessions<br/>and the floor of memory"]
    L["each 30 s: a look at the disk"] --> F{"it fell below the floor?"}
    F -- yes --> N["one note to the lead:<br/>the compile cache, the folders"]
```

### Set the caps of a container

Each new container of the host gets the same caps: its CPUs and its
memory. The default is 8 CPUs and 8 GB. riff sets no build jobs: a tool
reads the CPUs of its container. `riff daemon limit` shows them. To set
them, for example 12 CPUs and 16 GB:

```sh
riff daemon limit --cpus 12 --memory 16
```

The values go in `limit.json` with the limit. A new session gets them
at its start. A session that runs keeps its caps. riff refuses 0.

#### The priority of a session

Each process of a session container runs at the lowest CPU priority,
so a build in a session yields the CPU to the programs of your
desktop. A nice value counts only against the processes of its own
cgroup, and a CPU weight only against the other cgroups of its level.
So riff sets each of them:

- The daemon starts each worker, verify and lead with `nice -n 19`,
  and each process of the container gets nice 19. Each `podman exec`
  of riff runs its command in the container with `nice -n 19` too: a
  takeover, and the short checks of the daemon.
- Each container runs in `riff.slice`, a slice of the systemd manager
  of your user. The slice is next to `app.slice`, where your desktop
  starts your programs. Before each start, the daemon gives the slice
  the CPU weight 1, the lowest. The default weight is 100. So when
  your programs and the sessions all want the CPU, your programs get
  100 parts and the sessions 1.
- conmon, the monitor of podman that holds the container, runs in
  `riff.slice` too, in a scope of its own. It is so when the daemon
  starts the container, and when riff starts it from your terminal.
- Each container also gets `--cgroup-conf cpu.weight=1`: in the slice,
  it yields to podman, conmon and the network.

The priority has no setting. riff writes it in no file of yours:
systemd keeps the weight of the slice in the runtime folder of your
user.

```mermaid
flowchart TD
    M["user@UID.service:<br/>the systemd manager of your user"] --> A["app.slice: weight 100<br/>your programs"]
    M --> R["riff.slice: weight 1"]
    R --> C["each session container:<br/>cpu.weight 1, each process at nice 19"]
    R --> O["libpod-conmon-ID.scope:<br/>the conmon of each container"]
```

To see the CPU weight of `riff.slice` and of each slice next to it:

```sh
grep . /sys/fs/cgroup/user.slice/user-$(id -u).slice/user@$(id -u).service/*/cpu.weight
```

The line of `riff.slice` ends with `:1`, and the line of `app.slice`
with `:100`.

A login over SSH runs in a scope of the system, next to the manager of
your user, not in it. The weight of `riff.slice` does not count against
it: a build of the login and the sessions get one half of the CPU each.
To give a build of an SSH login the lead, start it in `app.slice`:

```sh
systemd-run --user --scope -- cargo build
```

To see the nice value of each process of each session container:

```sh
for name in $(podman ps --filter name=riff- --format '{{.Names}}'); do
  podman top "$name" nice args
done
```

The column `NI` shows `19` on each line. To see the CPU weight of one
container, for example `riff-issue-12-21c026a1`:

```sh
podman exec riff-issue-12-21c026a1 cat /sys/fs/cgroup/cpu.weight
```

It shows `1`. A session that an older riff started keeps its old
priority and its old slice until it ends.

##### See where the conmon of a container runs

To see the cgroup of the conmon of one container, for example
`riff-issue-12-21c026a1`:

```sh
cat /proc/$(podman container inspect --format '{{.State.ConmonPid}}' riff-issue-12-21c026a1)/cgroup
```

It shows one line that ends with
`/user@UID.service/riff.slice/libpod-conmon-ID.scope`, with your user
ID and the ID of the container.

To check the priority of the sessions on your machine, run the live
test of riff in a clone of riff. It starts a worker and a lead in two
ways: as the daemon starts them, and as from your terminal. On a
machine with no rootless podman or no session image, each test says
`skip:` and why:

```sh
cargo test -p riff --test all priority:: -- --nocapture
```

### Set the effort of the sessions

The daemon starts the lead, each work item and each verify with
`claude --effort LEVEL`. The levels are `low`, `medium`, `high`,
`xhigh` and `max`. The default is `xhigh` for the three roles. The
levels go in `limit.json` with the limit. To set them:

```sh
riff daemon limit --effort high
riff daemon limit --effort-verify max
riff daemon limit --effort-lead xhigh
riff daemon limit
```

`--effort` sets work items. With no flag, the command shows the limit
and the three levels. `riff daemon status` shows them too. A new session
gets the levels at its start. A session that runs keeps its effort: in
the lead, use `/effort` to change it. riff refuses a level that Claude
Code does not know. Add `--host HOST` to set the levels on another host.
The model of the sessions comes from `riff.toml`: see
[Set the model of the sessions](#set-the-model-of-the-sessions).

### Show or empty the compile cache of the container sessions

The container sessions of riff share one compile cache of sccache: the
podman volume `riff-sccache`, which the `riff.toml` of riff names. riff
sets no cache in a session, so a repository that names no such volume
has none. To see the size of the volume now:

```sh
riff daemon cache
```

`riff daemon status` shows the same line. The size is the size on the
disk of each file in the folder of the volume. riff counts 1GB as
1024³ bytes, as sccache reads `40G`: 40 × 1024³ bytes. `podman system
df -v` counts 1GB as 1000³ bytes, so its number is about 7% larger: for
example 8.3GB where riff shows 7.7GB.

In rootless podman, the folders of the volume can belong to a user of
the container. Then riff reads them with `podman unshare du`. When
riff cannot read the size, the line says so and gives the reason.

The most size of the cache is the variable `SCCACHE_CACHE_SIZE` in
`riff.toml`: riff keeps no size. To change it, see [Set the env and the
volumes of a session](#set-the-env-and-the-volumes-of-a-session).

To delete each file of the cache:

```sh
riff daemon cache --clear
```

The clear keeps the volume. When you may not delete a file of the
volume, riff deletes it with `podman unshare`. When that fails too,
the clear fails and gives the reason. You can clear while sessions
run: their builds compile what they do not find, and fill the cache
again. Add `--host HOST` to do each step on another host (see
[Manage the daemon of another host](#manage-the-daemon-of-another-host)).

### End one container session

To end one session of the daemon, and free its item at once:

```sh
riff daemon end riff-issue-12-1a2b3c4d
```

`riff daemon status` shows the names. The daemon frees the claim of
the session on riff-server, then stops its container. The item is free
work again at once. riff refuses the lead: end it with
`riff lead restart`, and a new lead starts (see
[Stop the lead](start-a-riff.md#stop-the-lead)).
Add `--host HOST` to end a session on another host (see
[Manage the daemon of another host](#manage-the-daemon-of-another-host)).

### Manage the daemon of another host

Your lead can act on the daemon of each of your hosts, with no SSH.
The daemon of a host has a session of its own on riff-server for each
repository that it serves. The lead asks it through riff-server, and
the reply comes back to the lead.

```mermaid
sequenceDiagram
    participant L as lead on pangolin
    participant S as riff-server
    participant D as riff daemon on thelio
    L->>S: riff daemon limit --sessions 4 --host thelio
    S->>D: wake: the request
    D->>D: the same step as riff daemon limit on thelio
    D->>S: a direct note to the lead: the reply
    S-->>L: riff prints the reply
```

The daemon serves a repository while the host has a part in it: it
joined, or a lead runs on it. Do this once on the other host, in the
main clone of the repository:

```sh
riff host join
```

The daemon keeps it over its restarts and over an update. With `--host`
the daemon of the host makes the main clone itself: see
[Add a host to the wave](#add-a-host-to-the-wave).

Then, from the lead, or from a terminal of yours in the clone of the
repository, add `--host` and the name of the host. Only you in a
terminal and your lead in this repository can use `--host`. The daemon
of HOST refuses each other session, for example a worker.

To see the daemon, its sessions and its waves:

```sh
riff daemon status --host thelio
```

To show or set its limit and caps:

```sh
riff daemon limit --sessions 4 --host thelio
```

To see the events and the view of its sessions, see
[See a session on another host](#see-a-session-on-another-host).

To remove its folders whose work is over:

```sh
riff daemon sweep --host thelio
```

To show or empty its compile cache:

```sh
riff daemon cache --host thelio
riff daemon cache --clear --host thelio
```

To end one of its sessions, and free its item at once:

```sh
riff daemon end riff-issue-12-1a2b3c4d --host thelio
```

To give workers to the repository on that host, or to take them. The
daemon uses its own main clone there, and makes it when it has none (see
[Add a host to the wave](#add-a-host-to-the-wave)):

```sh
riff host join --host thelio
riff host leave --host thelio
```

A leave and a new join clear the spent starts of each item. With
`--now`, the leave ends the sessions that run (see
[End the sessions of a host now](#end-the-sessions-of-a-host-now)).

To start the daemon again on the new riff after `riff update` there:

```sh
riff daemon restart --host thelio
```

The daemon starts again only when it runs no session and no
real-session test. Else it says that it starts again after its last
session. Then `riff daemon status
--host thelio` shows its new pid and build.

riff waits for the reply, prints it, and exits with 1 when the daemon
refused or failed. The refusal names the cause, for example:

```text
refused: "daemon status" comes from the session 193c7051 of mike, which is not the lead of mike in como-technologies/riff. Only mike and the lead act on the daemon of thelio.
```

Each request and each reply is a direct message: no other session and
no other user reads it.

### See a session on another host

Your lead, or you in a terminal, can see the sessions of the daemon of
another host, with no SSH. Only you in a terminal and your lead in this
repository can use `--host`. The daemon of HOST refuses each other
session, for example a worker. Do the step `riff host join` of
[Manage the daemon of another host](#manage-the-daemon-of-another-host)
on that host first. Then run each command in the clone of the
repository.

```mermaid
sequenceDiagram
    participant L as lead on pangolin
    participant S as riff-server
    participant D as riff daemon on thelio
    L->>S: daemon events NAME --after 12
    S->>D: wake: the request
    D->>D: the events after 12, with no secret
    D->>S: a direct note: the page of events
    S-->>L: riff prints the lines, and asks for the next page
```

To follow the events of one session, as `riff daemon events` shows
them on that host:

```sh
riff daemon events riff-issue-12-1a2b3c4d --host thelio
```

It shows the same lines as `riff daemon events` on that host (see
[See the events of a session](#see-the-events-of-a-session)), up to
the end of the session. Ctrl-C ends it: the session goes on. It exits
with 1 when the session failed. The events have no secret: the daemon
took each secret out before it kept them. Your lead can run the same
command in its container: the riff daemon of its host sends the request
for it.

To see the sessions of the daemon of that host, with their state and
their last step, as `riff daemon status` shows them there:

```sh
riff daemon status --host thelio
```

The Sessions tab of `riff` shows the sessions of each host too (see
[Watch the riff](#watch-the-riff)). Its keys `l`, `t` and `x` work only
on the host of the session: run `riff` or `riff takeover` there.

### What the wave does

The daemon waits for room. Then it looks at the wave, and starts the
first free work:

1. The fix items of a broken `main`, then the pull requests with a
   conflict with `main` (see [Run the wave](#run-the-wave)), then the
   pull requests that wait for a verify, then the free items of the
   current wave. It takes the free work as the rollout of the lead
   does. A free item has a `Done when:` line in its body (see
   [Add a Done when line to an issue](#add-a-done-when-line-to-an-issue)).
2. It starts nothing while the riff or the repository is paused. It
   never starts a held item, or an item that a session claims.
3. It never starts a build of a merged item. A merged item has a pull
   request that merged with `Refs #N` (see
   [Leave the issue open for a check after the release](#leave-the-issue-open-for-a-check-after-the-release)),
   or with `Closes #N` in the last hour. GitHub closes the issue of a
   merge with `Closes #N`, but the close can come to the daemon after
   the merge. In that time the wave still sees the issue open, with no
   open pull request. So for one hour after the merge, the issue is
   merged, and gets no comment `Merged in`. After that hour, an issue
   that you open again is free work. `riff wave list` shows a merged
   item in the group `merged`, with its pull request, for example
   `merged: #872 (in #882)`. An item with a `Live:` line is in the
   group `live check` in its place: it waits for its check after the
   release. A merged item with more work waits for the lead: see
   [Start the next pull request of an issue](how-it-works.md#start-the-next-pull-request-of-an-issue).
4. It starts the verify of an item only when no session holds the
   item, and the full check of the head commit is done: each check that
   the ruleset of the default branch requires, but `riff/verify`, has a
   run that ended. A check with no run is not done. A repository with no
   CI has no such check, and its verify starts at once. With a failed
   check on the head, it starts the fix of the check first (see
   [See why a verify waits](#see-why-a-verify-waits)). The verify is a
   new session: an author never verifies its own item.
5. It starts the rebase of a pull request, or the fix of its failed
   check, only when no verify of the same item runs. The verify tests
   the head that the fix replaces. The rebase or the fix starts after
   the verify ends.
6. It starts one item at most 3 times in a run of the wave. A verify
   counts for each head commit of its pull request, and a verify with a
   PASS or FAIL does not count (see
   [See why a verify stopped for a head](#see-why-a-verify-stopped-for-a-head)).
   The fix of a pull request after a FAIL counts for each head commit
   too.
   Then your lead gets a message, and the item waits for you (see
   [Start a spent item again](#start-a-spent-item-again)).
7. It starts nothing while a fact of the machine fails: the sign-in of
   `gh`, or the sign-in of `claude` with 60 minutes or more left. No
   start counts (see
   [When the sign-in of claude ends soon](#when-the-sign-in-of-claude-ends-soon)).

For each item, the daemon does the steps of `riff run` itself: a
worker session, the claim and the start. The session clones in its
container. After the end of a build, it sends the verify request for
the pull request of the branch to your lead, and releases the item.

When riff-server refuses the claim, the daemon ends the new worker
session at once. A pause can come after the look, before the claim.
Then the start does not count as one of the 3, and your lead gets no
message. Another session can hold the item, or the lead can hold it.
`riff who` shows no session that is gone, but riff-server keeps its
claim for 5 minutes after its last keep-alive. So the look can see an
item free that riff-server still gives to another session. Then the
start does not count either, and your lead gets no message. The daemon
claims the item again 30 seconds later at the earliest. For each other
refusal, your lead gets a message.

A verify session gets a clone at the head commit of the pull request.
It checks the work against the `Done when:` line of the issue, or its
heading `## Done when`, and changes nothing. Its start text names both
forms, as the start text of a worker does. Its last reply is the
result: the first line is
`PASS` or `FAIL`. The daemon reports it as `riff verify` does: a
comment on the pull request, the status `riff/verify` of the commit,
and a message to the holder of the item and to your lead. On a pass,
GitHub merges the pull request.

Before each look, the daemon removes the folders of the sessions of
the repository whose work is over (see
[Remove the folders of old sessions](#remove-the-folders-of-old-sessions)).
It asks GitHub about a folder that stays one time in 10 minutes.
For a merged pull request with `Refs #N`, it first adds the comment
`Merged in #PR (COMMIT)` to the issue, when the look did not add it
already (see
[Leave the issue open for a check after the release](#leave-the-issue-open-for-a-check-after-the-release)).

When the daemon stops during a session, the session runs on. A new
daemon takes it up, and does the steps after its end.

#### At a restart of the host

A restart of the host ends the container of each session of the wave.
At its start, the daemon finds each session whose container does not
run. For each one, it does the steps after the end, as for a session
that ended: it releases the item, and ends the old session on
riff-server. Then the wave starts the item again in a new session. You
run no `riff host join`. The 3 starts of an item count again from 0 at
the start of the daemon.

```mermaid
sequenceDiagram
    participant D as the riff daemon
    participant S as riff-server
    participant W as the wave
    Note over D: the host starts again:<br/>the container of issue-12 does not run
    D->>S: release issue-12, end the old session
    S->>W: a change of the plan
    W->>S: claim issue-12: a new session
```

The steps after the end need the keyring. While it is locked, for
example after a login with a security key (see
[At a login with a security key](#at-a-login-with-a-security-key)),
the steps wait, and the daemon tries again each 30 seconds. Until the
steps are done, riff-server still gives the item to the old session,
and the wave starts no session of the item. The first try after the
unlock releases the item, so the wave starts it within a minute of the
unlock. The log of the daemon gets one line for each item at the first
failed try:

```text
riff cannot do the steps after the end of riff-issue-12-1a2b3c4d yet: the OS keyring of thelio is locked or does not answer: unlock it at the desktop. gh uses the same keyring, so gh stops too. riff tries again each 30s: the first try after the unlock releases issue-12 and ends its session on riff-server. Until then, the wave starts no session of issue-12.
```

After the unlock, see these lines, and the claim of each new session:

```sh
riff daemon log --grep 'steps after the end' --grep 'claims issue-'
```

### Find a session that did not end

The daemon ends each of its sessions on riff-server. When riff-server
does not take the end, the daemon logs the error, and tries one more
time. When that try fails too, the log says that the session stays.
Then `riff who` shows the session until riff-server finds it gone, 3
minutes after its last call or keep-alive. Find these lines in the log
of the daemon:

```sh
riff daemon log --grep 'did not end the session'
```

## Run the lead and watch the riff

The lead is a session of the riff daemon too: `claude` in
a container of the session image, with a terminal. conmon, the monitor
of podman, holds the terminal. So the lead runs on when you close your
terminal, and when the daemon stops. The Sessions tab of `riff` shows
each session of the daemon, and attaches your terminal to the lead.
The lead runs in a container.

```mermaid
flowchart LR
    subgraph M["your machine"]
        V["riff: the Sessions tab"] -- "status, each second" --> D["riff daemon"]
        V -- "l: podman attach" --> L["container: the lead<br/>claude with a terminal"]
        V -- "t: podman exec -it" --> W["container: issue-12<br/>claude -p"]
        D -- "podman run -d -i -t" --> L
        D -- "podman run" --> W
    end
    L -- "riff tools, wakes" --> D
```

Get ready as for `riff run` (see
[Get ready to run an item](#get-ready-to-run-an-item)).

### Start the lead

You start no lead by hand: the riff daemon of a host that joined the
project starts it (see
[Where the lead runs](how-it-works.md#where-the-lead-runs)). The lead
needs the claude token of the host. The lead runs for hours, and the
next sign-in of `claude` on the host replaces the sign-in file that a
lead with no token holds. Then that lead fails, and `/login` in it
cannot save. So with no token, `riff daemon status` says
`claude token: not set`, and the daemon starts no lead: the line of its
log names the step. Do this one time on this machine (see
[Give the container sessions a long-lived sign-in of claude](#give-the-container-sessions-a-long-lived-sign-in-of-claude)):

```sh
claude setup-token
riff claude-token
```

Then give workers from this machine, in your clone of the repository.
When the project has no lead, the daemon claims the lead and starts it:

```sh
riff host join
```

The repository must be a project of the riff: else `riff host join`
names the fix, `riff project init`, and starts nothing (see
[A wave and a lead only for a project](how-it-works.md#a-wave-and-a-lead-only-for-a-project)).
The daemon starts the lead of the repository in the container
`riff-lead-OWNER-REPO`, and riff-server makes it the lead. To attach
your terminal to it:

```sh
riff lead start
```

`riff lead start` starts no lead. When the lead runs on another host,
it exits with 1, and names that host and the step there:

```text
riff: the lead of como-technologies/riff runs on thelio, not on this host, and riff lead start starts no lead. To attach to it: ssh thelio, then riff lead start in a clone of como-technologies/riff. To move it here: riff lead move pangolin.
```

With no lead, it says that the riff daemon of a host that joined starts
it, and names `riff host join`. At each attach, `claude` draws its
screen at once: riff first gives the terminal of the container another
size, and the attach gives it the size of your terminal again. When
riff cannot change the size, it says why. Then change the size of your
terminal to see the lead.

To leave the terminal of the lead, press Ctrl-P, then Ctrl-Q. The lead
runs on, and riff says that you left the terminal of the container.

The daemon serves the repository while the lead runs, so `riff who`
shows the host. To end the lead with its notes and get a new lead, run
`riff lead restart` (see
[Stop the lead](start-a-riff.md#stop-the-lead)).
When you type `/exit` in it, its container ends, and the riff daemon
starts the lead again with `claude --resume`, as the same session (see
[Where the lead runs](how-it-works.md#where-the-lead-runs)). Your
terminal leaves the lead, and riff prints:

```text
The lead in the container riff-lead-OWNER-REPO ended. Its riff daemon starts it again, or a host that joined the project starts a new lead. Then riff lead start attaches to it.
The command claude --resume that claude shows works only in the container of the lead. In a new lead, /resume shows the old conversations.
```

`riff lead start` attaches to the lead that started again.

#### The clone of the lead at each start

The lead has a folder of its own: `leads/OWNER-REPO` in the data folder
of riff, with a Claude folder. The Claude folder stays between the
starts of the lead, so the lead keeps the history of its
conversations, and `claude --resume` finds them. When `claude` asks a
question at its first start, answer it once: the Claude folder keeps
the answer. The lead does not count in the limit of the host.

The lead clones in its container, as each session does: see
[Where the clone of a session lives](how-it-works.md#where-the-clone-of-a-session-lives).
At each start of its container, the lead gets a new clone on the
default branch of `origin`: at a new lead, and at a start again after
`riff update` or after `/exit`. A change that the lead did not push
goes with its container: tell the lead to push each change that you
want to keep.

```mermaid
flowchart TD
    S["the container of the lead starts"] --> C["riff relay: a clone from the objects of MAIN/.git and origin-refs,<br/>git fetch origin, on the default branch of origin"]
    C --> L["claude, or claude --resume, in the new clone"]
    L -- "the container ends" --> X["the clone goes:<br/>only what the lead pushed stays"]
    O["leads/OWNER-REPO/clone of an older riff"] -- "the start of a new lead" --> R["it goes, with no git"]
```

An older riff made the clone of the lead on your machine, at
`leads/OWNER-REPO/clone`. The start of a new lead removes it, with each
change in it, and runs no git in it. First the old clone moves to the
name `old-clone` in the folder of the lead. When it cannot move, the
new lead does not start, and riff says why. The error names the move.

##### When the old clone cannot go

A clone of an older riff can hold a file that you cannot remove: a
read-only folder, or a file of another user of the container. Then
riff removes the old clone with `podman unshare`. When that fails too,
the new lead starts all the same. The old clone stays as `old-clone` in
the folder of the lead. A later old clone that
stays gets the name `old-clone-2`, then `old-clone-3`. The log of the
riff daemon gets one line for each old clone that stays, with the
error:

```sh
riff daemon log --grep 'cannot remove the old clone'
```

The sweep of the riff daemon tries again each 10 minutes. To try again
now:

```sh
riff daemon sweep
```

It prints each old clone that it removed, or the error again.

Run no git on your machine in an old clone of the lead: the lead wrote
its git config. riff runs no git there either: it refuses, and the error
names the folder. To get a new lead, with a new clone at the last
commit of `origin`, end the lead with its notes. Then a host that
joined the project starts a new lead:

```sh
riff lead restart
```

#### See what started the lead

Each start of a lead writes one line in the log of the riff daemon of
its host. The line names the cause of the start. `riff daemon status`
shows the same cause on the line of the lead:

```sh
riff daemon status
```

```text
Sessions:
  riff-lead-como-technologies-riff  lead  session cc1b0616-6d1e-4b8a-9f3c-2a7e5d0b4c91  for 15s  lead  cause: the lead loop (no host held the claim lead)
```

From another host, or in the terminal of the lead, name the host of the
lead:

```sh
riff daemon status --host thelio
```

To see each start of a lead in the log of the daemon on Linux:

```sh
riff daemon log --grep "The cause:"
```

```text
The lead of como-technologies/riff starts in the container riff-lead-como-technologies-riff: session cc1b0616-6d1e-4b8a-9f3c-2a7e5d0b4c91. The cause: the lead loop (no host held the claim lead).
```

From the lead, add `--host thelio` (see
[Read the log of the daemon from the lead](#read-the-log-of-the-daemon-from-the-lead)).

| The cause | What started the lead |
|---|---|
| the start of the daemon | The daemon started, and the lead had no container, for example after a reboot. The lead starts again with `claude --resume`. |
| the lead loop | No host held the claim lead, for example after `riff lead restart`, or after the end of the session of the old lead. A new session starts. |
| a start again after a fault | The container of the lead ended by itself, for example with `/exit` or a crash. The lead starts again with `claude --resume`. |
| an update of riff | After `riff update`, the daemon started the lead again on the new riff, with `claude --resume`. |
| a command of a person | `riff lead move`, and who ran it: the person, for example `mike@pangolin:riff`, or the lead of the person. |

`riff lead start` starts no lead, so no line names it.

#### Fix a stale sign-in of the lead

A lead of an older riff can run with no token: it holds the sign-in
file of `claude` of this machine. When `claude` on this machine signs
in again, it replaces that file, and the sign-in of the lead is stale.
riff tells you at each attach of `riff lead start` and of the TUI,
and the riff daemon tells you once in riff chat. Run this on the
machine of the lead:

```sh
claude setup-token
riff claude-token
```

Then type `/exit` in the lead: the riff daemon starts it again with the
token.

The lead runs `claude` with `--dangerously-skip-permissions`. The
container is the sandbox, so the auto mode checker of Claude Code does
not stop the lead. A worker and a verify keep auto mode.

The lead gets the riff tools that talk, and the tools of a lead:
`hold`, `free`, `notes`, `pause` and `resume`. They act on your
riff-server (see
[The riff tools of a session](#the-riff-tools-of-a-session)). It gets
its wakes from `/opt/riff/riff relay watch --follow`, one watch in the
Monitor tool. Claude Code ends a Monitor after 30 minutes at most. The
instructions of its riff tools tell it to start the watch again when the
Monitor ends, and only then. See
[Wake the lead in a container with no restart](how-it-works.md#wake-the-lead-in-a-container-with-no-restart).
It plans the waves with `/opt/riff/riff wave`: see
[Waves](waves.md). riff-server makes it the lead of the project, and
riff tells the old lead. See
[Name the lead](how-it-works.md#name-the-lead).

#### Update the lead on a host that runs no wave of the repository

After `riff update`, the riff daemon starts the lead again on the new
riff (see
[The lead starts again on the new riff](how-it-works.md#the-lead-starts-again-on-the-new-riff)).
It does so on each host with the part lead, with or without the part
workers. It needs no wave of the repository. So a host that must not
run the wave of a repository updates its lead too, for example when the
other person of the repository has a rule that its waves run on other
hosts only. `riff host leave` took the part workers from the host, or no
person ran `riff host join` there. A lead that `riff lead restart` ended
is gone: no update starts it again.

```mermaid
flowchart TD
    A["the lead runs an old riff, and is idle"] --> W{"does the daemon run a wave<br/>of the repository?"}
    W -- yes --> M1["main clone: the one of the wave"]
    W -- no --> M2["main clone: the one that the daemon serves<br/>for the repository"]
    M1 --> S["stop the container, start it again:<br/>claude --resume, no session for an item"]
    M2 --> S
    M2 -. "the daemon serves none" .-> F["one line in riff chat: the lead stays on the old riff"]
```

The start again runs no wave and starts no session for an item. You do
one step, on the host of the lead:

```sh
riff update
```

When the lead is idle, one line in riff chat tells you that the lead
started again. `riff daemon status` shows the lead, and no wave of the
repository:

```sh
riff daemon status
```

The daemon takes the main clone from its own records, not from a file
of the lead: see the row "git: the clone and its alternates" in
[What sessions share](how-it-works.md#what-sessions-share). Suppose the
daemon runs no wave of the repository and serves no main clone of it.
Then the line in riff chat says so, and the lead stays on the old riff.
riff has no step that gives the main clone and starts no session. `riff
host join` in a clone of the repository gives it, and starts a session
for each free item:

```sh
riff host join
```

#### Run a riff command in the terminal of the lead

In the terminal of the lead, type `!` and a command. Claude Code runs
the command in the container of the lead. In the container, `riff` is
the riff of the container, the same riff as `/opt/riff/riff`:

```sh
! riff who
```

A takeover of a session in a container has the same `riff`. The
permission rules of the lead name the path `/opt/riff/riff`, and they
match as before.

### Watch the riff

The Sessions tab of the TUI shows each session of the daemon of this
machine with the sessions of riff-server, and attaches your terminal to
the lead. It is the first tab of `riff`:

```sh
riff
```

The tab asks the daemon each second. A session in a container of this
machine has the mark of its phase: `●` while a turn of `claude` runs,
and `✓` when the turn gave its result. Select it: the detail under the
tree names its container, its phase and its last step, for example:

```text
 container riff-issue-12-1a2b3c4d · works for 5m
 last step: > Bash: just check
```

The Machines tab shows the limit of this host, each start that waits
for room, and each wave: see
[See the hosts in the TUI](how-it-works.md#see-the-hosts-in-the-tui).
The whole tree and each key of the Sessions tab are in
[See what each session does](how-it-works.md#see-what-each-session-does).
These keys act on the containers of this machine:

| Key | Does |
|---|---|
| `l` | Attach to the lead of the repository of the row, else to the first lead. Ctrl-P Ctrl-Q, or the end of the lead, comes back to the tab. On a repository whose wave waits for a lead, a note gives the step: `l` starts no lead (see [The wave waits for its lead](how-it-works.md#the-wave-waits-for-its-lead)). |
| `Enter` on a lead | Attach to that lead. |
| `t` | Stop the turn of the selected session, and take it over, after `y` (see [Take over a session](#take-over-a-session)). |
| `x` | End the selected session, and free its item, after `y`, as `riff daemon end` does. |
| `q`, `Ctrl-C` | End the TUI. The sessions go on. |

After an attach, the row before the last says that you left the
terminal of the lead, or that the lead ended. After a takeover, it says
that the session goes on with its item, or that it ended before the
takeover. The keys work only on a session of this machine: for a session
of another host, run `riff` there. To see another host, see
[See a session on another host](#see-a-session-on-another-host).

The phases of a container session, as the detail and `riff daemon
status` name them:

| Phase | Means |
|---|---|
| `works` | A turn of `claude` runs. |
| `ends` | The turn gave its result. `claude` ends, or waits for its background tasks. |
| `holds for a takeover` | A takeover stops the turn, or waits for its end. |
| `taken over` | A person has the session in a terminal. |
| `lead` | The lead, with its terminal. |

`riff daemon status` prints the same facts in plain lines: each session
with its container, its item, its phase and its last step, the limit
of the host, each start that waits for room, and each wave:

```sh
riff daemon status
```

### Take over a session

You can take over a session that works on an item, for example to
help it or to stop a wrong step. Find the name of its container with
the Sessions tab of `riff` or with `riff daemon status`. Then:

```sh
riff takeover riff-issue-12-1a2b3c4d
```

riff stops the turn of the session at once, also in the middle of a
tool call. `claude` opens in your terminal in a few seconds, in the
container of the session, with the history and the model of the
session (see
[Set the model of the sessions](#set-the-model-of-the-sessions)).
When you are done, type `/exit`. The session goes on with its item:
riff starts `claude -p` again with `--resume`, and tells it that a
person used the session. While you have the session, the quiet limit
of the daemon does not stop it.

In the terminal of the takeover, select text with the mouse, then copy
and paste, as in a plain terminal: `claude` takes no mouse there. When
a program in the container takes the mouse, hold Shift when you use
the mouse. When `claude` ends, riff turns off each mode that a program
in the container can leave on in your terminal, for example the mouse
reports. So your terminal is whole again. The same holds after each
attach to the lead.

riff cannot stop a turn after the result of the session (the state
`ends`), or of a session with an old relay. Then
`riff takeover` says that it waits for the end of the turn.

When you press Ctrl-C before `claude` opens, the session goes on when
`claude -p` ends. When `riff takeover` ends while `claude` is open, for
example when your terminal closes, riff gives the session back at once.
When the daemon restarts during a takeover, the session waits for you:
run `riff takeover NAME` again, and type `/exit`.

A takeover works only for a session of this machine. When you give
`riff takeover` the session ID of a session of another machine, or the
start of it, riff says on which host that session runs.

### Take over a session at the end of its turn

To let the session finish its turn first, add `--at-end`:

```sh
riff takeover --at-end riff-issue-12-1a2b3c4d
```

riff does not stop the turn. `claude` opens when the turn ends. The
first turn of `riff run` can be the whole item.

## Run the real-session test

The real-session test checks a release on a real machine, with your
real home. The static riff of your clone does one scratch item with
`riff run`, the session image that `riff.toml` pins, and a real
`claude`. The tests of `just ci` cannot do this: they give riff a fake
home. Run it before each tag (see [Make a release](#make-a-release)).
First it takes the static riff of your commit, because the daemon runs
that binary in the container as `riff relay`. CI built it for the tree
of the commit, so the test builds nothing when CI did (see
[Take the static riff of CI](#take-the-static-riff-of-ci)).

The test needs podman and the sign-ins of `riff run`: see
[Get ready to run an item](#get-ready-to-run-an-item). In your clone:

```sh
just real-session
```

A lead in a container cannot run it, because podman does not run inside
a container. It asks the daemon of a host with podman. The repository
needs `[release]` in `riff.toml` (see
[Turn on the release cycle](#turn-on-the-release-cycle)):

```sh
riff release test v3.3.0 --host thelio
```

While the test runs, `riff release status` shows
`real-session test: running`. The line `next:` tells you to wait for
it. Do not start it again. To see it run on the host, see
[See the test run on a host](#see-the-test-run-on-a-host).

```mermaid
flowchart LR
    T["just real-session"] -- "a scratch issue" --> G["GitHub"]
    T -- "riff daemon, RIFF_DATA" --> D["the riff daemon of the test"]
    T -- "riff run, RIFF_DATA" --> D
    M["the riff daemon of your machine:<br/>it runs on, the test does not talk to it"]
    D -- "podman run" --> C["container: claude -p<br/>no GitHub: it commits"]
    T -- "push the branch, open the<br/>pull request: your git and gh" --> G
    T -- "check the pull request<br/>and the Gate" --> G
    T -- "check" --> H[("your home")]
```

The test does these steps. The messages name them:

1. Check the host: podman runs rootless, `gh` has a sign-in, and
   `riff image` names the image. The test reads the model of
   `riff.toml` (see
   [Set the model of the sessions](#set-the-model-of-the-sessions)).
   Then the test starts its own riff-server. See
   [Which riff-server the test uses](#which-riff-server-the-test-uses).
2. List the home: the test lists the files of your home.
3. Make the scratch item: an issue in the backlog that adds one line
   to the book. No worker takes an item of the backlog.
4. Keep its verify from the workers: the issue gets the label
   `no-verify`, so riff offers no verify of it to a worker, and
   `riff run` sends no verify request for it. Then the test holds
   `verify-issue-N`. A worker cannot hold an item: when you run the
   test in a worker, or riff cannot hold the verify for another reason,
   the test goes on with a warning, and the label keeps the verify.
   When `gh` cannot put the label on, this step fails. See
   [Keep the verify of an item from the workers](how-it-works.md#keep-the-verify-of-an-item-from-the-workers).
5. Start the daemon: the test starts `riff daemon` of your clone,
   beside the daemon of your machine, and waits until it answers. See
   [When a riff daemon runs already](#when-a-riff-daemon-runs-already).
6. Run the item: `riff run --no-github` does the issue. The session
   gets no token on GitHub, and never yours: the riff-server of the
   test has no GitHub Apps. It commits on its branch, and pushes
   nothing. You see each event of the session. Its line
   `start: model ...` must name the model of `riff.toml`, for example
   `claude-opus-5-5` for `opus`. Else the step fails. See
   [Run an item with no GitHub](#run-an-item-with-no-github).
7. Check the home: the test lists your home again. A new file fails
   the test, outside the paths that the test leaves out (see
   [When another program writes in your home](#when-another-program-writes-in-your-home)).
   A change to a file that riff must not write also fails it. See
   [What the home check compares](#what-the-home-check-compares).
8. Push the branch: the clone of the session went with its container,
   and its commits are in the bundle `out/BRANCH.bundle` of its folder.
   `riff run` checked that bundle, and copied it to `BRANCH.bundle` in
   the folder of the session. The test fetches the branch from that
   copy into the clone of the test, with your git on the host, pushes
   it, and opens the pull request with your `gh`. It runs no git on a
   file that the session can write. The step fails when the session
   made no commit.
9. Find the pull request: the branch of the session has an open pull
   request.
10. Check the change: the pull request adds the line to the book.
11. Wait for the Gate: the job `Gate` of the pull request starts. It
    starts when each part of the Gate ended (see
    [How the Gate runs](#how-the-gate-runs)).

The first step that fails stops the test. Its message names the step
and the reason. Then the test cleans up: it stops its daemon, closes
the pull request and the issue, deletes the branch, cancels its CI
runs, frees the hold, and removes the folder of the session. It also
cleans up when you press Ctrl-C. A second Ctrl-C stops it at once: then
stop the daemon of the test yourself, with the process ID that step 5
shows.

### Take the static riff of CI

`just real-session` runs `deploy/static/fetch.sh` first. It takes the
static `riff` and `riff-server` of the commit of `HEAD`, in this
order:

1. The artifact `static-release-TREE`, else `static-dev-TREE`, of a CI
   run that gives the artifacts of a tree. `TREE` is the git tree of
   `HEAD` (see [Build once for each tree](#build-once-for-each-tree)).
2. The files of the GitHub release of a tag `vX.Y.Z` on `HEAD`. The
   script checks their SHA-256 against `SHA256SUMS`.
3. A build on this host with `just static dev`, when it finds neither.
   A host that is not Linux on x86-64 always builds.

To take the files and no more, run the script. It prints the folder of
the files, and says in which step it found them:

```sh
deploy/static/fetch.sh
```

```text
fetch.sh: taking static-dev-3cb7dddb… of the CI run 42167961348
target/static/fetched
```

A commit that CI did not build, for example one that you did not push,
gets a build on your host.

### See the test run on a host

The test runs in the daemon of the host, so it has no session of
its own. To see it, ask the daemon:

```sh
riff daemon status --host thelio
```

While the test runs, the status has a line of its own:

```text
real-session test of v3.3.0 on 90e36bfd, for 4 min
```

`riff top` and `riff who` show the same line on the line of the host,
and the Machines tab of `riff` in the detail of the host: see
[See the hosts in the TUI](how-it-works.md#see-the-hosts-in-the-tui).
The daemon
counts the test as work: after `riff update`, it starts again on the
new riff only after the test. The line goes away when the test ends.
Then `riff release status` shows the result.

### Which riff-server the test uses

The test never uses the shared riff-server, and it ignores your
`RIFF_SERVER`. The shared server can run an older line of riff than
your clone. Then the first release of a new major line cannot pass: riff
stops with "this riff and its riff-server do not match". So at the end
of step 1, the test starts the `riff-server` that sits beside the
static riff of the commit (see
[Take the static riff of CI](#take-the-static-riff-of-ci)). It
runs in memory, on a free port of `127.0.0.1`. The test gives its
address to the daemon of the test and to each `riff` of the test. A
new riff starts paused, so the test then runs `riff resume --riff` on
it; with no resume, step 6 cannot claim the scratch item. The clean-up
stops the server. Nothing runs by hand:

```sh
just real-session
```

```mermaid
flowchart LR
    T["just real-session"] -- "starts, in memory" --> S["riff-server of your clone<br/>127.0.0.1, free port"]
    T -- "RIFF_SERVER" --> R["riff run"]
    T -- "RIFF_SERVER" --> D["the daemon of the test"]
    R --> S
    D --> S
    X["the shared riff-server: not used"]
```

### When a riff daemon runs already

The daemon that you installed keeps running while the test runs. Do
not stop it, and do not start it again. It keeps its sessions. The
test does not talk to it. Run the test as it is:

```sh
just real-session
```

The test runs the riff daemon of your clone beside your daemon. Each
`riff` of the test gets `RIFF_DATA`, the data folder of the test:
`~/.local/share/riff/real-session`. So the daemon of the test has its
own socket and its own session folders. It keeps them there for the
next run. The clean-up stops only the daemon of the test.

Run one test at a time on a machine. When a daemon of the test runs
already, step 5 fails, and the test does not stop that daemon. Another
test runs, or a test that a second Ctrl-C stopped left its daemon. Let
the other test end, or stop its daemon with the process ID in the
message, and run the test again. Your own daemon does not make this
step fail.

### What the home check compares

riff writes nothing in your home outside its own folders. The home
check makes sure. Before `riff run`, the test keeps two things:

- the path of each file and folder of your home;
- the size, the time of change and the inode of each file that riff
  must not write.

After `riff run`, the test compares your home with them:

| Change | Result |
|---|---|
| A new path, outside the folders that the test leaves out | fails the test |
| A change to a file that riff must not write | fails the test |
| A new, a changed or a removed key in the git config of a clone, outside a section `[branch "NAME"]` | fails the test |
| A change to each other file | does not count |

The files that riff must not write:

| Files | What they are |
|---|---|
| `~/.gitconfig`, `~/.config/git` | your git config |
| `~/.config/gh` | the config of `gh` |
| `~/.profile`, `~/.bashrc`, `~/.bash_profile`, `~/.bash_login`, `~/.bash_logout`, `~/.zshenv`, `~/.zprofile`, `~/.zshrc`, `~/.zlogin`, `~/.zlogout`, `~/.config/fish/config.fish`, `~/.config/fish/conf.d` | your shell files |
| `~/.claude.json`, `~/.claude/settings.json` | the config of Claude Code |
| `.git/hooks` in each git clone of your home | the hooks of git |

A line of a git config can run code at your next git command, for
example `core.hooksPath`, `core.fsmonitor` or an alias. So the test
also reads `.git/config` and `.git/config.worktree` of each git clone
of your home, also of your clone of the test, but not of a clone in
the work tree of another clone. A new section `[branch "NAME"]` does
not count: each `git push -u` of a session writes one. Each other
change of a key fails the test, and the message names the file and
the key:

```text
  /home/ada/src/riff/.git/config (changed: core.hookspath)
```

The test does not read `config.worktree` in `.git/worktrees`, and the
git folders of submodules in `.git/modules`.

Your other Claude Code sessions write in `~/.claude`, `~/.claude.json`
and `~/.claude.json.lock`. There, only a new file that names the
session of the test counts, and a change to `~/.claude.json` counts
only when its text names that session. With `CLAUDE_CONFIG_DIR`, the
test uses that folder and the `.claude.json` in it.

A failed check names each path. A changed file shows `(changed)`.

### When another program writes in your home

The home check fails when another program writes a new file in your
home while the test runs, for example a browser. It also fails when
you change a file that riff must not write, for example your
`~/.bashrc`. The message lists each path. Leave out the folder of that
program, or the file, with `--skip`, and run the test again. Give
`--skip` one time for each path. A relative path is in your home:

```sh
just real-session --skip ~/.mozilla --skip .config/Code
```

The test leaves out these paths with no `--skip`:

| Path | Who writes there |
|---|---|
| `~/.config/riff`, `~/.local/share/riff`, `~/.local/state/riff`, `~/.cache/riff`, and `RIFF_HOME` | riff |
| `~/.local/share/containers`, `~/.config/containers` | podman: the images and the volumes |
| the work tree of each git clone of your home: each path in a folder with `.git` in it, except that `.git`. Your clone and the worktree of the test are such clones too | you and your other sessions: a pull, a build and a test; the build of the test, and the fetch of `riff run` |
| `~/.cache` | the caches of your tools |
| `~/.cargo/registry`, `~/.cargo/git` | cargo: the crates of a build |
| `~/.config/gcloud/logs` | `gcloud`: its logs |
| `~/snap` | the snap apps, for example the Firefox snap |
| `~/.local/state/claude/locks` | each `claude` on your machine |
| `~/.local/share/gvfs-metadata` | GNOME: `gvfsd-metadata` writes there when the desktop touches a file |
| `.claude/worktrees` and `.git` in each git clone of your home, except `.git/hooks`, `.git/config` and `.git/config.worktree`. When your home is itself a git clone, this is also `~/.claude/worktrees` | your other sessions: they build and commit in their worktrees, and git writes in the `.git` of the clone |
| `~/.claude`, `~/.claude.json`, `~/.claude.json.lock` | your other Claude Code sessions (see [What the home check compares](#what-the-home-check-compares)) |

So you can work on the host while the test runs: pull, build and test
in your clones, and run `gcloud`. Your home is not such a clone, also
when it has a `.git`. A clone in the work tree of another clone is
part of that work tree. A new clone outside a work tree fails the
test. In a work tree, the files that riff must not write still count,
and so do `~/.claude` and `~/.claude.json`. For example, when
`~/.config` is a git clone, a change in `~/.config/gh` still fails the
test:

```mermaid
flowchart LR
    R["~/src/riff: a git clone"] --> W["its work tree: src, target and the rest<br/>left out"]
    R --> G[".git: the hooks and the config files count"]
    C["~/.config: a git clone"] --> K["gh, git, fish/config.fish and fish/conf.d<br/>count"]
    C --> O["each other path: left out"]
```

The test uses `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, `XDG_STATE_HOME` and
`XDG_CACHE_HOME` in place of `~/.config`, `~/.local/share`,
`~/.local/state` and `~/.cache` when you set them. It uses
`CARGO_HOME` in place of `~/.cargo`, and `CLOUDSDK_CONFIG` in place of
`~/.config/gcloud`.

#### Leave out a path in the test on a host

When the lead runs the test on a host with `riff release test`, give
`--skip` to that command. The daemon of the host gives each path to
the test. A relative path, and a path in your home, name that path in
the home of the host: `~/.mozilla` in the container of the lead is
`~/.mozilla` of the host. A path cannot have a space:

```sh
riff release test v3.3.0 --host thelio --skip .mozilla --skip .config/Code
```

### Wait longer for the Gate

The test waits 1800 seconds for the job `Gate` to start. To wait
longer:

```sh
just real-session --gate-wait 3600
```

## Add a requirement

Each requirement in `docs/src/requirements.md` has an ID. Add a new
requirement with this command. Give the heading of the section and
the text:

```sh
just req "Sessions" "A session does this thing."
```

The command prints a new ID of 26 digits and capital letters. It wraps
the text at 72 characters and writes the requirement after the last
requirement of the section. It never writes inside another
requirement. Cite the requirement by the same ID in code, tests and
commits. Two people who add requirements at the same time never get
the same ID. So nobody has to agree on a number first.

`just ci` fails with `block-end` when a requirement does not end with a
full stop. A new requirement in the middle of an old one causes this.

To get only an ID, run `just rid`.

The old IDs `R1` to `R232` stay. Never give a new requirement the next
`R` number, and never renumber a requirement.

`just ci` checks the IDs. To run only this check:

```sh
just reqs
```

It reads `docs/src/requirements.md` and
`docs/src/requirements-history.md`. It fails when two requirements have
the same ID, also one on each page, or when a file cites an ID that no
requirement has on either page. It warns when a new ID does not have
that form, for example the next `R` number.

### Name a new requirement in a test

Each new requirement gets a test. Write the ID of the requirement in
its test, or in the rustdoc of the code that holds it, in a file under
`crates/`:

```rust,ignore
/// 01M7CF3P17SDFBB5MY5TP3QXVM: a new requirement that no file under
/// `crates/` names fails.
#[test]
fn a_new_requirement_that_no_file_under_crates_names_fails() {
```

The job `Hygiene` fails a new requirement that no file under `crates/`
names, with the rule `unnamed`. A new requirement has an ID of
`docs/src/requirements.md` at the head of the pull request that neither
page of the requirements has at the merge base. So a move to the
history page, a cut and a new wrap add no new requirement. The error
names each new ID that no file under `crates/` names at the head. A
page of the book does not count.

The pull request of an issue with the label `design` does not get the
rule: a design adds its requirements before its build items add the
tests.

```mermaid
flowchart LR
    B["both pages at the merge base"] --> N{"an ID of requirements.md<br/>at the head that is new?"}
    H["requirements.md at the head"] --> N
    N -- no --> K[ok]
    N -- yes --> D{"the issue has the label design?"}
    D -- yes --> K
    D -- no --> C{"a file under crates/<br/>at the head names it?"}
    C -- yes --> K
    C -- no --> E["unnamed: names the ID"]
```

To check your pull request before the job runs, give its number:

```sh
just hygiene pr 90
```

The check reads the files of the head with `gh api`, so you need no
clone of the pull request.

### Supersede a requirement in part

A new requirement can replace only a part of an old one. Say so in the
new one. Put the ID of the old requirement in place of OLD:

```sh
just req "Sessions" "A session does this other thing. Supersedes OLD in part."
```

In the same change, cut the old requirement in
`docs/src/requirements.md`. Remove or write again each sentence that
the new one replaces, so that its text keeps only the part that holds.
Keep its ID. When no part holds, move it to the history page (see
[Move a superseded requirement](#move-a-superseded-requirement)).

The job `Hygiene` checks the cut on each pull request. It reads
`docs/src/requirements.md` at the merge base and at the head of the
pull request. It fails with the rule `in-part` when the pull request
adds "Supersedes OLD in part" to a requirement, or "Superseded in part
by NEW" to OLD, and the text of OLD stays as it was. A new wrap of OLD
is no cut, and the mark "Superseded in part by NEW" alone is no cut.
The error names OLD and the new ID.

```mermaid
flowchart LR
    B[requirements.md at the merge base] --> P{a new pair: NEW supersedes OLD in part?}
    H[requirements.md at the head] --> P
    P -- no --> K[ok]
    P -- yes --> T{text of OLD changed?}
    T -- yes --> K
    T -- no --> E[in-part: names OLD and NEW]
```

To run the check on your pull request, give its number:

```sh
just hygiene pr 90
```

## Move a superseded requirement

`docs/src/requirements.md` holds the rules of today. When a new
requirement replaces an old one in full, move the old one to
`docs/src/requirements-history.md` in the same change:

1. Cut the old requirement from `requirements.md`.
2. Paste it into `requirements-history.md`, under the same section
   heading. Make the heading there when it is missing.
3. Keep its ID and its text as they are.
4. Add the new requirement with `just req`.

When a new requirement replaces only a part of an old one, the old one
stays in `requirements.md` (see
[Supersede a requirement in part](#supersede-a-requirement-in-part)).

To check the move:

```sh
just reqs
```

It fails with `superseded-in-full` on a requirement of `requirements.md`
that says "Superseded by" or "Replaced by" and does not say "in part".
A citation of the ID finds it on the history page, so nothing else
changes.

## Add a field or a type of the log or the wire

A record of the log, a call and a reply of the wire, and the
checkpoint each have one struct. Do not make a second struct with the
same fields to read or write them. A conversion between two types
names each field of its source: write `let Type { a, b, c: _ } = x;`,
not `x.a` and not `..`. Then the build fails at each place that must
carry a new field.

Each type has a round trip test with each field set. After you add a
field or a type, run the round trips:

```sh
cargo test -p riff-core --lib round_trip
cargo test -p riff-server --lib each_part_of_a_checkpoint
cargo test -p riff-server --test all calls::each_kind_of_record
```

A test fails when a sample leaves out the new field, or when no sample
covers the new type. Add the field to its sample in
`crates/riff-core/src/round_trip.rs`, in `record::one_of_each`, or in
the full checkpoint of the state tests.

```mermaid
flowchart LR
    V[sample with each field] --> W[write JSON]
    W --> R[read it back]
    R --> A[write again]
    A --> C{same JSON?}
    C --> S[schema: each field set,<br>each variant shown]
```

## Check the book

`just ci` builds the book and checks it. To run only this step:

```sh
just book
```

It fails on a missing include file, a missing anchor, or an empty code
block. Each error names its rule and the page:

| Rule | Finds |
|---|---|
| `mdbook` | An `ERROR` line of mdbook, for example a missing file. |
| `include` | An include line that mdbook left in the text. |
| `empty-code` | A code block with no text, for example a missing anchor. |
| `tracked` | A file in git that the build changed. |

To show an include line as an example, put it in a code block and
escape it: `\{{#include file.rs:name}}`. The check skips it.

The theme of the book, `docs/gruvbox`, is not in git. `just book`
installs it when it is missing. The install does not change
`docs/book.toml`. To install the theme again, remove it and build:

```sh
rm -r docs/gruvbox
just book
```

The build must not change a file in git. When `just book` reports the
rule `tracked`, see what changed, and find the step that writes the
file:

```sh
git diff
```

## Check the wrap of the book

Each prose line of a page in `docs/src` is at most 72 characters. No
page of the book has two blank lines in a row.
`just ci` checks both. To run only these checks:

```sh
just wrap
```

An error of the rule `wrap` names the page, the line and its length.
The check skips a code block, a row of a table and a heading. It also
skips a line with only one link or one code span: a wrap cannot make
that line shorter.

An error of the rule `blank` names the page and the second blank
line. Remove that line. The check skips a code block. It reads each
Markdown file in `docs/src` and its subfolders.

## Check the version names

A text, a comment and a page of the book describe the riff of today.
They name no version of riff: write "riff runs each session in a
container", not "riff N runs each session in a container". A version
name is right on the day of a release, and wrong after the next major
release. `just check` and `just ci` run this check. To run only this
check:

```sh
just versions
```

It reads each file in `crates/*/src`, `crates/*/tests` and
`docs/src`, but `docs/src/requirements-history.md`: a requirement
there is old, and its text stays as it was. It fails on `riff N` and
`riff N.M`, also `riff-server N`, also when a line break splits the
name. It reads `docs/src/requirements.md`: the rules of today name no
version. An error of the rule
`versions` names the file, the line and the names. Write the line
again with no version.

A few uses must name a version. Each one is a line in the allow list
`crates/hygiene/versions.allow`:

```text
PATH | TEXT | REASON
```

- PATH is the path of the file.
- TEXT is a part of a line of the file. It holds the version name.
- REASON says why the name stays.

The one allowed kind is a rule between versions with its real text (the
builds that talk). The check fails on a line of the list that allows
no name. Remove that line.

## Check a pull request on GitHub

Each pull request has the same form. The form links the pull request to
its issue and to its wave. A squash merge copies it into the commit on
`main`. This is the body of a pull request for issue 77:

```text
Closes #77

Pause and resume the riff. A new riff starts paused.

Issue: #77
Milestone: Wave 3
```

- The first line links the issue. Use `Closes #N` in the last pull
  request of the issue. Use `Refs #N` in each other one, and when a
  check after the release is left (see
  [Leave the issue open for a check after the
  release](#leave-the-issue-open-for-a-check-after-the-release)).
- The last lines are trailers: the issue, and its wave by the number
  (see [Rename a wave](waves.md#rename-a-wave)). They stand in the last
  block of trailers of the message. Other trailers may stand in the
  block, before or after them: `Co-authored-by:`, `Signed-off-by:` and
  `Generated-by:`. A line of text in the block breaks the rule, and so
  does a paragraph of text after it.
- Keep each trailer line to 72 characters. See
  [Keep a trailer line short](#keep-a-trailer-line-short).
- The body of a pull request of a session ends with two more trailers:
  `Riff-Session:` and `Co-authored-by:`. See
  [Find the commits of a session](#find-the-commits-of-a-session).
- Give the pull request the milestone of its issue. Do not end the
  title with `(#N)`. The squash adds the number of the pull request.

When GitHub makes the squash message, a pull request with a co-author
gets a `Co-authored-by:` line for each one, after a blank line.
`riff verify pass` gives a message of its own: see
[The squash message of a pass](how-it-works.md#the-squash-message-of-a-pass).
`Hygiene` reads the commits of the pull request, and checks the message
that the squash will make. This commit on `main` passes:

```text
Pause and resume the riff (#90)

Closes #77

Pause and resume the riff. A new riff starts paused.

Issue: #77
Milestone: Wave 3

Co-authored-by: Ana <ana@example.com>
```

A pull request with more than one commit also gets the line
`---------` before the `Co-authored-by:` lines, after a blank line.
That line does not end the block of trailers, so a commit with this
end passes too:

```text
Issue: #77
Milestone: Wave 3

---------

Co-authored-by: Ana <ana@example.com>
```

`riff pr open` writes this body and opens the pull request (see
[Open a pull request](how-it-works.md#open-a-pull-request)).

The job `Hygiene` checks each pull request. To check one yourself, give
its number:

```sh
just hygiene pr 90
```

To check the message of a commit:

```sh
just hygiene commit HEAD
```

Each error names its rule. The
[API docs of hygiene](api/hygiene/index.html) list the rules. The rule
`in-part` checks the requirements of the pull request (see
[Supersede a requirement in part](#supersede-a-requirement-in-part)).
The rule `unnamed` checks that a file under `crates/` names each new
requirement (see
[Name a new requirement in a test](#name-a-new-requirement-in-a-test)).

GitHub runs no check on a pull request that has a conflict with
`main`. When `Hygiene` does not run, rebase your branch on `main` and
push it again.

### Keep a trailer line short

The squash merge wraps each line of the body that is longer than 72
characters. It breaks the line at a space, and the rest goes to a new
line with no indent. The new line has no `Key:`, so it ends the block of
trailers. The commit on `main` then has no `Issue:` trailer, and
`hygiene commit` fails it. `hygiene pr` reads the body before the merge,
so it predicts the wrap: it fails each trailer line over 72 characters
with the rule `trailer-wrap`. The error names the line and its length.

```mermaid
flowchart LR
    B["body: Generated-by: ... final review) (78 characters)"] --> M["squash merge"]
    M --> L1["Generated-by: ... final"]
    M --> L2["review)"]
    L2 -- "no Key:" --> E["the block of trailers ends"]
    E --> F["hygiene commit: no Issue: trailer"]
    B -- "hygiene pr" --> T["trailer-wrap, before the merge"]
```

To fix it, shorten the line in the body, and check the pull request
again. A line of text outside the block may be longer: the merge wraps
it, and no rule reads it.

```sh
gh pr edit 90 --body-file body.md
just hygiene pr 90
```

A line `Tests: ...` at the end of a summary is a trailer line too. A
long one breaks the rule. Write tests and results as a plain sentence
in a paragraph of their own, not as a line `Key: value`:

```text
Tests: unit tests of the permissions, the book, the doc tests ...   (too long)

I ran the unit tests of the permissions and the book. They pass.    (a sentence)
```

`riff pr open` runs this check first. When a line of the last block is
too long, it opens nothing, and the error names the rule, the line and
its length. Fix `summary.md`, and run the command again:

```sh
riff pr open --title "Show the wave" --file summary.md
```

The start text of a worker says the same in one line, so a worker
writes its summary in sentences from the start.

### Choose the rules of a repository

The form above is the form of riff. riff reads only two parts of it:
the link line and the trailer `Issue:`. So `riff pr open` in a
repository that is not riff keeps only these two rules. The other rules
are the habits of riff. A repository gets them when its `riff.toml` has
`rules = "riff"` in the table `[hygiene]`. The `riff.toml` of riff has
it.

| Rule | Finds | Other repository | riff |
|---|---|---|---|
| `link` | No link line, or more than one | holds | holds |
| `issue-trailer` | No `Issue: #N`, or one for another issue | holds | holds |
| `keyword` | A closing keyword, for example `Fixes #12` | no | holds |
| `title` | A title that ends with `(#12)` | no | holds |
| `milestone-trailer` | No `Milestone:` trailer | no | holds |
| `trailer-wrap` | A trailer line over 72 characters | no | holds |
| `milestone` | A pull request or an issue with no milestone | no | holds |
| `issue-open` | An issue that is closed | no | holds |
| `unnamed` | A new requirement that no file under `crates/` names | no | holds |

With `rules = "riff"`, the body that `riff pr open` writes has the
trailer `Milestone:`, and a title that ends with `(#12)` breaks a rule.
In a repository with no table, `riff pr open` writes no trailer
`Milestone:`, and it accepts that title. It gives the pull request the
milestone of the issue when the issue has one, and it opens a pull
request for an issue with no milestone. `riff pr open --help` says the
same. The job `Hygiene` of the CI of riff runs each rule on each pull
request of riff, whatever `riff.toml` says. Only the job `Hygiene` and
`just hygiene pr` check `unnamed`: `riff pr open` reads no file of the
pull request.

To ask for each rule in your repository, add the table to `riff.toml`
and merge it with a pull request:

```sh
cat >> riff.toml <<'EOF'

[hygiene]
rules = "riff"
EOF
```

`riff pr open` reads `riff.toml` in your clone. It stops with the file
name when `rules` has another value, or when the file is not TOML.

## Add a member to the council

The council of a verify reviews a change in focused areas, with one
member for each area (see
[The council of a verify](how-it-works.md#the-council-of-a-verify)).
Each member is one file in `.riff/council/` of your repository. To add
a member, write its file, and merge it with a pull request. This member
reviews the time and the memory of riff-server. It joins for a
change of the files of riff-server, or for the label `performance`:

```sh
mkdir -p .riff/council
cat > .riff/council/performance.md <<'EOF'
+++
files = ["crates/riff-server/**"]
labels = ["performance"]
+++

# Performance

You review the time and the memory of riff-server.

## A read of the log reads each line one time

A second pass over the log is a finding.
EOF
git add .riff/council/performance.md
git commit -m "The council gets a member for performance"
riff council list
```

The last command shows `performance` after the default set, with its
file as its source (see
[List the members of the council](#list-the-members-of-the-council)).
Then push the branch, and open its pull request as for each change.

The file starts with a TOML table between two lines `+++`. The key
`files` lists the globs of the paths of the area, and the key `labels`
lists the labels of the area. A member with neither key joins each
council. After the table come a `#` heading with the name of the
member, the text of its area, and one `##` heading for each rule. A
finding names its rule by that heading. The name of the file is the
name of the member: lowercase letters, digits and `-`, with a letter
first, and `.md`.

A file with the name of a member of the default set, for example
`rust.md`, takes the place of that member. The new member joins the
councils of the pull requests after the merge, because the council of a
pull request reads the files of its base branch (see
[See the council of a pull request](how-it-works.md#see-the-council-of-a-pull-request)).

### List the members of the council

`riff council list` shows each member of the council of your
repository: the files of `.riff/council/` at the top of the work tree
over the default set. Run it in your clone:

```sh
riff council list
```

Each row has the name of a member, its source (`riff`, or the path of
its file), the count of its rules, and when it joins: `each council`, or
its globs and its labels. The default set comes first, then each other
member in the order of its name. In a repository with the member
`performance` of the step before, the output starts and ends so:

```text
MEMBER        SOURCE                        RULES  JOINS
design        riff                          4      labels council
...
performance   .riff/council/performance.md  1      files crates/riff-server/**; labels performance
```

When riff cannot read a member file, the command exits with 1, and the
error names the file and the line:

```text
Error: .riff/council/performance.md:1: the file has no table. A member file starts with a TOML table between two lines +++.
```

### Add a rule to a member

Each `##` heading of a member file is one rule. To add a rule, add a
heading and its text at the end of the file, and merge it with a pull
request. In your clone of riff, this adds a pattern to the Rust expert:

```sh
cat >> .riff/council/rust.md <<'EOF'

## A time has a type

A time in milliseconds is a newtype, not a plain `u64`.
EOF
git add .riff/council/rust.md
git commit -m "The Rust expert gets the pattern: a time has a type"
```

In another repository, copy the file of the default set from
[`.riff/council/`](https://github.com/como-technologies/riff/tree/main/.riff/council)
of riff first. Then add the rule to your copy.

## Merge by pull request on GitHub

No session and no person pushes to `main`. Each change goes in by a
pull request. GitHub merges it with a squash when the checks `Gate`,
`Hygiene` and `riff/verify` pass. The ruleset on `main` makes this so.
It has no bypass, also not for an admin.

The project settings of Claude Code (`.claude/settings.json`) also
deny a push to `main` and `gh pr merge --admin` in each session.

Each session uses your GitHub account. So the author of a pull request
can set `riff/verify` on its own commit. The rules forbid it, but
nothing stops it until the sessions have their own GitHub identity
(#97).

### Set up the repository

Run it in a checkout of `main`, once, and again after a change to
`deploy/github.sh`. It is safe to run again:

```sh
just github
```

It turns on auto-merge and squash merge only, and makes or updates
two rulesets:

- `main`: a change needs a pull request and the checks `Gate`,
  `Hygiene` and `riff/verify`. A merge queue with the method `squash`
  merges each pull request: see
  [Turn the merge queue on or off](#turn-the-merge-queue-on-or-off).
  `riff project init` sets the same queue.
- `releases` on the tags `v*`: only the repository admin role and the
  lead App of the riff can create, move or delete a release tag. So the
  lead pushes the tag of a release from its container, and a worker
  cannot. See
  [Who tags and who approves a release](how-it-works.md#who-tags-and-who-approves-a-release).

It reads the App ID of the lead App first, with
`gh api apps/riff-como-technologies-lead`. When GitHub has no such App,
it stops before its first change: make the Apps first, see
[Make the GitHub Apps of riff](start-a-team-riff.md#make-the-github-apps-of-riff).

To see the result:

```sh
gh api repos/como-technologies/riff --jq '{allow_auto_merge, allow_squash_merge, allow_merge_commit, allow_rebase_merge, squash_merge_commit_title, squash_merge_commit_message, delete_branch_on_merge}'
gh api repos/como-technologies/riff/rulesets
```

#### Name another lead App

When the lead App has another slug, put it in `LEAD_APP`:

```sh
LEAD_APP=riff-acme-lead just github
```

### Push an urgent fix to main

Do this in your own terminal, never in a session. Turn the ruleset
off, push, and turn it on again at once:

```sh
ID=$(gh api repos/como-technologies/riff/rulesets --jq '.[] | select(.name == "main") | .id')
gh api -X PUT repos/como-technologies/riff/rulesets/$ID -f enforcement=disabled
git push origin main
just github
```

`just github` sets the ruleset `main` again, with `enforcement`
active.

### Turn on auto-merge

`riff pr open` turns on auto-merge at once, before any other push. Do
not run `gh pr merge` after a push. The pull request keeps auto-merge
on. It waits for `riff/verify`: see
[Wait for the merge](how-it-works.md#wait-for-the-merge) and
[Report a verify](how-it-works.md#report-a-verify). A new commit on
the pull request has no status. It needs a new verify.

### Leave the issue open for a check after the release

A criterion that only the shared riff can test is a check after the
release. Write it in "Done when" as a line that starts with `Live:`:

```markdown
## Done when:

- A test with a fake GitHub: `riff github check` prints the bot.
- Live: an admin runs `riff github check`, and it passes.
```

A line of "Done when" is a line after the "Done when" line or heading,
to the next heading. `Live:` starts the line, after its list mark.

riff then links each pull request of the issue with `Refs #N`, not
`Closes #N`, so the merge leaves the issue open. The start text of a
worker gives the body with `Refs #N`. `riff pr open` writes `Refs #N`
with no `--refs`:

```sh
riff pr open --title "Make the GitHub Apps" --file summary.md
```

`riff pr open` refuses a body with `Closes #N` for such an issue, and
opens nothing. `riff verify pass` refuses a pass of a pull request with
`Closes #N` for such an issue, and reports nothing. The fix: change the
first line of the body to `Refs #N`. Write the new body to a file, and
give it to the pull request:

```sh
gh pr edit 40 --body-file body.md
```

The merge makes the item merged at once. riff reads the last 100
merged pull requests at each look of the wave. An open issue whose pull
request merged with `Refs #N` is no free work, so no session claims it
again: `riff wave list` shows it in the group `live check`. At the
first look after the merge, riff adds the comment `Merged in #PR
(COMMIT)` to the issue, one time (see
[What the wave does](#what-the-wave-does)). To see the comment of issue
12:

```sh
gh issue view 12 --comments
```

The issue closes after its check: see
[The life of a wave](waves.md#the-life-of-a-wave).

## See the tokens of an issue

riff counts the tokens that each claim takes, and the models that did
the work. Run the commands in your clone. They need `gh`.

The tokens of one issue: the total, then each work claim and each
verify claim, with its models:

```sh
riff usage 12
```

Each issue of a wave with its total, and the sum. Give the number of
the wave. The name is not necessary: `3` finds the wave
`Wave 3: Cloud`. For a wave that riff does not find, it shows an
error with the open waves.

```sh
riff usage --wave 3
```

Each session of this machine, with the tokens of each item. The line
`no issue` has the tokens outside each claim, for example of the lead:

```sh
riff usage
```

Each line shows the four kinds of tokens: input, output, cache write
and cache read. A cache read costs much less than an output token.

```mermaid
sequenceDiagram
    participant S as session
    participant R as riff
    participant T as transcript on this machine
    participant I as issue on GitHub
    S->>R: claim issue-12
    S->>R: release issue-12
    R->>T: sum the replies from the claim to the release
    R->>I: one comment with the sum
    Note over I: riff usage 12 sums the comments
```

- riff reads the transcripts of the agent tool on the machine of the
  session. A claim counts from its `claim` to its `release`. A new
  start or the end of the session also ends it.
- Container sessions count too: the sessions of `riff run` and of the
  wave of the riff daemon. At the end of a container session, the
  daemon puts the tokens of its claim on the issue, for a build and
  for a verify. The claim counts from the start of the container to
  its end. When `gh` fails, the session still ends, and the tokens
  stay on the machine.
- `issue-12` and `verify-issue-12` are claims of the issue 12. riff
  puts one comment on the issue for each claim.
- The account of `gh` writes the comment. A session in a container
  with the token of a GitHub App writes as the bot of its role, for
  example `riff-acme[bot]`: `riff whoami` in the session shows that
  bot. Each `riff` command in your terminal, and the riff daemon, write
  as you. A later report of a claim replaces only the comment of the
  same account.
- The numbers are public on the issue. The comment holds the item, the
  kind of the claim, the first characters of the session ID, the
  times, the models and the tokens. It holds no text of a transcript,
  no path and no email.
- Each person who can write a comment can write one with numbers. So
  `riff usage 12` names who wrote each comment that it sums. It takes
  only numbers and names from a comment, and a comment of another
  person never replaces your numbers. Its last line says how many
  comments with the mark it did not count, and why.
- Tokens in a time with two claims of one session count for the claim
  that started last.
- With no `gh`, or for an item that names no issue, the release still
  works. The tokens stay on the machine, and `riff usage` shows them.
- After the merge, `riff pr wait` adds one comment with the total of
  the issue. A later release of a claim of the issue writes that
  comment again. GitHub lets only the account that wrote the total
  edit it. For each other account, the release and `riff pr wait` say
  that the comment of the claim is on the issue, and that the total is
  not updated.
- When GitHub refuses the total comment, riff tries one more time. The
  line names the HTTP status of the reply, when there is one.

### See the tokens in the TUI

The Reports tab of the TUI shows the tokens of each issue of a wave.
Run riff with no command in your clone, then press `6`:

```sh
riff
```

```text
 [Usage]  Audit  Session log
 USAGE OF WAVE 48 · como-technologies/riff · 14.3M tokens in 6 issues
   ISSUE  TITLE                            TOKENS  MODELS
 > #994   Design: the TUI of riff          1.9M    fable 5.1 · sonnet 5.5
   #1590  An idle look asks GitHub first   3.1M    sonnet 5.5
   #1594  riff counts the gh calls         2.4M    sonnet 5.5
   #1599  The wave takes an issue          700k    sonnet 5.5
   #1600  The book tells how to detach     400k    sonnet 5.5
   #1601  Fix the help                     5.7M    sonnet 5.5 · opus 5.5
```

- The Usage report reads what `riff usage --wave N` reads, with the
  same code. It starts with the current wave: the open wave with the
  lowest number. Press `[` or `]` for the wave before or after.
- A row shows the tokens of an issue and its models. The model with
  the most tokens comes first.
- Press `Enter` on an issue to see its claims, as `riff usage 12`
  shows them. `Esc` goes back to the issues.
- The report reads `gh` when it shows with no read yet, after `[` or
  `]`, and when you press `r`, never on a timer. The note line shows
  the age of the read.
- The report is of the repository of your folder. Outside a clone, it
  is of the first of your projects, in the order of `OWNER/REPO`: the
  projects of the Waves tab.
- `←` and `→` show the other reports: the audit (see
  [Audit a wave in the TUI](#audit-a-wave-in-the-tui)) and the log of a
  session (see
  [See the events in the TUI](#see-the-events-in-the-tui)).

### Write the total of an issue again

When an issue has no total comment, for example after a failed
`riff pr wait`, write it again. Run the command in a clone of the
repository of the issue:

```sh
riff usage 12 --total
```

## Check that a wave followed the rules

`riff audit` reads the log of the riff and the forge, and checks that
the sessions followed the flow of a wave. Only an admin can read the
log. Run it in your clone. It needs `gh`. Give the number of the wave.
The name is not necessary.
The lead runs it in its container too: the riff daemon of the host reads
the log for the lead, and riff-server still gives the log only to the
admins.

```sh
riff audit --wave 18
```

It prints each rule with `pass`, `fail` or `not checked`. Rule 1 has a
line for each item of the wave. Each other rule has the number of its
checks that pass, and a line for each check that fails. A line names
the records of the log by their position. Find a record with
`riff-server log` (see "Print the log"). The command exits with 1 when
a rule fails. After the rules comes the count of the faults that a
verify of the wave missed: see
[Count the faults that a verify missed](#count-the-faults-that-a-verify-missed).

| Rule | It checks |
|---|---|
| 1 | Each item has a claim, a pull request, a verify by another session, a merge and a release. No release comes before the merge or a verify result. A worker can release at its verify request. |
| 2 | Each verifier held no other claim, and is not the author. |
| 3 | Each worker had a clear between its last release and its next claim. |
| 4 | No session claimed while the riff or the repository was paused. |
| 5 | No session claimed an item of a later wave, or an item with an open need. |
| 6 | The lead held no claim of a work item. |
| 7 | Each request came from the lead of the user of its sender. |

```mermaid
flowchart LR
    L[log of the riff] -->|the records of this repository| A[riff audit]
    F[forge, with gh] -->|waves, issues, pull requests, verify status| A
    E[forge, with gh] -->|the issues with the label escaped| A
    A --> R[each rule: pass, fail or not checked]
    A --> C[the count of the faults that a verify missed]
```

- A wave starts when it is the current wave: when the wave before it
  ends. It ends when the lead ends it. The audit of an open wave ends
  now. Rule 1 looks at the whole log. The other rules look only at the
  records from the start to the end of the wave.
- The audit sees no text of a message. The log gives it only the mark
  of a message: `request`, `verify request` or `verify result`, from
  the start of its text.
- A rule with nothing to check is `not checked`, with the reason. So
  is a check that the facts cannot prove, for example a claim of an
  item that is in no wave.

### Audit a wave in the TUI

The Audit report of the Reports tab of the TUI runs `riff audit` with
the same code. Run riff with no command in your clone, press `6`, then
`→`, and press `Enter`:

```sh
riff
```

The audit is the heaviest read of the TUI. So it runs only when you
press `Enter`, and again when you press `r`. It shows each rule and the
count of the faults that a verify missed as `riff audit --wave N`
prints them, with `pass` in green, `fail` in red and `not checked` in
yellow. It audits the wave of the Usage report:
`[` and `]` show the wave before or after.

### What the audit sees after a prune

The server keeps the log in chunks. After each checkpoint, it removes
the old chunks that no kept checkpoint needs. So the log of a shared
riff often starts after record 1. The audit then reads the records
that the log keeps, and says where they start:

```sh
riff audit --wave 33
```

```text
The log keeps the records from record 1918 on, from 2026-10-17 09:12 UTC. The checkpoint rule removed the records before it: the audit does not see them.
```

A check that needs a removed record is `not checked`, with the reason:

- The rules 2 to 7, when the wave starts before the oldest kept
  record.
- Rule 1 for an item whose claim is not in the kept records. A fact of
  the forge that is missing, for example no pull request, still
  fails.
- Rule 1 for a release after a verify request, when the start of the
  session is not in the kept records.
- Rule 2 and rule 3 for a claim of a session whose fresh start
  (`process` or `clear`) is not in the kept records. The session can
  hold a removed claim, or owe a clear.
- Rule 4 when the kept records have no pause of the riff, or no pause
  of the repository.
- Rule 6 for a claim, and rule 7 for a request, of a user with no lead
  in the kept records.

The error of a log that does not read never tells you to delete the
state. Only a server that cannot load its state at a start says so.

### Count the faults that a verify missed

A verify can pass a pull request with a fault in it. When a person or a
session finds such a fault later, the lead files an issue for the fault
with the label `escaped`. The body of the issue has a line
`Cause: #PR`: PR is the pull request whose verify passed with the
fault. These issues are the measure of the verify: see
[The levers of a verify](how-it-works.md#the-levers-of-a-verify).

`riff project init` makes the label with the first wave, when the
repository has none. In a repository that has waves, make the label
one time:

```sh
gh label create escaped --description "A fault that a passed verify missed"
```

Write the body of the issue to a file, for example `fault.md`, with
the line `Cause: #2100` at its end. Put the pull request of the passed
verify in place of 2100. Then file the issue:

```sh
gh issue create --label escaped --title "riff top shows no lead line" --body-file fault.md
```

`riff audit` counts the faults that a verify of a wave missed: each
issue with the label `escaped`, open or closed, whose line `Cause:`
names a pull request of the wave. The count comes after the rules, and
names each issue with its pull request:

```sh
riff audit --wave 59
```

```text
Faults that a verify missed: 2
  A measure, not a rule: the issues escaped whose line Cause: names a pull request of the wave.
  #2130: the verify of #2101 passed with the fault.
  #2131: the verify of #2104 passed with the fault.

Issues escaped with no line Cause: #PR: 1
  #2140
```

An issue with the label and no line `Cause: #PR` names no wave, so
the audit of each wave names it apart. Add the line to its body. The
count is a measure, not a rule: it does not change the exit status of
`riff audit`. The Audit report of the TUI shows the same lines: see
[Audit a wave in the TUI](#audit-a-wave-in-the-tui).

## Sign in on this machine

Sign-in uses the OAuth client of the Google Cloud project `como-riff`.
The client exists. To make it again, see
[Make the OAuth client](#make-the-oauth-client).

1. Do [Start a Riff](start-a-riff.md) first.

2. Install the [gcloud CLI](https://cloud.google.com/sdk/docs/install).
   Sign in with a Como account that can read the client secret in
   `como-riff`:

   ```sh
   gcloud auth login
   ```

3. Put the OAuth client in `.env` at the root of your clone. The
   client ID comes from `deploy/cloud/shared.env`, the client secret
   from Secret Manager. Git ignores `.env`:

   ```sh
   . deploy/cloud/shared.env
   secret=$(gcloud secrets versions access latest --secret "$CLOUD_SECRET" --project "$CLOUD_PROJECT")
   printf 'RIFF_OIDC_CLIENT_ID=%s\nRIFF_OIDC_CLIENT_SECRET=%s\n' "$RIFF_OIDC_CLIENT_ID" "$secret" > .env
   chmod 600 .env
   ```

4. Stop the `riff-server` of [Start a Riff](start-a-riff.md) with
   Ctrl-C. Start it again with the settings of `.env`. See
   [Run the server in a terminal](#run-the-server-in-a-terminal):

   ```sh
   set -a; . ./.env; set +a
   riff-server
   ```

   The server log in the terminal must show `sign-in with
   https://accounts.google.com` and `the provider knows the OAuth
   client`. If it shows `nobody can sign in`, the server has no client:
   do step 3 again. If it shows
   `riff-server stops`, Google refused the client. The line says why.

5. Sign in. Your browser opens. Pick your Como account:

   ```sh
   riff login
   ```

6. Start your Claude Code sessions again. A session that started
   before `riff login` has no token.

The user part of your URI is now the part of your email before the
`@`, in lower case. Each character that a URI part cannot hold becomes
`-`: `O'Brien@comotechnologies.io` gets the user `o-brien`. Your user
belongs to your email: no other account can sign in as it.

### Sign out

Remove the sign-in from this device:

```sh
riff logout
```

End each of your sign-ins, on each device:

```sh
riff logout --all
```

### When another account holds your user

Two emails can give the same user, for example `o'brien@` and
`o-brien@`. The first account that signs in holds the user. `riff
login` then stops for the second account:

```sh
riff login
```

```text
riff-server refused the token request: access_denied: the user o-brien
belongs to another account; ask an admin
```

Ask an admin which account holds the user. An admin can end the
sign-ins of that account (`riff logout --all --user USER`), but the
user still belongs to its email. To sign in, use an email that gives
another user.

### When riff cannot read the keyring

`riff` keeps your sign-in in the OS keyring. When it cannot read the
keyring, each command stops with `riff cannot find your user`. The
next lines say why. Unlock the keyring and run the command again. On
Linux, a Secret Service must run, for example GNOME Keyring.

On a machine with no keyring, name your user yourself:

```sh
export RIFF_USER=USER
```

`riff` then sends no token. A server with `--require-sign-in` refuses
it.

### When the keyring is locked

The OS keyring can lock, for example after a crash of
`gnome-keyring-daemon`. Then `riff` stops with this line:

```text
the OS keyring of pangolin is locked or does not answer: unlock it at the desktop. gh uses the same keyring, so gh stops too
```

1. Unlock the keyring at the desktop of the machine. In GNOME, open
   "Passwords and Keys", and unlock the "Login" keyring.
2. Check that `riff` and `gh` can read it:

   ```sh
   riff whoami
   gh auth status
   ```

Then the next command works.

#### At a login with a security key

A login with a security key, for example a YubiKey with `pam_u2f`,
gives no password to the keyring. So the keyring stays locked after
each login and each unlock of the screen. That is normal.

The riff daemon starts after your desktop (see
[When the daemon starts](#when-the-daemon-starts)). It never asks for
the unlock prompt, and it runs no `gh` that would ask for it. It also
runs no `git` that would start `gh` for a credential: a fetch, a clone
or a push of a repository over HTTPS, after `gh auth setup-git`. It
waits for an open keyring, and the waves say `unlock it at the
desktop`. Only a command that you type asks for the prompt.

```mermaid
sequenceDiagram
    participant P as you
    participant K as the keyring
    participant D as the riff daemon
    participant S as riff-server
    Note over K: locked after the login
    D->>K: a read, with no prompt
    K-->>D: locked: the wave waits, no session on riff-server
    Note over D: the lead waits, and keeps its session
    P->>K: gh auth status: the unlock prompt
    P->>K: the password of the keyring
    D->>K: a read at the next look
    K-->>D: the secret: riff and gh work
    D->>S: the session of the daemon: --host reaches it
    D->>D: the lead starts again: claude --resume
```

At each login, unlock the keyring one time. Open a terminal at the
desktop, and run:

```sh
gh auth status
```

Type the password of the keyring in the prompt. Or open "Passwords
and Keys", and unlock the "Login" keyring. You start no service again:
the next look of the daemon reads the keyring. Check it:

```sh
riff daemon status
```

It shows `claude token: set.` when the daemon reads the keyring.

At the same next look, the daemon starts its session on riff-server.
Then the commands with `--host` reach the host again. You run no
`riff host join`. From the lead, or from a terminal on another host,
check it:

```sh
riff daemon status --host HOST
```

While the keyring is locked, the daemon has no session on riff-server.
A command with `--host HOST` then says `no daemon of your user on HOST
serves OWNER/REPO`. The daemon tries again at each look, each 30
seconds. Its log gets one line at the first failure and one line at the
start. `riff daemon status` on the host names each repository with no
session, and why:

```text
riff-server: this daemon has no session for o/r. 12 starts failed in 6m. The last cause: riff cannot find your user. Unlock the keyring, or set RIFF_USER: the OS keyring of thelio is locked or does not answer: unlock it at the desktop. gh uses the same keyring, so gh stops too. riff tries again at each look.
```

To see whether git asks `gh` for a credential, run this in the main
clone of a project:

```sh
git config --get-regexp '^credential\..*helper$'
```

A line with `gh auth git-credential` for the host of
`git remote get-url origin` says that git asks `gh`. While the keyring
is locked, the daemon then runs no such `git`, and says:

```text
riff did not run git fetch -q origin: the OS keyring of pangolin is locked or does not answer: unlock it at the desktop. gh uses the same keyring, so gh stops too
```

A remote over SSH asks `gh` for nothing, so its `git` runs.

##### See that the lead starts again after the unlock

A restart of the host ends the container of the lead. At its start, the
daemon starts the lead again with `claude --resume`, as the same
session, so the lead keeps its conversation (see
[Where the lead runs](how-it-works.md#where-the-lead-runs)). While the
keyring is locked, that start fails. The lead keeps its session, and
the daemon tries again each 30 seconds. The first try after the unlock
starts the lead, so it starts within 30 seconds of the unlock. You run
no `riff lead start` for it. While the lead waits, the daemon starts no
new lead of the project.

The log of the daemon gets one line at the first failed try:

```text
riff cannot start the lead riff-lead-como-technologies-riff again yet: riff did not run gh auth token: the OS keyring of thelio is locked or does not answer: unlock it at the desktop. gh uses the same keyring, so gh stops too. It keeps its session, and riff tries again each 30s: the first try after the unlock starts it with claude --resume.
```

It gets one line at the start:

```text
The lead riff-lead-como-technologies-riff ended. riff starts it again with claude --resume, as the same session.
```

See both lines on the host:

```sh
riff daemon log --grep 'riff-lead-'
```

Then attach to the lead, in your clone of the repository:

```sh
riff lead start
```

When the keyring stays locked for more than 5 minutes, riff-server ends
the claim `lead` of the old session. At the unlock, the daemon claims
the lead for the old session again, and starts no second lead. In that
time, another host of the project can claim the lead and start a new
lead. Then the old lead does not start again, and its session ends.

The items of the wave that ran at the restart start again after the
unlock too (see [At a restart of the host](#at-a-restart-of-the-host)).

##### See that the wakes come again after the unlock

While the keyring is locked, each wave has no stream of the wakes of
GitHub and no stream of the changes of the plan on riff-server. So it
waits up to 30 minutes for its safety look (see
[The safety look and the dropped events](how-it-works.md#the-safety-look-and-the-dropped-events)).
The daemon tries to open the streams again each 30 seconds. After the
unlock, the wakes come again within 30 seconds, with no restart of the
daemon. On the host, check it:

```sh
riff daemon status
```

While a stream does not run, the status names it under its wave, with
the count of the failed starts and the last cause:

```text
Waves:
  o/r  no free work now
    cannot follow the wakes of GitHub on riff-server: 12 starts failed in 6m. The last cause: riff cannot find your user. Unlock the keyring, or set RIFF_USER: the OS keyring of thelio is locked or does not answer: unlock it at the desktop. gh uses the same keyring, so gh stops too. riff tries again each 30s.
    cannot follow the changes of the plan on riff-server: 12 starts failed in 6m. The last cause: riff cannot find your user. Unlock the keyring, or set RIFF_USER: the OS keyring of thelio is locked or does not answer: unlock it at the desktop. gh uses the same keyring, so gh stops too. riff tries again each 30s.
```

After the unlock, these lines go. The first change on GitHub then gives
a fresh last wake in the line `GitHub events of o/r: the last wake 1m
ago`. From the lead, or from a terminal on another host, check it with
the name of the host:

```sh
riff daemon status --host HOST
```

#### When the keyring does not answer

When the keyring shows no unlock prompt, or `gh` hangs, start the
keyring again. Then unlock it at the desktop:

```sh
systemctl --user restart gnome-keyring-daemon
```

riff connects again by itself after a restart of the keyring. Each
riff process, also the riff daemon, opens a new session of the new
keyring at its next call. A restart of `riff.service` is not
necessary. The daemon reads the claude token and the user of each
wave at its next look. Check it:

```sh
riff daemon status
```

It shows `claude token: set.` when the daemon reads the keyring again.

### Count the calls to the keyring

Each process that calls the OS keyring opens a session of the Secret
Service. A GNOME Keyring that gets a new session each few seconds can
grow until it aborts. Then the keyring stays locked. So riff makes few
calls:

```mermaid
flowchart LR
    P[a riff process] -->|first call: one session| K[(OS keyring)]
    P -->|later calls: the kept value| P
    C[riff top, the TUI, riff chat, the look of the wave] -->|gh auth token: one time| G[gh]
    G --> K
    C -->|GH_TOKEN| V[each gh call]
    V -->|Bad credentials, HTTP 401| C
```

- A process opens the keyring at most one time, and reads each secret
  at most one time. Only a refresh of the sign-in reads it again.
- The `gh` calls of `riff top`, of the TUI and of `riff chat` share one
  token. The look of the wave in the riff daemon shares one token for
  each repository.
- riff reads the `gh` token again with `gh auth token` each 10 minutes.
  When GitHub refuses the token with `Bad credentials` or HTTP 401,
  riff reads it again at the next call. Each refusal gives at most one
  new read, and riff does not run the refused call again.

To see the calls of one `riff` command, give it a file in
`RIFF_KEYRING_LOG`. Each line has the process ID and the call, for
example `4242 read sign-in https://riff.example`. A line never holds
the value of a secret:

```sh
RIFF_KEYRING_LOG=/tmp/riff-keyring-calls riff whoami
cat /tmp/riff-keyring-calls
```

To count the sessions that all the programs of a Linux machine open
in 10 minutes, watch the Secret Service. The command reads only the
header of each call, not its body:

```sh
timeout 600 dbus-monitor --session --profile "type='method_call',interface='org.freedesktop.Secret.Service',member='OpenSession'" | grep -c '^mc'
```

To see the locked memory of GNOME Keyring, run the command below. At
8192 kB, the keyring can open no new session:

```sh
grep VmLck /proc/"$(pidof gnome-keyring-daemon)"/status
```

#### After a new sign-in of `gh`

When GitHub refuses the token of `gh`, for example after a revoke, sign
in to `gh` again:

```sh
gh auth login
```

riff takes the new token by itself: at its next call after a refusal,
and at the latest after 10 minutes. A restart of `riff top`, of the TUI
or of `riff.service` is not necessary.

### See the kind of each keyring session

On Linux, riff opens each session of the Secret Service as a plain
session, as `gh` does. A DH session costs GNOME Keyring about 0.6 kB
of locked memory, and the keyring keeps it also after the session
closes. A plain session costs none.

With a plain session, each secret goes over your D-Bus session bus
with no encryption. A process that watches all of that bus sees the
secrets of riff and of `gh`. Only your own processes and root can
watch it, and they can also read the secrets from the keyring itself.

To see the kind of each new session, watch the calls `OpenSession`.
The line after each call is the kind: `plain`, or
`dh-ietf1024-sha256-aes128-cbc-pkcs7` for a DH session:

```sh
dbus-monitor --session "type='method_call',interface='org.freedesktop.Secret.Service',member='OpenSession'" | grep -A1 OpenSession
```

### When riff says the riff has no sign-in

A riff can start again with no sign-in, for example after
[Start a Riff](start-a-riff.md). Then each command stops with
`riff-server at URL has no sign-in, but this machine has an old sign-in
for it`. Remove the old sign-in:

```sh
riff logout
```

Then start your Claude Code sessions again. Your user is now the name
that you log in with on your machine.

### When riff says a session is known as another user

The server keeps one user for each session. A call with the same
session ID and another user fails with `session ID is known as user
USER`. That happens when the session started before `riff login`. Start
the Claude Code session again, as a new session.

### Allow another domain

The accounts of `comotechnologies.io` can sign in, and the admins and
the members (see [Admins and members](#admins-and-members)). To allow
another Workspace domain, add `--allowed-domain DOMAIN` to
`riff-server`.
Give `--allowed-domain` once for each domain, the default domain too.
Two domains do not share a user: `alice@a.com` and `alice@b.com` both
give `alice`, and only the first account gets it.

### Tokens

With an OAuth client, the server refuses each call without a token.
`riff` sends a token on each call when you are signed in. A command that
you type acts as you. Each Claude Code session gets its own token, which
acts only as that session.

Each token works only with the device key of this machine. `riff`
keeps the key in the OS keyring. Use the same server URL for `riff`
(`RIFF_SERVER`) as the server has for itself (`--public-url`, by
default `http://` and the listen address). Else the server refuses
each proof.

### Use another sign-in provider

The default provider is Google. For another OpenID Connect provider,
give its issuer and the OAuth client of riff there. Give
`--client-secret` only when the provider asks for one:

```sh
riff-server --issuer https://login.example.com --client-id ID --client-secret SECRET
```

Without `--client-id`, the server has no sign-in.

## Admins and members

A riff with sign-in has two roles: admin and member. An admin is a
member too. Each admin can invite and remove a member, make a person an
admin, make an admin a member again, and end the sign-ins of another
person. The riff keeps one admin at least.

```mermaid
stateDiagram-v2
    [*] --> Admin: the first sign-in, or riff-server --admin EMAIL
    [*] --> Member: riff invite EMAIL
    Member --> Admin: riff admin add EMAIL
    Admin --> Member: riff admin remove EMAIL, while another admin stays
    Member --> [*]: riff remove EMAIL
```

A person signs in when the person is a member, when the account is in
an allowed domain, or when the riff has no admin. The first person who
signs in to a riff with no admin is an admin:

```mermaid
flowchart TD
    A[a person signs in] --> O{admin or member?}
    O -- yes --> IN[signed in]
    O -- no --> D{allowed domain?}
    D -- yes --> IN
    D -- no --> N{riff has no admin?}
    N -- yes --> IN
    N -- no --> R[refused: ask an admin for an invite]
    IN --> F{riff has no admin yet?}
    F -- yes --> AD[the person is an admin]
```

A riff with sign-in listens only on a loopback address until it has an
admin. So the first person signs in on the machine of the server. To
let the server listen on your network at once, name an admin when you
start it.

### Become the first admin

On the machine of the server, after you start the server with sign-in,
sign in first:

```sh
riff login
```

### Name an admin when you start the server

Name each admin by verified email. Give `--admin` once for each admin:

```sh
riff-server --admin alice@example.com --listen 0.0.0.0:7878
```

`RIFF_ADMINS` holds the same emails, with a comma between two emails.
At each start, the server makes each of them an admin and a member. So
an admin that `riff admin remove` made a member is an admin again at
the next start with that setting. The riff has an admin before the
first sign-in. So the next person who signs in is a member, and needs
an invite or an allowed domain. A name that is not an email names
nobody: the log says so at the start.

With no admin, the server does not start on an address that is not
loopback. It says:

```text
this riff has no admin yet, so it listens only on a loopback address, not on 0.0.0.0:7878. Sign in first on this machine with riff login: the first person is an admin. Or name an admin with --admin EMAIL (RIFF_ADMINS).
```

### Invite a person

A member needs no allowed domain, so a person with a personal Google
account can join. Only an admin can invite:

```sh
riff invite bob@gmail.com
```

It prints the address of the riff (the `--public-url` of the server)
and the lines that the person runs to join. Send them to the person.
Before the invite,
`riff login` stops with `bob@gmail.com is not a member of this riff`.

### Remove a person

It removes the member and ends each sign-in of that person, on each
device. Only an admin can remove:

```sh
riff remove bob@gmail.com
```

A person of an allowed domain can still sign in after a removal. riff
does not remove an admin. It says
`bob@gmail.com is an admin; run riff admin remove bob@gmail.com first`.

### Make a person an admin

Each admin can make a person an admin. The person is also a member:

```sh
riff admin add bob@gmail.com
```

### Make an admin a member again

The person stays a member, but can no longer invite or remove. Each
admin can do this, also for the own role:

```sh
riff admin remove bob@gmail.com
```

The last admin stays. riff refuses, and changes nothing:

```text
bob@gmail.com is the last admin of this riff, and the riff keeps one; make another person an admin first: riff admin add EMAIL
```

### End the sign-ins of another person

An admin can end each sign-in of another person, on each device. The
person stays a member, and can sign in again:

```sh
riff logout --all --user USER
```

## Run the server in a terminal

`riff-server` runs in the foreground, in a terminal. Its log goes to
that terminal. It keeps no settings: at each start, it reads them from
its options and from the environment. `riff-server --help` lists each
option and its `RIFF_*` variable. To run it with sign-in, give it your
OAuth client in the environment:

```sh
export RIFF_OIDC_CLIENT_ID=ID RIFF_OIDC_CLIENT_SECRET=SECRET
riff-server
```

Stop it with Ctrl-C. With a bucket, it saves the state first.

`riff-server` has one command, `riff-server log`. It runs no server:
see [The tools of the log](#the-tools-of-the-log).

- With no OAuth client, an address that is not loopback needs
  `--insecure`. Else the server does not start.
- With sign-in, an address that is not loopback needs an admin:
  `--admin EMAIL`, or a bucket that holds one. See
  [Name an admin when you start the server](#name-an-admin-when-you-start-the-server).

### Read the log of the server

Each line of the log is one JSON object, so that Cloud Logging can
filter it. The field `severity` is `DEBUG`, `INFO`, `WARNING` or
`ERROR`. The field `message` has the text. To read the log as text in
your terminal, use `jq`:

```sh
riff-server | jq -r '"\(.time) \(.severity) \(.message)"'
```

An error in the options comes before the log starts. It is plain text
on stderr.

### Keep the settings in .env

Put the settings in `.env` at the root of your clone, one `NAME=VALUE`
on each line. Git ignores `.env`. Load it into the shell, then start
the server:

```sh
set -a; . ./.env; set +a
riff-server
```

### A riff on your network with no sign-in

A riff with no OAuth client listens only on a loopback address. On a
network that you trust, `--insecure` lets it listen on your network
with no sign-in:

```sh
riff-server --listen 0.0.0.0:7878 --insecure
```

Then each machine that can reach the riff can read and send its
messages with any name, also as your lead. Each message counts as
verified. It warns at start. See
[A riff with no sign-in](how-it-works.md#a-riff-with-no-sign-in). A
riff with sign-in is safer: see
[Run the server in a terminal](#run-the-server-in-a-terminal).

### Update the local server

Build the new binaries. Stop `riff-server` with Ctrl-C and start it
again with your settings:

```sh
just install
riff-server
```

### Test a change without the shared riff

We build riff with riff. So the installed `riff` and `riff-server` are
a release. Only `riff update` changes them. The code under test runs
from its worktree, against a `riff-server` of the same worktree. It
never talks to the shared riff.

A test run never touches the riff of your machine: its sign-in,
keyring, settings or local files. With `RIFF_HOME` set, `riff` keeps
its settings, local files and secrets in that dir, and never opens the
OS keyring. `just test` and `just ci` set `RIFF_SERVER` to
`http://127.0.0.1:9`, where nothing listens, so a test reaches neither
the shared riff nor the riff of your machine. Each test runs `riff`
and `riff-server` through the helper crate `isolated`: a temp home of
its own for each test, and the same `RIFF_SERVER` unless the test
names its own server. A test fails a test file that runs a binary of
riff without the helper. Your home can be a git repository, and a
worker has its `TMPDIR` in your home. So `.cargo/config.toml` sets
`TMPDIR` to `/var/tmp` for each cargo run in the repository, also a
plain `cargo test`. A unit test or a
doc test that needs a dir outside each git repository uses
`isolated::outside_git()`, not `tempfile::tempdir()`. A test writes
a fake program as "Write a fake program" says. A unit test that uses
the keyring calls `secrets::mock_store()` first.
A doc test that drops a lock, and then checks that the lock is free, is
a `standalone_crate`.

A criterion that only the shared riff can test is a check after the
release. Its item stays open until the release of the wave. See
[Waves](waves.md).

## Save the state in a bucket

Without a bucket or a directory, `riff-server` keeps its log only in
memory. A restart loses all threads, claims and members. With
`--bucket` (`RIFF_BUCKET`), the server writes each change to the log in
a Cloud Storage bucket. At start, it loads the newest checkpoint and
replays the log after it:

```sh
riff-server --bucket como-riff-state
```

The server gets its access token from the metadata server of Cloud
Run. So the server works with a bucket only on Cloud Run. The service
account of the server must have write access to the bucket.
[The tools of the log](#the-tools-of-the-log) also work with a bucket
from your machine.

With a bucket, the server loads the checkpoint and replays the log at
start. Then it opens its port, takes the lease, waits 15 seconds, and
serves. Until it serves, each call gets 503. Only one server serves
from a bucket. When a new server takes the lease, the old one closes
its port at once, and exits after its last checkpoint, at most 10
seconds later. A server that cannot load opens no port and takes no
lease, and the old one serves on. See
[how it works](how-it-works.md#a-restart-with-a-bucket).

### Start again with an empty state

`riff-server` migrates only the saved state of release 0.8.0 (see
[Go live with release 1.0.0](#go-live-with-release-100)). When it
cannot read an object of the bucket, it stops at start, before it takes
the lease. An old instance that still runs serves on. With no old
instance, Cloud Run starts the server again and again, and each call
gets 503. The log shows
`riff-server stops: cannot read the saved object`, with the name of the
object and the reason (see [See the shared log](#see-the-shared-log)).

Remove the old state, and start again with an empty bucket. Stop the
shared server first, so that no server saves the old state again:

```sh
riff cloud delete shared
gcloud storage rm 'gs://como-riff-state/**'
riff cloud deploy shared vX.Y.Z
```

Put the release that ran in place of `vX.Y.Z`. `riff cloud list` shows
it.

The new state has no threads, sessions, claims or members. The deploy
makes the email of `RIFF_OWNER` an admin again. Each person signs in
again with `riff login`, and an admin invites each member again.

## Keep the state in a directory

For local work, `--dir` (`RIFF_DIR`) keeps the log, the checkpoints,
the sign-ins (`signins.json`) and the lease as files in a directory. It
works as a bucket: the server loads the checkpoint and replays the
log, then opens its port, waits 15 seconds for the lease, and then
serves:

```sh
riff-server --dir ~/.local/state/riff-server
```

The log is in `log/` of the directory, one file for each chunk. The
checkpoints are in `checkpoint/`. To start again with an empty state,
stop the server and remove the directory.

With `--dir`, the port of the server is closed for the first 15
seconds. Wait for the line `riff-server listens on` in the log before
you run the first `riff` command. A `riff` that runs already, for
example `riff relay watch`, waits through a restart by itself.

## The tools of the log

`riff-server log` reads and repairs the log of a riff. It runs no
server. Name the store with `--dir DIR` or `--bucket BUCKET`, before or
after the command.

### Print the log

`riff-server log` prints each record as one line of text: the
position, the time, the kind of the change, its facts and its cause.
The cause is the kind of the command and its caller.

```sh
riff-server log --dir ~/.local/state/riff-server
```

```text
1  2026-09-30T12:00:00Z  pause_set  the riff  paused  (make_riff, the server)
2  2026-09-30T12:00:01Z  joined_thread  acme/app by riff://ann@heron/acme/app?session=s1  (register, the session ann/s1)
3  2026-09-30T12:00:02Z  pause_set  the riff  running  (resume, the session ann/s1)
4  2026-09-30T12:00:05Z  claimed  issue-7 in acme/app by riff://ann@heron/acme/app?session=s1  (claim, the session ann/s1)
5  2026-09-30T12:00:09Z  posted  acme/app #1 note from riff://ann@heron/acme/app?session=s1, woke 0: "started: issue-7"  (post, the session ann/s1)
```

A record from before release 1.0.0 has no cause. Its line ends with
`(cause not known)`.

To print only the records from a position, add `--from`:

```sh
riff-server log --from 1200 --dir ~/.local/state/riff-server
```

### Find who did what

Each change of the riff is a record of the log, and each record names
its cause. So the log shows who made each change. To find each change
of one item, or each change of one session:

```sh
riff-server log --dir ~/.local/state/riff-server | grep issue-7
riff-server log --dir ~/.local/state/riff-server | grep 'the session ann/s1)'
```

### Find who changed the people

The people of the riff are records of the log too: who joined, and who
is a member or an admin. To find each change of one person, or each
change that one person made:

```sh
riff-server log --dir ~/.local/state/riff-server | grep bob@gmail.com
riff-server log --dir ~/.local/state/riff-server | grep 'the person ada)'
```

```text
12  2026-10-01T12:00:00Z  person_joined  ada@gmail.com as ada  (admit, the sign-in ada@gmail.com)
13  2026-10-01T12:00:00Z  member_invited  ada@gmail.com  (admit, the sign-in ada@gmail.com)
14  2026-10-01T12:00:00Z  admin_set  ada@gmail.com is an admin  (admit, the sign-in ada@gmail.com)
15  2026-10-01T12:01:00Z  member_invited  bob@gmail.com  (invite, the person ada)
21  2026-10-01T12:09:00Z  member_removed  bob@gmail.com  (remove, the person ada)
```

| Record | Meaning |
|---|---|
| `riff_made` | The riff has its ID. |
| `person_joined` | An email signed in for the first time. It holds its USER. |
| `member_invited`, `member_removed` | An email is a member, or it is not. A removal ends each sign-in of the person. |
| `admin_set` | An email is an admin, or a member again. |
| `owner_set`, `owner_asked`, `owner_denied` | Records of an old log, from the owner role. An `owner_set` with an email makes that email an admin. The other records change nothing. |
| `signins_ended` | Each sign-in of a person ended: `riff logout --all`. |

An email is in a record, and in the answer to a member. It is in no
line of the log of the server: the line of a refused change of the
people has its `code` and no `reason`.

A command that changed nothing has no record. `riff-server` writes one
line to its own log for it, with the field `result`:

| `result` | Meaning |
|---|---|
| `refused` | The server refused the command. The line has the `code` and the `reason`. A change of the people has no `reason`. |
| `no_change` | The server took the command, and nothing changed. |
| `failed` | The server did not write the change, and stopped. The severity is `ERROR` when the write failed. It is `WARNING`, with the `reason`, when the server stopped first. |
| `denied` | The server refused the token of the call, or the call had none. The line has the `path` of the call. |
| `dropped` | The server refused more calls than it writes `denied` lines for. The line has the `count` of the lines that it did not write, and `counts`: the count of each code. |

```mermaid
flowchart LR
    C[a command] --> Q{did it change the riff?}
    Q -->|yes| R["records in the log:<br/>riff-server log"]
    Q -->|no| L["one line in the log of the server:<br/>result"]
```

To find these lines, keep the log of the server in a file, and filter
it with `jq`:

```sh
riff-server | tee -a server.log
jq -c 'select(.result == "refused")' server.log
jq -c 'select(.result == "denied")' server.log
```

```text
{"severity":"INFO","time":"2026-10-01T12:00:00.000Z","message":"refused","target":"engine","caller":{"session":"bob/b1"},"command":"claim","result":"refused","code":"held","reason":"ann@heron:app (s1) holds issue-7 in acme/app."}
{"severity":"INFO","time":"2026-10-01T12:00:03.000Z","message":"denied","target":"engine","named":{"session":"bob/b1"},"proved":false,"path":"/v1/claim","result":"denied","code":"bad_token"}
```

- `caller` is the caller that the token proved. `key` is the
  thumbprint of the device key of that token. It is not a secret.
- `named` is the caller that a refused call named. No token proved it.
- No line holds the body of a message, a token or an email.

For the shared server, filter the shared log:

```sh
riff cloud log shared --filter 'jsonPayload.result="refused"'
```

The log keeps its records for about 30 days.

### Find how many refused calls have no line

The server writes at most 100 `denied` lines in 10 seconds. It keeps
20 of them for a call with a valid token (`not_you`, `bad_proof`). So
a flood of calls with no token does not hide a member that acts as
another session. For each 10 seconds with more refused calls, it
writes one `dropped` line. Its `count` is the number of `denied` lines
that it did not write. Its `counts` holds that number for each code:

```sh
jq -c 'select(.result == "dropped")' server.log
```

```text
{"severity":"WARNING","time":"2026-10-01T12:00:10.000Z","message":"dropped","target":"engine","count":920,"counts":{"no_token":918,"not_you":2},"result":"dropped"}
```

To see the codes of each window:

```sh
jq -c 'select(.result == "dropped") | {time, counts}' server.log
```

For the shared server:

```sh
riff cloud log shared --filter 'jsonPayload.result="dropped"'
```

### Check the log

`riff-server log verify` reads each checkpoint, and each chunk from the
oldest kept checkpoint. It names each object and each line that does
not read, and each gap in the positions. It exits with 1 when it finds
a problem.

```sh
riff-server log verify --dir ~/.local/state/riff-server
```

A good log gives one line:

```text
The log reads: 3 chunks, 1234 records from position 1 to 1234, 1 checkpoint.
```

A bad log gives one line for each problem, then the last good position
and the command that shows each record after it:

```text
/home/ann/.local/state/riff-server/log/00000000000000001201.jsonl line 3: EOF while parsing a value at line 1 column 30
1 problem in 3 chunks and 1 checkpoint. The last good record of the log is at position 1201.
To see each record after it, and the command that removes them, run: riff-server log cut --after 1201
```

### Cut the log

A cut loses each change after a position. It has two steps: a dry
run, then the cut.

#### See what a cut removes

`riff-server log cut --after POSITION` removes nothing. It prints each
record and each checkpoint that the cut removes, the threads of these
records, and the command that removes them.

```sh
riff-server log cut --after 1201 --dir ~/.local/state/riff-server
```

```text
1202  (a line that does not read: EOF while parsing a value at line 1 column 30)
1203  2026-09-30T12:00:05Z  claimed  issue-7 in acme/app by riff://ann@heron/acme/app?session=s1  (claim, the session ann/s1)
A cut removes 2 records and 0 checkpoints after position 1201. Threads: acme/app.
This run removed nothing. To remove them, stop the server and run: riff-server log cut --after 1201 --yes
```

#### Remove the records

Stop the server first. Then add `--yes`:

```sh
riff-server log cut --after 1201 --yes --dir ~/.local/state/riff-server
```

```text
1202  (a line that does not read: EOF while parsing a value at line 1 column 30)
1203  2026-09-30T12:00:05Z  claimed  issue-7 in acme/app by riff://ann@heron/acme/app?session=s1  (claim, the session ann/s1)
Removed 2 records and 0 checkpoints after position 1201. Threads: acme/app.
```

A cut also ends each sign-in that started after the new end of the
log. At its next start, the server drops these sign-ins, and each
sign-in of a person that the log does not know after the cut. Each
such person signs in again with `riff login`.

The command keeps only the good part of the log: its first records
that read and have the right positions, up to the position. It removes
each line after the first problem, also a line with a lower position,
and each later chunk. So a line that it prints never stays, and the
log reads after the cut. When the position of a removed line stays in
the log from an earlier chunk, the line says so.

The command refuses a position before the oldest kept checkpoint when
the chunks before that checkpoint are gone, so no start can replay
them. While the log still starts at position 1, it cuts, and deletes
each checkpoint after the position.

#### When the cut refuses: a server holds the lease

With `--yes`, the command refuses while a server holds the lease of
the store. The refusal names the instance of the server:

```text
riff-server: cannot cut: the server instance 5f0c…e1 holds the lease, and wrote it at 2026-09-30T12:00:05Z. Stop the server first. A lease ends when its server shuts down, or 90 seconds after its last write.
```

```mermaid
stateDiagram-v2
    [*] --> live: a server takes the lease
    live --> live: the server writes the time, each 30 s
    live --> ended: the server shuts down (Ctrl-C, SIGTERM)
    live --> ended: 90 s with no new time
    ended --> live: a server takes the lease
```

- After Ctrl-C or `riff cloud delete shared`, the lease ends at once.
  Run the command again.
- After a server that stopped with no shutdown, for example a crash,
  wait 90 seconds. Then run the command again. It waits 10 seconds
  more, before it reads the log.
- The server logs the ID of its instance at start: `took the lease
  as`.
- The command reads the time in the lease with the clock of your
  machine. Your clock can be at most 50 seconds ahead of the clock of
  the server. Check your clock before a cut on the bucket.
- A lease that an old riff-server wrote has no time, so it does not
  end. The refusal names the lease object. Stop the server, delete the
  object, and run the command again:

  ```sh
  gcloud storage rm gs://como-riff-state/lease
  ```

  A server that still runs stops when the object is gone.

On Cloud Run, the server needs CPU that is always on
(`--no-cpu-throttling`) and exactly one instance. Then it writes the
time also when it gets no call. `riff cloud deploy` sets both.

#### The cut takes the lease

With `--yes`, the command takes the lease for the time of the cut, with
an ID of its own that starts with `cut-`. It ends the lease after the
cut. A dry run does not write the lease.

```mermaid
sequenceDiagram
    participant I as old server
    participant S as store
    participant T as log cut --yes
    Note over I: does not run for 95 s
    T->>S: read the lease: the ID of the server, 95 s old
    T->>S: write the lease: the ID of the cut, only when not changed
    Note over T: waits 10 s, reads the lease again
    T->>S: remove the records
    T->>S: end the lease of the cut
    Note over I: runs again
    Note over I: its lease is 95 s old: it exits with an error
```

- A server that did not run for some time, for example a stopped
  process or a machine that slept, holds the removed records in its
  memory. It finds the ID of the cut in the lease, or it finds that its
  own lease is 90 seconds old. It then stops for good and serves no
  more. In the second case, `riff-server` exits with an error, so that
  Cloud Run starts a new instance, which loads the log from the store.
- When a server writes the lease at the same time as the cut, the cut
  refuses and removes nothing.
- Start no server during a cut. When a server took the lease during
  the cut, the command names it and exits with 1. Stop that server,
  then check the log again.

### Use the tools on the bucket

On your machine, a tool takes the access token of your Google sign-in.
Sign in once with gcloud. Your account must have access to the objects
of the bucket.

```sh
gcloud auth login
riff-server log verify --bucket como-riff-state
```

On Cloud Run, a tool takes the token of the metadata server, as the
server does.

`--bucket` and `--dir` do not go together, also from the environment.
When your shell sets `RIFF_DIR`, remove it for the command:

```sh
env -u RIFF_DIR riff-server log verify --bucket como-riff-state
```

### Go back to a position

When the server cannot load its log, or the log holds a bad change, cut
the log before the bad record.

```mermaid
flowchart LR
    S[stop the server] --> V[log verify:<br/>the last good position is P]
    V --> D[log cut --after P:<br/>a dry run, names each record]
    D --> C[log cut --after P --yes:<br/>removes them]
    C --> R[start the server:<br/>it replays up to P]
```

For a server on your machine, stop it with Ctrl-C. Then run:

```sh
riff-server log verify --dir ~/.local/state/riff-server
riff-server log cut --after POSITION --dir ~/.local/state/riff-server
riff-server log cut --after POSITION --yes --dir ~/.local/state/riff-server
riff-server --dir ~/.local/state/riff-server
```

For the shared server, stop the service first, so that no instance
writes the log. Then deploy the release that ran, `vX.Y.Z`. `riff cloud
list` shows it:

```sh
riff cloud delete shared
riff-server log verify --bucket como-riff-state
riff-server log cut --after POSITION --bucket como-riff-state
riff-server log cut --after POSITION --yes --bucket como-riff-state
riff cloud deploy shared vX.Y.Z
```

The bucket keeps each older version of an object for 7 days. So you
can get back an object that a cut deleted:

```sh
gcloud storage ls --all-versions 'gs://como-riff-state/log/**'
gcloud storage cp 'gs://como-riff-state/log/NAME#GENERATION' gs://como-riff-state/log/NAME
```

## Set up the cloud project

Do this once, for the team. The project `como-riff` exists: use these
steps only to make it again.

The Google Cloud project `como-riff` holds each cloud resource of
riff. `deploy/cloud/shared.env` holds its settings. The repository is
public.
Put no email address, billing account ID or organization ID in it.

Install the [gcloud CLI](https://cloud.google.com/sdk/docs/install).
Sign in with your Como account:

```sh
gcloud auth login
```

Make the project once. The first command shows the ID of the
organization:

```sh
gcloud organizations list
gcloud projects create como-riff --organization ORGANIZATION_ID
```

Link a billing account to the project. The first command shows the
accounts that you can use:

```sh
gcloud billing accounts list
gcloud billing projects link como-riff --billing-account BILLING_ACCOUNT_ID
```

Then make the resources of riff in the project:

```sh
riff cloud create shared
```

The command checks each resource first, so you can run it again.
It makes the bucket `como-riff-state` and four service accounts.
`riff-server` runs as `riff-server`. That account can read and write
only the bucket, and read only the client secret. Cloud Build builds
the image as `riff-build`.
CI signs in as `riff-deploy`, from `main` and from the tags `v*` of the
repository only. When the identity provider exists, the command sets
this condition on it again. The CI job `Check the deploy` signs in as
`riff-check`: see
[Let CI read the log after a deploy](#let-ci-read-the-log-after-a-deploy).

The bucket is a standard bucket with object versioning: it keeps each
older version of an object. It has two lifecycle rules. One rule
deletes an older version after 7 days. The other rule deletes each
thread object 30 days after its last change.

The service gets 1 GiB of memory, because `riff-server` keeps the state
in memory. Each deploy sets it. When a service runs with another limit,
the setup sets it at once: Cloud Run then starts a new instance.

### See the lifecycle rules

```sh
gcloud storage buckets describe gs://como-riff-state --project como-riff \
  --format 'json(lifecycle_config,versioning_enabled)'
```

The output shows versioning on, and two `Delete` rules: one with `age`
30 and the prefix `threads/`, and one with `daysSinceNoncurrentTime` 7.

### Let CI read the log after a deploy

The checks of the Cloud Run log after a deploy need no sign-in of a
person. The CI job `Check the deploy` signs in to Google Cloud as
`riff-check`, with the identity provider of GitHub and no key. Only a
job of a tag `v*` signs in as it. Its only role is
`roles/logging.viewer`: it reads the log, and changes nothing.

```mermaid
flowchart LR
    J[a job of the repository] --> P{main or a tag v*?}
    P -- no --> N[no sign-in]
    P -- yes --> T{a tag?}
    T -- yes --> C["riff-check: roles/logging.viewer"]
    T -- no --> N
```

An owner of the project makes the account, its role and its binding
once:

```sh
riff cloud create shared
```

The output has the line
`CI check: set, for a job of a tag v*. riff-check only reads the log.`
The setting `CLOUD_CHECK_ACCOUNT` in `deploy/cloud/shared.env` names
the account. With no such setting, the command makes no check account.

Check the roles of `riff-check` on the project. Only
`roles/logging.viewer` shows:

```sh
gcloud projects get-iam-policy como-riff --flatten bindings \
  --filter 'bindings.members:riff-check@' --format 'value(bindings.role)'
```

### Get an email for each error

The setup makes an alert in the cloud project. When a log line of
`riff-server` has the severity `ERROR` or more, Google Cloud sends an
email to you, at most one each 5 minutes. The repository is public, so
give your email in `RIFF_OWNER`:

```sh
RIFF_OWNER=YOUR_EMAIL riff cloud create shared
```

With no `RIFF_OWNER`, the setup makes no alert, and says so. The alert
has the name `riff-server-errors`. Its rule is in `deploy/alert.json`.
To send the email to another address, delete the channel `riff-owner`
in the console of Google Cloud, and run the setup again.

## Make your own OAuth client

riff has no built-in sign-in app, and no client ID or secret is in its
source or its binaries. Each person who runs a riff with sign-in makes
their own OAuth client, and gives it to `riff-server` in the
environment: `RIFF_OIDC_CLIENT_ID` and `RIFF_OIDC_CLIENT_SECRET`.

For a Google client, do steps 1 to 7 of
[Make the OAuth client](#make-the-oauth-client) in your own Google
Cloud project, with these changes:

- Audience: **Internal** for the accounts of your organization only.
  For a personal account, pick **External**, and add each person as a
  test user.
- Step 7: copy the client ID and the client secret to a safe place.
  Commit neither. For a riff on Cloud Run, `riff cloud signin` stores
  them: see
  [Host your own riff on Cloud Run](start-a-team-riff.md#host-your-own-riff-on-cloud-run).

Then give both to `riff-server` in the environment:

```sh
export RIFF_OIDC_CLIENT_ID=ID RIFF_OIDC_CLIENT_SECRET=SECRET
riff-server
```

With an OAuth client, the riff requires sign-in. On an address that
is not loopback, a riff with no OAuth client does not start. Its error
names both settings.

## Make the OAuth client

Do this once, for the team. The client exists: use these steps only to
make it again.

riff signs in with one Google OAuth client. Google has no API to make
it, so you make it by hand, in the console. The console can use
slightly different words.

1. Open
   [Google Auth Platform](https://console.cloud.google.com/auth/overview?project=como-riff)
   and click **Get started**.
2. App information: the app name is `riff`. The support email is a
   group of the team, or your own address.
3. Audience: **Internal**. Then only accounts of the organization can
   sign in.
4. Contact information: the same address. Agree to the policy and
   click **Create**.
5. Data access: add nothing. riff asks only for `openid` and `email`.
6. Click **Clients**, then **Create client**. The application type is
   **Desktop app**. The name is `riff`. Click **Create**.
7. Keep the dialog open. It shows the secret only once. Do not
   download the JSON file. In a terminal, run:

   ```sh
   riff cloud signin shared
   ```

   It shows these steps, then asks for the client ID and the client
   secret. It puts the secret in Secret Manager and the ID in
   `deploy/cloud/shared.env`.
8. Commit `deploy/cloud/shared.env`.

To see who changed the client, and when:

```sh
gcloud logging read 'protoPayload.serviceName="clientauthconfig.googleapis.com"' \
  --project como-riff --freshness 400d \
  --format 'table(timestamp, protoPayload.methodName, protoPayload.authenticationInfo.principalEmail)'
```

Google deletes a client that nobody uses for six months. It sends an
email 30 days before.

## Deploy

Do [Set up the cloud project](#set-up-the-cloud-project) and
[Make the OAuth client](#make-the-oauth-client) first.

CI deploys only a release. The lead cuts the release at the end of a
wave: it pushes the release tag, and CI deploys it. The repository
variable `CLOUD_DEPLOY` must be `true`. A push to `main` does not
deploy. A `riff` refuses a server of another build (see
[Builds](how-it-works.md#builds)), so a deploy in the middle of a wave
would stop each session. The job signs in to Google Cloud from GitHub
with no key. Only `main` and the tags `v*` can sign in, and only a job
in the GitHub environment `production` signs in as the deploy account
of the shared riff (see
[Let only an approved job deploy](#let-only-an-approved-job-deploy)).

A release is a git tag `vX.Y.Z`. X.Y.Z is the version of the crates in
`Cargo.toml`. [Versions](how-it-works.md#versions) tells you the
level: a patch, a minor or a major. Only an admin of the repository
and the lead App can push a release tag: the ruleset `releases` makes
this so (see
[Set up the repository](#set-up-the-repository)). `riff update`
installs the release that the shared server runs, so the tag and the
deploy make a release current.

### The release cycle

Each wave with a change that a person sees since the last release tag
ends with one release. The lead does each step with a riff command.
No session writes a release step by hand. Each command prints the
state of the release and the next step, for example
`next: riff release cut 3.3.0`. For the big picture, see
[How a release is cut](how-it-works.md#how-a-release-is-cut).

The release cycle needs `[release]` in `riff.toml`. A repository with
no `[release]` has no release cycle of riff: `riff release`, `riff
build` and the real-session test refuse with one line, and touch
nothing on GitHub. Only `riff release hold` works there: see
[Hold a release](#hold-a-release). See
[Turn on the release cycle](#turn-on-the-release-cycle), also for the
release gate of `riff wave end`.

```mermaid
flowchart TD
    A[Last open item of the wave closes] -- "wakes the lead: Wave N is complete" --> B{Change that a person sees since the last tag?}
    B -- no --> Z[riff wave end N --no-release TEXT: the reason in the wave]
    B -- yes --> C{CI: the release build and the release test of the last commit of main}
    C -- FAIL --> C1[Run the failed job again, or a bug issue in the wave, fix merges] --> C
    C -- PASS --> F{"riff release test vX.Y.Z --host HOST: just real-session on the release binaries of the commit"}
    F -- "riff release test: wakes the lead at the end of the test" --> F2{Result}
    F2 -- FAIL --> F1[Bug issue in the wave, fix merges] --> C
    F2 -- PASS --> Q{An open alert, or a dismissed alert with no reason?}
    Q -- "yes: riff release cut refuses and lists each alert" --> Q1{Fix or dismiss}
    Q1 -- "dismiss it with the reason" --> Q
    Q1 -- "fix it in the code: the fix merges" --> C
    Q -- no --> G[riff release cut X.Y.Z: the tag on the last commit of main with the lead App, the GitHub release, chat line to each admin]
    G --> P[The pull request of the next version A.B.C: riff/verify passed at the cut, auto-merge on]
    P --> P1{Gate}
    P1 -- "FAIL: wakes the lead: the Gate failed, with its jobs" --> P2[Run the failed jobs again] --> P
    P1 -- PASS --> V[It merges by itself]
    V -- "wakes the lead: the pull request merged" --> V1[A.B.C on main: the first commit of the next wave]
    G --> T[The CI run of the tag takes the release build of the commit, and compiles nothing]
    T -- "wakes the lead and each admin when the job Deploy waits" --> H{{"HUMAN GATE 1: riff release approve vX.Y.Z, by a person in a terminal (pauses the riff, approves production)"}}
    H -- no answer --> H1[Waits. Work goes on. The next cut refuses. Reminder in chat each 4 h]
    H1 --> H
    H -- "a lead holds: riff release hold" --> H2[approve refuses until the hold ends, or a person passes --over-holds]
    H2 --> H
    H -- approved --> I{Deploy job}
    I -- "FAIL: wakes the lead with the failed jobs" --> I1[Old revision still serves. riff release check files the issue and resumes the riff. riff release retry vX.Y.Z] --> H
    I -- PASS --> R1[The riff daemon of each host starts again on vX.Y.Z, after its last session]
    R1 --> R2[riff starts the lead container again on vX.Y.Z, at the end of its turn]
    R2 --> R3[The job Check the deploy reads the Cloud Run log and sets the status riff/deploy-check of the tag]
    R3 --> J{"riff runs the checks of riff release check vX.Y.Z by itself"}
    J -- "PASS: wakes the lead with each check" --> K[riff resumes. Release issue closes. riff wave end N. Next wave starts]
    J -- "FAIL: wakes the lead with each check, and each admin in riff chat" --> L{"The riff stays paused. Lead: fix forward or roll back"}
    L -- fix forward --> L1[Issue, fix merges: the release A.B.C of main, the same cycle] --> C
    L -- roll back --> M{{"HUMAN GATE 2: riff release approve vPREV of riff release rollback vPREV"}}
    M --> N[Old release deployed. The checks of vPREV, the log by a person on a host. riff resumes. Issue with the facts]
```

The gates:

| Gate | Who | Command | With no answer |
|---|---|---|---|
| Release build | CI, for each push to `main` | the release build and the release test of the commit set its artifacts and the status `riff/release-test` (see [The release build of each commit of main](#the-release-build-of-each-commit-of-main)) | `riff release test` and `cut` refuse |
| Real session | the riff daemon of a host, or a person who wrote none of the items, on a host | `riff release test vX.Y.Z --host HOST`, or `just real-session`, sets the commit status `riff/real-session` | `riff release cut` refuses |
| Alerts | the lead or a person: fix each alert, or dismiss it with the reason (see [Cut the release](#cut-the-release)) | `riff release cut X.Y.Z` checks them | `cut` refuses |
| HUMAN GATE 1: deploy | an admin, in a terminal. No session, also not the lead: a message in riff chat approves nothing | `riff release approve vX.Y.Z` | the release waits; the riff is not paused; the next `cut` refuses |
| Hold | a lead of another repository, in a critical place | `riff release hold vX.Y.Z REASON` | `approve` refuses until the lead ends the hold, or a person passes `--over-holds` |
| HUMAN GATE 2: rollback | an admin, in a terminal | `riff release approve vPREV` | the new release keeps serving; the riff stays paused |
| Log check | the CI job `Check the deploy`, as `riff-check`, 5 minutes after the job `Deploy` (see [Check the release after the deploy](#check-the-release-after-the-deploy)) | `riff cloud check shared` sets the commit status `riff/deploy-check` of the tag | the watch of the deploy waits up to 30 minutes for it; `riff release check` refuses and says when the job ends |
| Checks after the deploy | riff: the watch of the deploy, by itself, after the job `Check the deploy`; the lead by hand, when it must (see [Run the checks after a deploy by hand](#run-the-checks-after-a-deploy-by-hand)) | the checks of `riff release check vX.Y.Z` | a failed check: the riff stays paused until an admin resumes it (`riff resume --riff`), or the lead rolls back |

The state of the current release in `riff release status` is `building`,
`built`, `tested`, `published`, `waiting`, `deploying`, `deployed`,
`checked`, `failed` or `rolled back`.

riff asks each admin at HUMAN GATE 1 only when the job `Deploy` waits
for `production`. Before that, riff asks for nothing. The chat line of
`riff release cut` says that the CI run of the tag builds, and that
riff tells each admin when the deploy waits. When the job `Deploy`
waits, riff posts the line "waits for your approval" in `riff chat`.
The line names each admin with `@USER`, and wakes each admin. That
line is the only ask.

#### Turn on the release cycle

The release cycle is the way riff makes its own releases. It reads the
version in `Cargo.toml`, runs `deploy/release-check.sh` and
`deploy/artifact-run.sh` of the commit, and deploys with the workflow
`CI` and the environment `production`. Turn it on only in a repository
that has these. The repository opts in with the table `[release]` in
`riff.toml`. The table has no key:

```sh
printf '\n[release]\n' >> riff.toml
```

Merge the change with a pull request. In a repository with no
`[release]`, each command of the release cycle refuses:

```text
this repository has no release cycle of riff: riff.toml has no [release]
```

`riff release cut`, `status`, `approve`, `check`, `retry`, `test` and
`rollback`, and `riff build` give this line. The daemon of
a host gives it too, for `riff build --host` and `riff release test
--host`. `riff release hold` does not: the lead of another repository
holds a release of riff, and that repository has no `[release]`.

Only the merged `riff.toml` counts for the daemon of a host, as for the
image (see [Only a merged pin counts](#only-a-merged-pin-counts)). The
daemon fetches the default branch of `origin` and reads `riff.toml`
there. It does not read the working tree of its main clone. So a host
with an old main clone runs `riff release test --host` and `riff build
--host` as soon as the pull request with `[release]` merges, and you
do not pull on the host. A `[release]` that is only in the working tree
of the main clone does not count. To see what the daemon reads:

```sh
git fetch origin
git show origin/HEAD:riff.toml
```

In a repository with `[release]` in `riff.toml`, `riff wave end` also
refuses while a merged pull request of the wave is in no checked
release. In a repository with no `[release]`, it has no release gate.

#### Know what wakes the lead

The lead does not wait for an operation by itself. Each command that
starts an async operation registers a watch with the riff daemon of
its host, in the same call. The daemon looks at each watch each
minute. When the operation ends, with a success or a failure, the
daemon posts one message to the lead of the repository: the result,
the failed jobs, and the next step. Then the watch goes.

```mermaid
sequenceDiagram
    participant L as the lead
    participant C as riff release cut (or another command)
    participant D as riff daemon (the host)
    participant G as GitHub
    participant S as riff-server
    L->>C: riff release cut 3.3.0
    C->>D: register the watches (watches.json)
    C-->>L: riff watches the deploy of v3.3.0, and the pull request #1141 of the release
    loop each minute
        D->>G: the state of the operation
    end
    G-->>D: the Gate failed, or the pull request merged
    D->>S: one message to the lead: the result, next: ...
    D->>D: the watch goes
    S-->>L: wake
```

| Step | The command registers | The lead gets one message when |
|---|---|---|
| The pull request of the next version | `riff release cut` | the Gate failed (the failed jobs; the watch stays), the pull request merged (next: the next step of the release), or it closed with no merge (next: `riff release cut`). A Gate that passed gets no message: the pull request merges by itself |
| The real-session test | `riff release test --host HOST` | the test passed (next: `riff release cut`), or failed |
| The CI run of the tag | `riff release cut` | the job `Deploy` waits for a person (each admin gets the line in `riff chat`), or a job failed |
| The job `Deploy` | `riff release approve`, `retry`, `rollback` | the job failed (the failed jobs), or it passed, your container runs the release, the job `Check the deploy` set its status or ended, and riff ran the checks after the deploy by itself: the result of each check (see [Wait for the new riff before the check](#wait-for-the-new-riff-before-the-check) and [Check the release after the deploy](#check-the-release-after-the-deploy)) |
| The wave | `riff host join` | the last open item of the current wave closed (next: `riff release test`, then `riff release cut`); from the release issue to the check, it also gives the step of the release to `riff who` and the TUI |
| The check after the deploy | the watch of the job `Deploy`, at its end | never: it gives the step to `riff who` and the TUI (see [See who acts next on the release](#see-who-acts-next-on-the-release)) |

The message ends with `next:` and the command of the next step. A
second command for the same operation, for example a second `riff
release cut` of the same tag, adds no second watch of its deploy.

The CI run of the tag runs the jobs before the job `Deploy` first, so
the deploy does not wait yet. The watch posts the line "waits for your
approval" to each admin in `riff chat` only when the job `Deploy`
waits for `production`. While it waits, the watch reminds each admin
in `riff chat` each 4 hours.

The daemon keeps the watches in the file `watches.json` of its folder,
so a restart of the daemon keeps them. The watches of a check are in
`checks.json` of the same folder. A watch that cannot read the
state of its operation, for example when GitHub does not answer, goes
on and tries again. The lead gets the fault one time for each
repository: the watches of the repository that fail with the same fault
give one message, and it names each of them.

A command prints the line `riff watches ...` after it starts the
operation. When the daemon of the host does not serve the repository,
the command still runs the operation. It says on stderr that the lead
gets no message at the end. Run `riff host join` in the main clone of
the repository, and the daemon serves it.

#### See the watches of the daemon

The status of the daemon lists the watches that it follows:

```sh
riff daemon status
```

In a container, the same command shows the daemon of the host. The
part `Watches:` has one line for each watch, with the repository, the
operation and its age. The part `Waves:` shows each wave, and the
watch of its current wave has no line in `Watches:`. After the end of
the job `Deploy`, the line of the watch of the check is, for example:

```text
Watches:
  como-technologies/riff  the check of v3.3.0 after its deploy, for 4m
```

The message of a merge names the step after the merge, not "wait for
the merge". When the pull request of the next version merged, the
release has its tag already: `next:` is the next step of that release,
for example `a person runs riff release approve v3.3.0 in a terminal`.
When the daemon cannot read the release, `next:` is `riff release
status`.

A fault of the forge comes one time for each repository, also with
more watches. The message holds the error of `gh` and the name of
each watch that failed. While that message is one of the last 200
messages of the repository thread, the lead gets no second message
of the same fault.

The lead may run `riff release test`, `cut`, `status`, `check`,
`retry` and `rollback`: the riff daemon gives its session the
permission rules for `cut` and `status` (see
[The permission rules of Claude Code](start-a-riff.md#the-permission-rules-of-claude-code)).
There is no rule for `approve`. `cut`, `check`, `retry` and `rollback`
refuse a worker, a container session, a session that is not the lead,
and the lead of a member. `approve` refuses each agent session, also
the lead.

When the auto mode checker blocks a release command, `riff denials`
has a record. The lead files an issue for it.

#### See the state of the release

Each session can see the version on `origin/main`, the last published
release, the open pull request of the next version, each CI run that
waits for the approval of `production`, the state of the current
release, and the next step:

```sh
riff release status
```

```text
version on origin/main: 3.3.0
last release: v3.2.0
pull request of the next version: none
waits for production: none
last commit of origin/main: 4f2a9c1. release build: passed. release test: passed. real-session test: passed.
release: v3.3.0 tested
next: riff release cut 3.3.0
```

The current release is the newest published release until its check
passes, else the version on `origin/main`. Before the tag, the line
`last commit of origin/main` shows that commit with its release build,
its release test and its real-session test. The release is `building`
while the commit has no release build or no passed release test,
`built` when it has both, and `tested` after a pass of the
real-session test. The line `pull request of the next version` shows
the open one, for example `#1141 sets 3.4.0`. While the version on
`origin/main` has its release, its release issue is open, and no such
pull request is open, it shows `none: riff release cut 3.3.0 opens it`
(see [Finish a cut that stopped](#finish-a-cut-that-stopped)). After
the check of that release, its release issue is closed: then it shows
that a pull request sets the next version.

#### See who acts next on the release

From the release issue to the check, `riff who` and the TUI say in one
line what runs, what the release waits for, and who acts next. Each
person in the riff sees the line:

```sh
riff who
```

`riff who` shows the line in the row `release`, under the state of the
riff. The TUI shows the same line under its header, on each tab:

```text
riff     paused
release  v3.3.0: the deploy runs; the riff is paused
```

| Step | The line | Who acts next |
|---|---|---|
| The release build passed, and no real-session test ran on the commit | `v3.3.0: the release build passed; it waits for the real-session test of the lead of como-technologies/riff` | the lead: `riff release test v3.3.0 --host HOST` |
| The real-session test runs | `v3.3.0: the real-session test runs` | nobody: the test runs |
| The real-session test failed | `v3.3.0: the real-session test failed: the lead of como-technologies/riff files the bug in the wave` | the lead: the bug in the wave; the test runs again after its fix |
| The real-session test passed | `v3.3.0: the real-session test passed; it waits for the cut of the lead of como-technologies/riff` | the lead: `riff release cut 3.3.0` |
| The release is published | `v3.3.0: the CI run of the tag builds` | nobody: the jobs before `Deploy` run |
| The job `Deploy` waits | `v3.3.0: the deploy waits for a person (riff release approve v3.3.0)` | a person in a terminal |
| The deploy runs | `v3.3.0: the deploy runs; the riff is paused` | nobody: the job runs |
| The deploy passed | `v3.3.0: the deploy passed; it waits for the checks after the deploy` | riff: it runs the checks by itself after the job `Check the deploy`; after a check that could not run, the lead: `riff release check v3.3.0` |
| The deploy failed | `v3.3.0: the deploy failed; it waits for the check of the lead of como-technologies/riff` | the lead: `riff release check v3.3.0` files the issue |
| A check failed | `v3.3.0: the check failed: an admin resumes or rolls back` | an admin: `riff resume --riff`, or a rollback |
| A check failed, and the riff runs | `v3.3.0: the check failed: the lead of como-technologies/riff fixes forward or rolls back` | the lead |
| The wave is complete, and the full check of `main` runs | `Wave 41 is complete: the release waits for its cut; the full check of main runs` | nobody: the check runs |
| The wave is complete, and the full check of `main` failed | `Wave 41 is complete: the release waits for its cut; the full check of main failed` | the session that fixes `main` |
| The wave is complete, and the full check of `main` passed | `Wave 41 is complete: the release waits for its cut by the lead of como-technologies/riff` | the lead: `riff release test v3.3.0 --host HOST`, then `riff release cut 3.3.0` |
| No open release, and no complete wave | no line | |

The state `building` has no line: CI builds and tests the last commit
of `main`, and nobody acts.

A wave is complete when the current wave of a repository with the table
`[release]` has no open item and no release issue. An open release with
a line comes first. The watch of the wave on each host that runs the
wave reads the wave and the full check of `main` at each look. When riff
cannot read the full check, the line is `Wave 41 is complete: the
release waits for its cut`. `riff release test` or the cut makes the
release issue of the wave, and the line of the release takes its place.

The line comes from the watches of the daemon of each host (see
[See the watches of the daemon](#see-the-watches-of-the-daemon)) and
from the pause of the riff:

```mermaid
flowchart LR
    W["the watch of the wave:<br/>riff release status, each 5 minutes"] -- "each step from the release issue" --> F["the facts of the host"]
    D["the watch of the deploy,<br/>then of the check: each minute"] -- "each step from the wait for the approve" --> F
    F --> S[riff-server]
    S --> R["riff who and the TUI:<br/>the latest step of the newest tag"]
```

When the wave has a release issue, the watch of the wave reads the
state of the newest one, as `riff release status` does. It reads it
each 5 minutes, and at once for a new release issue. The watches of the
deploy and of the check read their step each minute. Of one tag, the
latest step that a host saw wins. So a step before the deploy can come
up to 5 minutes late.

At the end of the job `Deploy`, the watch of the deploy leaves a watch
of the check in its place. It reads the release issue each minute,
posts nothing, and ends with a passed check, the check of a failed
deploy, a rollback or a newer release. Only a comment after its start
counts, so a check before a retry ends no watch. So a step of the
deploy can come up to a minute late.

#### Know what the other leads hear

A riff has one lead for each user and repository. The lead that runs a
release is not the only one: a deploy pauses the riff, and the daemon of
each host starts again on the new riff. So each step of a release posts
one note to each other lead of the riff, in the thread `release`. The
note names the version and the step, and says what comes next for that
lead. It wakes the lead, so the lead can react.

```mermaid
sequenceDiagram
    participant A as lead of como-technologies/riff
    participant S as riff-server
    participant B as lead of n8behavior/sens-o-matic
    participant P as a person in a terminal
    A->>S: riff release cut 3.3.0
    S-->>B: note: the tag, the CI run, the pull request of the next version. next for you: nothing yet
    Note over S,B: the job Deploy waits: the watch of the daemon posts a note
    B->>S: riff release hold v3.3.0 "I migrate a database"
    S-->>A: wake: the lead of n8behavior/sens-o-matic asks to wait
    P->>S: riff release approve v3.3.0
    S-->>P: refused: a hold stands
```

| Step | The note comes from | The other leads hear |
|---|---|---|
| `riff release cut` | the command | the tag, the CI run that builds, and the pull request of the next version |
| The job `Deploy` waits | the watch of the daemon | the deploy waits for a person: hold now, when you are in a critical place |
| `riff release approve` | the command | the riff is paused: stop at your next step, and keep your state in your notes |
| The job `Deploy` ends | the watch of the daemon | the deploy failed (the old revision still serves). After a pass, riff runs the checks, and the note is the note of their result, in the next row. When the job `Check the deploy` did not end in 30 minutes, the note says that the deploy passed (the daemon of your host starts again on the release after its sessions) |
| `riff release check`, or the checks of the watch of the deploy | the command, or the watch of the daemon | the checks passed and the riff runs again, or a check failed, or the deploy had failed |
| `riff release check`, or the checks of the watch, an unknown result | the command, or the watch of the daemon | the checks could not all run, and no check failed, for example when the sign-in of gcloud ended: the riff stays paused, and the lead checks again after a sign-in on the host |
| `riff release check` before the end of the job `Check the deploy` | no one: the command refuses and changes nothing | nothing |
| `riff release rollback` | the command | the older release deploys: hold now, when you are in a critical place |

The note of the cut, for example:

```text
the lead of como-technologies/riff cut the release v3.3.0: the tag and the GitHub release. The CI run of the tag builds, and pull request #1141 sets the next version. A person approves the deploy later. next for you: nothing yet. To ask the riff to wait, run: riff release hold v3.3.0 REASON
```

The lead of the same user and repository as the command gets no note.
It runs the step, and the watches wake it. A command that woke other
leads prints one line: `riff told 1 other lead of this step.`

Before the daemon of a host starts again on a new riff, it posts one
note to each lead on that host. The daemon does it for `riff update`,
for `riff daemon restart`, and for its own look at the end of each
session. The note says that the daemon starts again in a few seconds.
Then riff starts the container of the lead again on the new riff, when
the turn of the lead has ended, and its conversation goes on. See
[The lead starts again on the new riff](how-it-works.md#the-lead-starts-again-on-the-new-riff).
The note says too that the riff tools of the lead can fail for a moment.
The lead keeps its state in its notes.

#### Hold a release

A lead in a critical place asks the riff to wait, for example while it
runs a migration. Run this in the container of the lead, in any
repository: it needs no `[release]` in `riff.toml`. Give the version of
the release and the reason in one line:

```sh
riff release hold v3.3.0 "I run a database migration until 17:00."
```

Each other lead hears the hold, and so does the lead of the release.
`riff release status` shows each hold above the state of the release:

```text
hold: the lead of n8behavior/sens-o-matic asks to wait: I run a database migration until 17:00.
```

The line to each admin in `riff chat`, while the deploy waits for the
approval, shows each hold too. While a hold stands, `riff release
approve` refuses and names each reason. A person who knows better
passes `--over-holds`, in a plain terminal:

```sh
riff release approve v3.3.0 --over-holds
```

Only a person approves, so no session passes `--over-holds`. A lead
ends its own hold when it can go on:

```sh
riff release hold v3.3.0 --end
```

Only a lead holds: a worker, a session that is no lead and a person in
a terminal get a refusal. The lead of a member may hold. A lead holds a
version one time: a second hold replaces the reason. A hold is for one
version, so the next release starts with no hold.

#### Wait for the new riff before the check

riff runs the checks after a deploy that passed by itself. The check
"each host takes the build" reads the build of the daemon of each host.
The lead runs its next step in its container, and the riff daemon of
the host answers each riff command there. A riff of the container that
is older than the daemon can fail to read an answer. So the order after
a deploy that passed is fixed: first the daemon of each host starts
again on the release, then riff starts the container of the lead again
on it, and only then the watch runs the checks and tells the lead the
result. The watch waits for each host of the riff with `update.auto`
on, not only for its own host. Each daemon sends its build and its
`update.auto` with the facts of its host, and the watch reads them from
`who`. A daemon of an older riff sends no `update.auto`: the watch
waits for it too.

```mermaid
sequenceDiagram
    participant W as the watch of the deploy
    participant D as riff daemon (the host)
    participant O as riff daemon (each other host)
    participant L as the lead (its container)
    Note over W: the job Deploy passed: the checks wait
    D->>D: riff update, then a new start on the release, after its last session
    O->>O: riff update, then a new start on the release
    O->>W: the facts of its host in who: the build of the release
    L->>D: the end of a turn: the Stop hook
    D->>L: a new container on the release: claude --resume
    W->>W: the checks of riff release check
    W->>L: the result of each check, and your container runs the release
```

The lead does nothing until the message comes. The message says that
the container of the lead runs the release, for example `Your container
runs v3.3.0, as the riff daemon of this host does.` See
[Check the release after the deploy](#check-the-release-after-the-deploy)
for the whole message.

The watch waits for no daemon on a host with `update.auto` off, and for
no lead on a host with no lead of the repository. The watch also waits
for the job `Check the deploy` (see
[Check the release after the deploy](#check-the-release-after-the-deploy)).
After 30 minutes it runs the checks all the same, and the message says
what it waited for, for example `riff waited 30 minutes, but your
container still runs an old riff`, or a host that still runs the old
build: `the riff daemon of bob@pangolin still runs v3.2.0, not v3.3.0`.
Then the check "each host takes the build" fails. To see the build of
the daemon of each host, look at the part `Hosts`:

```sh
riff who
```

When a command of an old container cannot read an answer of the daemon,
see
[When the riff daemon runs another riff than the container](how-it-works.md#when-the-riff-daemon-runs-another-riff-than-the-container).
To see the riff of the daemon and of the container, in the container:

```sh
riff daemon status
riff --version
```

#### Check the release after the deploy

riff runs the checks after the deploy by itself, and nobody runs a
command for them. The watch of the deploy runs the checks of `riff
release check` after the job `Deploy` passed, and after two waits.
First, the container of the lead runs the release (see
[Wait for the new riff before the check](#wait-for-the-new-riff-before-the-check)).
Second, the CI job `Check the deploy` read the Cloud Run log: the watch
waits until the job sets the status `riff/deploy-check` of the tag, or
until the job ends. That is about 6 minutes after the end of the job
`Deploy`. A run by hand, as of `riff release rollback`, has no such
job, and the watch waits for none.

```mermaid
flowchart TD
    P["the job Deploy passed, and the waits ended"] --> K["the watch of the deploy: the checks of riff release check, the result on the release issue"]
    K --> R{"each check passed?"}
    R -- yes --> C["riff closes the release issue, and resumes the riff"]
    C --> M["the lead gets one message with each check"]
    R -- no --> S["the riff stays paused"]
    S --> F["the lead gets one message with each check"]
    F --> A["each admin gets one line in riff chat"]
    M --> N["each other lead gets the note of the result"]
    A --> N
```

When each check passes, the lead gets one message, with the result of
each check and the next step:

```text
The deploy of v3.3.0 passed: https://github.com/como-technologies/riff/actions/runs/9. riff ran the checks after the deploy, and each passed. riff closed the release issue #7, and resumed the riff. Your container runs v3.3.0, as the riff daemon of this host does. next: riff wave end N, for the wave of the release

- riff server shows the build: passed
- riff-server reads the keys of the GitHub Apps: passed
- no run of 503 longer than 20 s: passed
- no 500 of riff-server: passed
- no 401 or 429 of the token store: passed
- no old instance takes the lease: passed
- each host takes the build: passed
```

riff resumes the riff as the person of the host of the watch: the
person who ran `riff release approve`, or the person of the lead. When
riff-server refuses the resume, for example for a person who is no
admin, or with the policy `required` of the proof of presence, the
message says why, and names `riff resume --riff` for an admin.

When a check fails, or cannot run, the riff stays paused. The lead
gets the result of each check and the next step: fix forward, or roll
back. Each admin gets one line in `riff chat`:

```text
@mike riff release v3.3.0: a check after its deploy failed, and the riff stays paused: https://github.com/como-technologies/riff/issues/7. mike gave this fact. The release issue names each check. An admin resumes with riff resume --riff, or the lead rolls back.
```

The note to the other leads comes in the same look as the message. No
person signs in to Google Cloud for the check, and `riff release
check` runs no `gcloud`. The CI job `Check the deploy` reads the Cloud
Run log. It runs after a pass of the job `Deploy` in the CI run of the
tag, and waits 5 minutes. Then it signs in as `riff-check` (see
[Let CI read the log after a deploy](#let-ci-read-the-log-after-a-deploy)),
runs `riff cloud check shared` of the release, and sets the commit
status `riff/deploy-check` of the tag. The checks take the four checks
of the log from that status.

```mermaid
sequenceDiagram
    participant D as the job Deploy
    participant C as the job Check the deploy (riff-check)
    participant G as Cloud Logging
    participant H as GitHub
    participant W as the watch of the deploy
    participant L as the lead
    D->>C: the time before the deploy
    Note over C: waits 5 minutes
    C->>G: gcloud logging read
    G-->>C: the lines
    C->>H: the status riff/deploy-check of the tag
    W->>H: each minute: the status, and the jobs of the run
    H-->>W: the four checks of the log
    W->>L: the result of each check
```

The state of the status is `success` when each check of the log
passed, `failure` when one failed, and `error` when the job could not
read the log. To see it:

```sh
gh api repos/como-technologies/riff/commits/v3.3.0/status \
  --jq '.statuses[] | select(.context == "riff/deploy-check") | .state + ": " + .description'
```

A failed check of the log names what the job found, for example `- no
run of 503 longer than 20 s: failed: a run of 503 took 25 s`. After the
end of the job, a missing status makes each check of the log unknown,
and riff names the check of a person (see
[Check the log of a deploy by hand](#check-the-log-of-a-deploy-by-hand)).
A status `error` also makes each check of the log unknown, with the
reason of the job. riff changes nothing but the comment on the
release issue, and the riff stays paused. After 30 minutes with no
status and no end of the job, the watch runs no check: the message says
`riff waited 30 minutes, but the job Check the deploy of URL did not
end`, and its next step is `riff release check v3.3.0` (see
[Run the checks after a deploy by hand](#run-the-checks-after-a-deploy-by-hand)).

riff checks that:

- `riff server` shows the build of the release;
- riff-server reads the keys of the GitHub Apps. When it cannot, the
  check fails with the fix: `git pull`, `riff cloud create shared`,
  then `riff resume --riff`. See
  [When riff-server cannot read the keys of the Apps](how-it-works.md#when-riff-server-cannot-read-the-keys-of-the-apps);
- the Cloud Run log has no run of 503 longer than 20 s, no 500 of
  the new revision of `riff-server`, and no 401 or 429 of the token
  store;
- no old instance takes the lease;
- each host has the version of the release: the part `Hosts` of
  `riff who`. The commit and the time of the build of a host do not
  count.

The lead does not keep its host on the old riff. After an update, the
riff daemon of a host with only the lead starts again on the new riff.
Then the daemon starts the container of the lead again on the new riff,
at the end of a turn of the lead, and the lead goes on with its
conversation. You stop no container. See
[The lead starts again on the new riff](how-it-works.md#the-lead-starts-again-on-the-new-riff).

riff writes the result of each check on the release issue, with the CI
run of the deploy. When each check passes, riff closes the release
issue and resumes the riff. When a check fails, the lead fixes forward
or rolls back (see
[Fix forward after a failed check](#fix-forward-after-a-failed-check)).
When the job `Deploy` failed, the old revision still serves: the lead
runs `riff release check`, riff files an issue with the failed jobs and
the run, and resumes the riff. When GitHub fails a call, see
[When GitHub fails a call of a release command](#when-github-fails-a-call-of-a-release-command).

#### Run the checks after a deploy by hand

The lead runs the same checks by hand in its container (`riff lead
start`): after a failed job `Deploy`, after a check of the log by hand,
or when the job `Check the deploy` did not end after 30 minutes (see
[Check the log of a deploy by hand](#check-the-log-of-a-deploy-by-hand)):

```sh
riff release check v3.3.0
```

riff prints the result of each check, and writes it on the release
issue, as the watch does. In the container, riff reaches riff-server
through the riff daemon of the host, as the riff tools do:

```mermaid
sequenceDiagram
    participant C as riff release check (the lead, in its container)
    participant D as riff daemon (the host)
    participant S as riff-server
    C->>D: the build, the hosts, the keys (on RIFF_SOCKET)
    D->>S: the calls, with the sign-in of the person on the host
    S-->>D: the answers
    D-->>C: the answers
```

A check before the job sets the status refuses, and changes nothing:
riff makes no release issue, writes no comment, and tells the other
leads nothing. riff names the CI run and the time when the job ends:

```text
riff release check v3.3.0: the job Check the deploy of https://github.com/como-technologies/riff/actions/runs/9 did not end. It ends at about 20:09 UTC. riff changed nothing, and told the other leads nothing. next: riff release check v3.3.0 after the end of the job
```

A check of the same CI run with the same result as the last check on
the release issue changes nothing, for example after the checks of the
watch: riff writes no second comment, closes nothing, resumes nothing,
and tells the other leads nothing:

```text
The release issue #7 has this result of this deploy already: riff changed nothing.
```

#### Check the log of a deploy by hand

A run by hand, as of `riff release rollback`, has no job `Check the
deploy`. Then the checks after the deploy name the command for a person
on a host, with the time of the start of the job `Deploy` and the
commit of the tag. They name it too after a job `Check the deploy` that
ended with no status, for example a job that a person cancelled. That
person signs in with `gcloud auth login`, and runs it in a clone:

```sh
riff cloud check shared --since 2026-10-18T20:00:00Z --commit COMMIT
```

`riff cloud check` reads the Cloud Run log from `--since`, by default 1
hour ago, and prints the result of each of the four checks. With
`--commit`, it also sets the status `riff/deploy-check` of that commit,
with `gh`. It exits with 1 when a check failed, or when it could not
read the log. Then the lead runs `riff release check` again (see
[Run the checks after a deploy by hand](#run-the-checks-after-a-deploy-by-hand)).

#### When GitHub fails a call of a release command

GitHub sometimes answers a call with a 502, 503 or 504. A release
command (`riff release …`, and the release gate of `riff wave end`)
runs the call of `gh` again after such an answer: up to 3 new tries,
after 2 s, 4 s and 8 s. Most of the time you see nothing. Another
failure gets no new try. A limit of GitHub has its own how-to: see
[When the GitHub limit is out for a release command](#when-the-github-limit-is-out-for-a-release-command).

```mermaid
flowchart TD
    A["riff release check: the checks run"] --> B["the result of each check is on your screen"]
    B --> C["the comment on the release issue"]
    C -- "502, 503 or 504" --> D{"3 new tries left?"}
    D -- yes --> C
    D -- no --> E["error: the checks ran, riff did not close the issue or resume the riff"]
    C -- ok --> F["riff closes the release issue, resumes the riff"]
```

When a call still fails, the command stops with the error of GitHub
and the line `riff tried the call 4 times.`

`riff release check` prints the result of each check before it writes
the comment. When the comment fails, the result is on your screen
already. riff did not write it on the release issue, did not close the
issue and did not resume the riff. Wait a short time, then run the
check again:

```sh
riff release check v3.3.0
```

A write that GitHub did before it answered 504 can show twice. For
example, the release issue can have the comment of the check two
times. The second comment does no harm.

#### When the GitHub limit is out for a release command

GitHub counts the calls of your token. GraphQL and REST have a limit
each. When a call of a release command (`riff release …`, and the
release gate of `riff wave end`) meets a limit that is out, the command
makes no new try: a new try costs a call, and the limit stays out until
the counter starts again. The command finds the reset of the counter
that failed, as the daemon does (see
[Know what the daemon does when the GitHub limit runs out](#know-what-the-daemon-does-when-the-github-limit-runs-out)).
Then it stops with exit code 1, and it says when to run it again.

```mermaid
flowchart TD
    A["a release command calls gh"] --> B{"the limit of the call is out?"}
    B -- no --> C["the command goes on"]
    B -- yes --> D["riff finds the reset of the counter that failed"]
    D --> E["exit code 1: the time of the reset"]
    E --> F["you wait for the reset"]
    F --> G["you run the same command again"]
```

The error looks like this:

```text
the GitHub GraphQL limit is out. It starts again at 07:00:43 UTC (in 41m). Run the same command again then.
```

When riff cannot read the reset, the time is the end of the hour of the
counter that it saw. The error says so:
`riff cannot read the reset: this time is the end of the hour of the counter that it saw.`

Wait for the time. Then run the same command again, for example:

```sh
riff release cut 3.3.0
```

A command that stopped on the limit may have done a step before it.
`riff release status` shows the state of the release after the reset.
A second cut does only the steps that are not done: see
[Finish a cut that stopped](#finish-a-cut-that-stopped).

#### End the wave of the release

After the check passes, end the wave:

```sh
riff wave end 34
```

`riff wave end` has a release gate: see
[Turn on the release cycle](#turn-on-the-release-cycle). When no change
of the wave is one that a person sees, end it with no release. The
reason goes into the description of the wave:

```sh
riff wave end 34 --no-release "Only the tests changed."
```

### Make a release

The lead makes the release with riff commands, when each item of the
wave is merged. A person only approves the deploy. No session writes a
script, or a raw line of `gh` or `git`, for a release. See
[The release cycle](#the-release-cycle) for each state and each gate.

The cut of a release sets the version of the next wave on `main`: pick
it with
[The test for each release](how-it-works.md#the-test-for-each-release).

#### Test the last commit of main

When the last open item of the wave closes, the lead gets one message:

```text
Wave 41 is complete: next riff release test vX.Y.Z --host HOST, then riff release cut X.Y.Z, or riff wave end 41 --no-release TEXT
```

The CI run of the push of the last commit to `main` makes its release
build, and runs its release test (see
[The release build of each commit of main](#the-release-build-of-each-commit-of-main)).
Wait for both. `riff release status` shows them on the line
`last commit of origin/main`:

```sh
riff release status
```

Then a session that wrote none of the items runs the real-session test
on that commit, on a machine with podman (see
[Run the real-session test](#run-the-real-session-test)). The test
takes the release binaries of the commit, and sets the commit status
`riff/real-session`:

```sh
git fetch origin
git switch --detach origin/main
just real-session
```

A lead in a container cannot run the test: podman does not run inside
a container. The lead asks the riff daemon of a host with podman. The
daemon clones the last commit of `origin/main`, runs `just
real-session` there on the release binaries of the commit, and sets
the commit status `riff/real-session`: `pending`, then `success` or
`failure`. The test uses a riff-server of its own build, not the
`RIFF_SERVER` of the daemon. The daemon is not the author of any item.
Only you in a terminal and your lead can ask. The daemon refuses a
worker:

```sh
riff release test v3.3.0 --host thelio
riff release status
```

riff refuses, and changes nothing, unless 3.3.0 is the version on
`origin/main`, the tag `v3.3.0` does not exist, and the last commit has
its release build and a passed release test. It also refuses while the
test runs on that commit, and after a pass on it. A test that failed
can run again on the same commit. riff makes the release issue
`Release v3.3.0` in the current wave when there is none, and prints its
number, for example `The release issue: #7` (see
[The release issue](#the-release-issue)).

`riff release status` shows `real-session test: running`, then
`passed` or `failed`. The daemon of the host registers a watch of the
test when the test starts, and wakes the lead at its end: the lead gets
one message with `passed` or `failed`, and the next step. Name the host
as `riff daemon status --host HOST` does. The host needs `riff host
join` in its main clone of the repository, or `riff host join --host
HOST` from here.

The lead runs this command, and each other `--host` command, in its
container: `riff daemon status --host`, `riff daemon sweep --host`,
`riff host join --host` and `riff build --host`. In the container, the
request goes through the riff daemon of the host to the daemon of
`HOST`. A worker gets a refusal. In a container, `riff daemon status`
with no `--host` shows the riff daemon of the session.

When the test fails, read why, then file the bug in the wave. After
its fix merges, CI builds and tests the new last commit of `main`. Then
run the test again on that commit.

#### Read why the real-session test failed

When the test fails, the daemon writes a comment on the release issue
`Release vX.Y.Z`. The comment names the failed step. It holds the last
30 lines of the output of the test, with no secret. riff puts
`[secret]` in place of these parts of the output:

- each word that starts like a token: `ghp_`, `gho_`, `ghs_`, `ghu_`,
  `ghr_`, `github_pat_` or `sk-`, also with a `NAME=` in it;
- the rest of the line after the first of these: the word `Bearer`, or
  the `=` of a `NAME=` whose NAME has the text `TOKEN`, `KEY`, `SECRET`
  or `PASSWORD`, in any place and in any case.

NAME is the run of letters, digits and `_` just before the `=`, at any
place in the line: also after a `,`, a `&`, a `?`, a quote or another
`=`. riff reads no quotes. So `podman run -e DB_PASSWORD=a b` becomes
`podman run -e DB_PASSWORD=[secret]`, and
`https://h/?user=me&access_token=x` becomes
`https://h/?user=me&access_token=[secret]`. `MONKEY=x` becomes
`MONKEY=[secret]`, but `DB_PASSWD=x` stays.

The status `riff/real-session` of the commit has the failed step as
its description. You need no access to the host. Read the comment in
your container:

```sh
gh issue view ISSUE --comments
```

#### Cut the release

Cut the release when the real-session test passed on the last commit
of `origin/main`. The cut tags that commit (see
[How a release is cut](how-it-works.md#how-a-release-is-cut)).

Only an admin of the riff, in a terminal or by the lead, cuts the
release. A riff with no sign-in has no roles: there each person and
each lead may. The riff runs on:

```sh
riff release cut 3.3.0
```

The lead in a container (`riff lead start`) cuts too, with the same
line: it pushes the tag with the token of the lead App. riff refuses
the cut of a worker, of a work session in a container, of a session
that is not the lead, and of a member of the riff or its lead. The riff
commands of the lead know their user from `RIFF_USER`: the daemon sets
it. The cut tells riff-server the fact of its line in riff chat through
the riff daemon of the host, so the container needs no `--server` and
no sign-in.

GitHub decides the push of the tag: the ruleset `releases` lets only
an admin of the repository and the lead App push a tag `v*`. riff
checks no role of `gh`. When GitHub refuses the push, riff says so,
names the ruleset, and deletes the tag on this machine. See
[Who tags and who approves a release](how-it-works.md#who-tags-and-who-approves-a-release).

riff checks each fact first. When one is false, riff names it, refuses,
and changes nothing:

- a published release exists, and 3.3.0 is newer than the last one;
- 3.3.0 is the version in `Cargo.toml` on `origin/main`;
- the tag `v3.3.0` does not exist on GitHub;
- no deploy waits for the approval of `production`;
- the last commit of `origin/main` has its release build, a passed
  release test (`riff/release-test`) and a pass of the real-session
  test (`riff/real-session`);
- each alert of the repository has a review.

For example:

```text
riff release cut: the version on origin/main is 3.3.0, not 3.4.0. The cut tags the last commit of origin/main, and makes no version commit. riff changed nothing. next: riff release status
riff release cut: the last commit 4f2a9c1 of origin/main has no release build: no run of a merge group or of a push to main gives macos-riff-TREE to its tag, and the cut builds nothing. riff changed nothing. next: wait for the release build of 4f2a9c1 in the CI run of its push to main; when a job of it failed, run that job again
riff release cut: the last commit 4f2a9c1 of origin/main has no pass of the real-session test (riff/real-session). riff changed nothing. next: riff release test v3.3.0 --host HOST, or just real-session on origin/main
```

Before it makes the release issue, riff checks the alerts of the
repository: code scanning, of security and of quality, secret
scanning, and Dependabot. It refuses while an alert of the repository
has no review: an alert that is open, or a dismissed alert with no
comment that gives the reason. Two closed alerts need no comment: a
secret scanning alert closed as revoked, and a Dependabot alert that a
rule of GitHub dismissed (auto-dismissed). riff lists each alert with
no review: the kind, the rule, the file and line, and the link. No
flag skips this check. riff also refuses when it cannot read the
alerts of a kind, for example with the token of a worker, or when a
scan is off.

```text
riff release cut: 2 alerts of the repository have no review. An alert has a review when it is fixed, or dismissed with a comment that gives the reason:
- code scanning (security) #4 rust/cleartext-logging, crates/riff/src/login.rs:88, open: https://github.com/OWNER/NAME/security/code-scanning/4
- Dependabot #7 GHSA-rr8g-9fpq-6wmg in tokio, Cargo.lock, dismissed with no reason: https://github.com/OWNER/NAME/security/dependabot/7
next: fix each alert in the code, or dismiss it on GitHub with the reason in the comment, then riff release cut 3.3.0
```

To fix the refusal, review each alert of the list:

1. Fix the alert in the code, in a pull request, as each other change.
   GitHub closes the alert when the scan of `main` no longer finds it.
2. Or open the link of the alert, dismiss it, and write the reason in
   the comment. For a secret scanning alert, close it. For a real
   secret, revoke the secret first, then close the alert as revoked. A
   dismissed alert with no comment stops the cut. The lead can dismiss
   a code scanning alert and a secret scanning alert. Only a person
   dismisses a Dependabot alert: the lead can only read it (see
   [Who acts on GitHub for each role](how-it-works.md#who-acts-on-github-for-each-role)).

Then cut the release again:

```sh
riff release cut 3.3.0
```

A fix in the code makes a new last commit of `main`: test that commit
first (see
[Test the last commit of main](#test-the-last-commit-of-main)).

When each check passes, riff makes the release issue `Release v3.3.0`
in the current wave, when there is none (see
[The release issue](#the-release-issue)). It makes the annotated tag
`v3.3.0` on the last commit of `origin/main`, and pushes only that tag.
Then riff makes the GitHub release, marked as the latest. Its notes
start with the level line. Then come the commands that each
person runs, and the list "Waves in this release" with the items of
each wave since the last release tag. Then come the notes that GitHub
makes from the last release (see
[See what changed in a release](how-it-works.md#see-what-changed-in-a-release)).

To add the reason of the level to the level line, in plain words that
a person understands (ASD-STE100):

```sh
riff release cut 3.3.0 --why "Old and new sessions work together, but a new session asks for a verify in a new way."
```

To add a command that each person runs after the release, give
`--run`, for example `riff update --tag v3.3.0` when the old `riff`
cannot read the new server. Give `--run` one time for each command:

```sh
riff release cut 3.3.0 --run "riff update --tag v3.3.0"
```

After the GitHub release, riff opens the pull request "Set the next
version 3.4.0" on the branch `release-next-v3.4.0`, from the tagged
commit. It sets 3.4.0 in `Cargo.toml` and `Cargo.lock`, and runs
`deploy/release-check.sh`. The pull request has the wave of the
release, auto-merge on, and no label. Its body says `Refs #7` and `Part
of #7` for the release issue, never `Closes #7`: the release issue
closes only when the checks after the deploy pass. riff wrote its one
commit, so riff sets the status `riff/verify` of that commit before it
opens the pull request. No session verifies it: it merges when its Gate
passes, as each other pull request. Do not open such a pull request
with `gh pr create`: `Hygiene` refuses a pull request with no wave. The
notes of the cut leave out each pull request of the next version. The
notes that GitHub makes list it.

The next version is the next minor. When the next wave needs another
level, for example a major, name it with `--next`. It must be newer
than the release:

```sh
riff release cut 3.3.0 --next 4.0.0
```

riff prints each step that it did, and the next step:

```text
riff tagged 4f2a9c1e… as v3.3.0, and made the release: https://github.com/como-technologies/riff/releases/tag/v3.3.0
The CI run of the tag: https://github.com/como-technologies/riff/actions/runs/9
riff told each admin in riff chat.
riff watches the deploy of v3.3.0. The lead gets one message when it ends.
The pull request #1141 sets the next version 3.4.0 on main, for issue #7, with auto-merge on: https://github.com/como-technologies/riff/pull/1141
riff passed the verify of its one commit: it merges when its Gate passes.
riff watches the pull request #1141 of the release. The lead gets one message when it ends.
next: a person runs riff release approve v3.3.0 in a terminal when the deploy waits
```

riff-bot writes one line in riff chat to each admin. It asks for
nothing, and names who gave the fact, here the lead of mike. riff-bot
writes it only for a project of the riff (see
[Who a line of riff-bot names](how-it-works.md#who-a-line-of-riff-bot-names)):

```text
@mike riff release v3.3.0 is published. Its CI run builds: https://github.com/como-technologies/riff/actions/runs/9. riff tells you when its deploy waits for your approval. The lead of mike gave this fact.
```

riff posts one note to each other lead (see
[Know what the other leads hear](#know-what-the-other-leads-hear)). It
registers a watch of the CI run of the tag. When the job `Deploy` waits
for `production`, the daemon posts the line "waits for your approval"
to each admin, with `riff release approve v3.3.0`, and one message to
the lead. When a job failed, it wakes the lead with the failed jobs. It
also registers the watch of the pull request of the next version (see
[Watch the pull request of the next version](#watch-the-pull-request-of-the-next-version)).

CI runs the job `Release check` for the tag. It fails when the tag is
not the version of the crates. The tag takes the release build of its
commit: the static `riff` and `riff-server`, and the files of a Mac,
that the push of the commit to `main` built (see
[The release build of each commit of main](#the-release-build-of-each-commit-of-main)).
It compiles nothing. The job `Static riff` checks the static binaries,
and runs the release test on them. Then the job `Static riff release`
adds them to the release, with `SHA256SUMS` (see
[How riff is built and installed](#how-riff-is-built-and-installed),
and
[See which job builds each binary of a release](#see-which-job-builds-each-binary-of-a-release)).
The job `macOS riff release` adds the files of a Mac to the release,
and stops nothing of Linux (see
[The files of a Mac](#the-files-of-a-mac)).
When both jobs pass, the job `Deploy` waits for the approval of the
environment `production`. See
[Deploy the shared server at the end of a wave](#deploy-the-shared-server-at-the-end-of-a-wave).

#### Watch the pull request of the next version

The pull request of the next version has no code to review. Its diff
is the version, and the cut passed its verify. It merges by itself when
its Gate passes. See it in the line `pull request of the next version`,
for example `#1141 sets 3.4.0`:

```sh
riff release status
```

The daemon wakes the lead when the Gate fails, with the failed jobs:

```text
The Gate of the pull request #1141 of the release v3.3.0 failed: Clippy. next: run the failed jobs again: the pull request merges when its Gate passes
```

Run the failed jobs again on the page of the CI run. The watch stays,
and a new fail wakes the lead again. The daemon wakes the lead when the
pull request merges, with the next step of the release. When the pull
request closes with no merge, the next step is `riff release cut
3.3.0`:

```text
The pull request #1141 of the release v3.3.0 merged. next: a person runs riff release approve v3.3.0 in a terminal
```

The merge is the first commit of the next wave. So each commit of that
wave has the version of its release, 3.4.0.

When a check of the pull request fails, for example `Hygiene`, the
wave tells your lead once with the names of the checks: see [See a
pull request that cannot merge](#see-a-pull-request-that-cannot-merge).

#### Finish a cut that stopped

A cut can stop part way, for example when GitHub fails a call. Run the
same command again. It does only the steps that are not done:

```sh
riff release cut 3.3.0
```

- When the tag `v3.3.0` exists and has no GitHub release, riff makes
  the release and the pull request of the next version. It checks no
  commit: the checks passed before the tag. riff reads the tag on
  `origin` by its full name, `refs/tags/v3.3.0`. A tag whose name only
  ends with it, for example `x/refs/tags/v3.3.0`, is not the tag.
- When the release `v3.3.0` exists, its release issue is open, and
  `origin/main` still has 3.3.0, riff opens only the pull request of
  the next version. With no open release issue, it refuses: then a pull
  request sets the next version.
- While that pull request is open, riff refuses and names it:

```text
riff release cut: the release v3.3.0 exists, and pull request #1141 sets the next version 3.4.0. riff changed nothing. next: wait for the Gate of pull request #1141: it merges when the Gate passes; when a job failed, run that job again
```

When riff made the release but not the pull request of the next
version, it says so:

```text
riff release cut: riff made the release v3.3.0: https://github.com/como-technologies/riff/releases/tag/v3.3.0, but not the pull request of the next version 3.4.0. next: riff release cut 3.3.0
```

#### The release issue

`riff release test` or the cut makes the release issue `Release
v3.3.0` in the current wave, when there is none. The issue has the
line "Done when" and the steps of the release. No session builds or
verifies it:

```text
The release v3.3.0.

Done when: the release is published, the deploy to the shared riff passed, and the checks after the deploy passed.

Steps of the release:
- The real-session test passed on the last commit of `main`.
- The tag is on that commit, and the release is published.
- The pull request of the next version merged.
- The deploy to the shared riff passed.
- The checks after the deploy passed.
```

#### Approve the deploy

Only a person, an admin, approves the deploy, in a plain
terminal (HUMAN GATE 1). Exit each Claude Code session first: the
command refuses each agent session, also in a `!` command of Claude
Code. It refuses the lead too, in its container and in a terminal,
also when you said approve in riff chat: riff reads no approval from
riff chat.

```sh
riff release approve v3.3.0
```

riff finds the CI run of the tag that waits for `production`. While a
lead holds the version, it refuses and asks nothing: see [Hold a
release](#hold-a-release). Else it shows the tag, the commit and the
run, and asks yes or no. With `yes`, it pauses the whole riff, which
tells each other lead, then approves the run with the comment `Release
v3.3.0`. Then it registers the watch of the job `Deploy`: the daemon
wakes the lead when the job passes or fails. The pause is only for the
deploy: after the deploy, riff runs the checks by itself, and resumes
the riff when each check passes (see
[See what comes after the approve](#see-what-comes-after-the-approve)).
When no run waits, riff says so and changes nothing. When the
approval fails, the riff stays paused: run `riff release approve
v3.3.0` again, or `riff resume --riff`.

### See which job builds each binary of a release

The tag of a release compiles nothing. Each binary of the release
comes from the push of the commit of the tag to `main`, or from the
merge group of that tree (see
[The release build of each commit of main](#the-release-build-of-each-commit-of-main)):

| Binary | Built by | Taken by |
|---|---|---|
| The test binaries | `Build` of the merge group, or of the push to `main` with no merge queue | `Tests 1/4` to `Tests 4/4` of the same run |
| The static `riff` and `riff-server`, profile `release`, no cache | `Build` of the push to `main` | `Static riff` of the push and of the tag checks them and runs the release test. `Static riff release` puts them on the release. |
| The image of `riff-server` | `deploy/cloud/image.sh` in the job `Deploy`, with no compile | The shared riff |
| The `riff` that deploys | The release: the file `riff-x86_64-unknown-linux-musl` | The job `Deploy` |
| `riff` and `riff-server` of a Mac, profile `release`, no cache | `macOS riff` of the push to `main` | `macOS riff release` puts them on the release. |
| The static Linux riff of a Mac | `Linux riff of a Mac` of the push to `main` | `macOS riff release` puts it on the release. |

When an artifact of the tree is not there, for example because it
expired or its job of a Mac failed, the tag builds it as the push
does. The release is the same, only the job that builds it is another
one.

### Check that the image holds the release binary

The job `Deploy` makes the image of `riff-server` `FROM scratch`, with
the CA certificates and the file `riff-server-x86_64-unknown-linux-musl`
of the release. It compiles nothing. `deploy/cloud/image.sh` compares
the SHA-256 of `/riff-server` in the image with the SHA-256 of the file,
and pushes nothing when they differ.

To compare them yourself, after the deploy of the tag `v3.3.0`:

```sh
TAG=v3.3.0
. deploy/cloud/shared.env
IMAGE="$CLOUD_REGION-docker.pkg.dev/$CLOUD_PROJECT/$CLOUD_REPOSITORY/riff-server:$TAG"
gcloud auth configure-docker "$CLOUD_REGION-docker.pkg.dev" --quiet
gh release download "$TAG" --pattern riff-server-x86_64-unknown-linux-musl --pattern SHA256SUMS
id=$(docker create "$IMAGE")
docker cp "$id:/riff-server" riff-server-in-image
docker rm "$id"
sha256sum riff-server-in-image
grep riff-server-x86_64-unknown-linux-musl SHA256SUMS
```

The two lines have the same SHA-256.

To build the image from a file on your machine, with no push:

```sh
deploy/cloud/image.sh riff-server:check riff-server-x86_64-unknown-linux-musl --no-push
```

### Deploy the shared server at the end of a wave

The release tag deploys itself. When the cut pushes the tag `vX.Y.Z`
(see [Cut the release](#cut-the-release)), the job `Release check` runs
first. Then the job `Deploy` checks out the tag, checks it, builds the
image and deploys it. A tag that is not `vX.Y.Z` does not deploy. One
deploy runs at a time.

The job `Deploy` runs in the GitHub environment `production`. It waits
for the approval of an admin, with `riff release approve`. See
[Approve the deploy of a release](#approve-the-deploy-of-a-release).

Then update each machine: each person runs `riff update`, or has
`riff update --auto on` (see
[Update riff](start-a-riff.md#update-riff) and
[Update riff by itself](how-it-works.md#update-riff-by-itself)).
Start the sessions again. The rollout of the lead asks for the
wave again after the update. Check that `riff` and the shared server
run the same release:

```sh
riff server
```

### Count the 500s after a deploy

After each deploy, count the 500s of `riff-server` and the replies of
Cloud Run apart. Put the time of the deploy in place of `START`, for
example `2026-10-17T19:30:00Z`, and the new revision in place of
`REVISION`, for example `riff-server-00034-xs6`.

A 500 of the new revision is a bug: open an issue with the path and
the log line. Its count must be 0:

```sh
riff cloud log shared --limit 1000 --filter 'timestamp>="START" AND resource.labels.revision_name="REVISION" AND httpRequest.status=500 AND NOT textPayload:"no available instance"' | wc -l
```

A 500 of an older revision is not a bug. In the switch, Cloud Run can
start one more instance of the old revision. It sees that the new
revision holds the lease, and it stops before it serves, so a call
that reaches it gets a 500. `riff release check` counts only the 500s
of the newest revision.

Cloud Run replies 500 or 429 with `no available instance` by itself,
for a few seconds after the old instance exits. `riff` tries these
calls again (see
[A restart with a bucket](how-it-works.md#a-restart-with-a-bucket)).
They are not a bug. Write their count in the comment of the release:

```sh
riff cloud log shared --limit 1000 --filter 'timestamp>="START" AND textPayload:"no available instance"' | wc -l
```

### Approve the deploy of a release

An admin approves each deploy to the shared riff with
`riff release approve` in a plain terminal: see
[Approve the deploy](#approve-the-deploy). Do not approve in the GitHub
app or on the page of the run: they do not pause the riff.

#### See what comes after the approve

After the approve, you do nothing more for the deploy. riff prints
what it did, and the next step:

```text
Approved: the deploy of v3.3.0 runs: https://github.com/como-technologies/riff/actions/runs/9
riff watches the deploy of v3.3.0. The lead gets one message when it ends.
next: nothing for you: after the deploy, riff runs the checks of riff release check v3.3.0 by itself, tells the lead the result, and resumes the riff when each check passes. When a check fails, riff tells each admin in riff chat.
```

The riff stays paused while the job `Deploy` runs, and for about 6
minutes more, while the job `Check the deploy` reads the Cloud Run log.
Then riff runs the checks (see
[Check the release after the deploy](#check-the-release-after-the-deploy)).
When each check passes, the riff runs again, and you get no line. To
see the state of the riff and of the release:

```sh
riff who
```

When a check fails, or cannot run, the riff stays paused, and you get
one line of riff-bot in `riff chat`, with the release issue. Read the
result there. Then resume the riff, or let the lead roll back (see
[Roll back to an older release](#roll-back-to-an-older-release)):

```sh
riff resume --riff
```

#### Let only an approved job deploy

The approval holds only when no other job can sign in as the deploy
account. So each deploy account takes only a job in the GitHub
environment of its instance: `CLOUD_GITHUB_ENVIRONMENT` in
`deploy/cloud/NAME.env`. The shared riff has `production`, the stage
has `stage`. A job with no environment, or in another environment,
cannot sign in. A change to the workflow file that drops the
environment also drops the sign-in.

```mermaid
flowchart LR
    J[a job of the repository] --> P{main or a tag v*?}
    P -- no --> N[no sign-in]
    P -- yes --> E{its GitHub environment}
    E -- production, after the approval --> D[riff-deploy: the shared riff]
    E -- stage --> S[riff-stage-deploy: the stage]
    E -- none or other --> N
```

`riff cloud create` sets it. It also removes the old binding that let
each job of the repository sign in. An owner of the project runs it
after a change of the settings:

```sh
riff cloud create shared
riff cloud create stage
```

The provider `github` maps the claim `environment` of a job to
`attribute.environment`. The deploy account takes the jobs with that
attribute. It does not take a subject: the subject of a job of this
repository has the IDs of the owner and the repository.

Check the members of the deploy account. Only the member that ends
with `attribute.environment/production` shows:

```sh
gcloud iam service-accounts get-iam-policy riff-deploy@como-riff.iam.gserviceaccount.com --project como-riff
```

### Go live with release 1.0.0

Release 1.0.0 keeps the state in one log. Its first start on the
bucket of release 0.8.0 is the import: it reads the old objects
(`sessions`, `tokens`, `threads/`) one time, and writes their state to
the log. It needs no flag. See
[how it works](how-it-works.md#the-update-to-release-100-keeps-your-work).

```mermaid
flowchart TD
    A[agree on the time with the lead of each repository] --> P[pause the whole riff, stop the wave]
    P --> T[push the tag v1.0.0: the deploy]
    T --> I[the new server imports the old objects, then serves]
    I --> C[check: riff server, the log line of the import]
    C --> U[each machine updates itself: check riff server again]
    U --> R[resume the whole riff]
    R --> D[after the first wave: delete the old objects]
```

1. Agree on the time of the deploy with the lead of each other
   repository of the riff. Post the time in each repository thread.
2. Pause the whole riff. Each session pushes its work, and keeps its
   claims. Then stop the wave of your machine. Each machine still
   has the old riff: its `riff pause` pauses the whole riff, and it has
   no `--riff` flag:

   ```sh
   riff pause
   riff host leave
   ```

   `riff who` lists each other host with a daemon. Stop the wave of
   each one:

   ```sh
   riff host leave --host HOST
   ```

3. Make the release (see [Make a release](#make-a-release)). The tag
   deploys it.
4. Check the import. The log of the server has one line for it, with
   the number of records and of sign-ins:

   ```sh
   riff server
   riff cloud log shared --filter 'jsonPayload.message:"imported the objects"'
   ```

   The old riff shows the release of the new server on its `release`
   line: `v1.0.0 … another build; this riff cannot talk to it`. Its
   last line is `Run riff update`. When an old object does not read,
   the new server does not start, and the old server serves on: the
   line shows `v0.8.0  same build ✓`. The log names the object.
5. Each machine updates itself. No person runs `riff login`. Then
   check the riff ID on each machine:

   ```sh
   riff who
   riff server
   ```

   `riff who` checks the riff ID of your sign-in against the riff ID
   of the server. Another riff ID removes the sign-in. So when
   `riff server` then shows `v1.0.0  same build ✓` on the `release`
   line and `yes, signed in as USER` on the `sign-in` line, the riff
   ID is the one of before.
6. The whole riff is paused after the import. An admin
   resumes it. riff then asks the riff daemon to run the wave (see
   [riff starts the work by itself](how-it-works.md#riff-starts-the-work-by-itself)):

   ```sh
   riff resume --riff
   ```

The import changes no old object. Keep them until the first wave after
go-live ends. Then delete them:

```sh
gcloud storage rm gs://como-riff-state/sessions gs://como-riff-state/tokens 'gs://como-riff-state/threads/**'
```

To roll back before that, deploy release 0.8.0 again (see
[Deploy a release again, or roll back](#deploy-a-release-again-or-roll-back)).
The old server reads the old objects, so each change since go-live is
lost. Before the next go-live, delete the log, so that the new server
imports again:

```sh
gcloud storage rm 'gs://como-riff-state/log/**' 'gs://como-riff-state/checkpoint/**' gs://como-riff-state/signins.json
```

### Deploy a release again, or roll back

The lead runs these commands. Each deploy waits for the approval of a
person, as each release does (see
[Approve the deploy](#approve-the-deploy)).
Then riff runs the checks after the deploy of that tag by itself (see
[Check the release after the deploy](#check-the-release-after-the-deploy)).

#### Run a failed deploy again

When the CI run of a release tag failed, run its failed jobs again:

```sh
riff release retry v3.3.0
```

riff refuses a run that did not fail. It registers a watch of the run,
and the daemon wakes the lead when the job `Deploy` waits for a person
and when it ends. The job `Deploy` then waits for
`riff release approve v3.3.0`.

#### Roll back to an older release

When the checks after the deploy fail and no fix forward is near, the
lead deploys an older release:

```sh
riff release rollback v3.2.0
```

riff starts the CI workflow on `main` with the input `tag`, and writes
the rollback on the release issue of the newest release. It registers a
watch of the run, as `retry` does. The gate runs first. The job
refuses an input that is not a release tag. Then the job `Deploy` waits
for the approval of a person (HUMAN GATE 2):

```sh
riff release approve v3.2.0
```

riff refuses a tag that is not a published release older than the
newest one. After the deploy, riff runs the checks of v3.2.0 by
itself. The run by hand has no job `Check the deploy`, so the checks of
the log cannot run, and the riff stays paused. A person checks the log
on a host (see
[Check the log of a deploy by hand](#check-the-log-of-a-deploy-by-hand)).
Then the lead runs `riff release check v3.2.0`, and files an issue with
the facts.

The job `Deploy` compiles nothing: it takes `riff-server` and `riff`
from the GitHub release of the tag. A release with no static files has
no image to deploy, and the job fails at the step that takes them.

A rollback to a release with no call ID loses the calls that the
server keeps. For 24 hours after it, a command that `riff` sends again
can run two times: for example, a post can show two times.

#### Fix forward after a failed check

After a failed check of the deploy, or after a rollback, fix forward
with the next release. File the bug in the wave, and let its fix merge.
`main` has the next version already, for example 3.4.0, so the fix
goes into that release. When CI built and tested the last commit of
`main`, test that commit and cut the release (see
[Make a release](#make-a-release)):

```sh
riff release test v3.4.0 --host thelio
riff release cut 3.4.0
```

### Name the first admin of the cloud riff

The cloud riff listens on the network, so it needs an admin from its
first start. The GitHub Actions variable `RIFF_OWNER` holds your
email: the first admin of the cloud riff, and the address of the
alert. Each deploy passes it to `riff-server` as `RIFF_ADMINS` (see
[Name an admin when you start the server](#name-an-admin-when-you-start-the-server)).
With no variable, the deploy stops. Set it once, with your verified
email:

```sh
gh variable set RIFF_OWNER --body alice@comotechnologies.io
```

For [Deploy by hand](#deploy-by-hand), export it in your shell too:

```sh
export RIFF_OWNER=alice@comotechnologies.io
```

A new value makes one more admin at the next deploy, and the old admin
stays an admin. To make another person an admin, see
[Make a person an admin](#make-a-person-an-admin).

### Turn the shared server on

Let CI deploy again, and deploy the last release now. While the
service runs, it costs about 45 USD each month: one instance with 1
vCPU that is always on (R29). Turn it off when nobody uses it. For the
cost of each host, see
[#47](https://github.com/como-technologies/riff/issues/47).

```sh
gh variable set CLOUD_DEPLOY --body true
riff cloud deploy shared vX.Y.Z
```

`riff cloud deploy shared` asks you to type the name `shared` first:
other repositories use the shared riff.

### Turn the shared server off

Stop the deploys of CI, and delete the service. riff asks you to type
the name first. The state stays in the bucket. A deploy makes the
service again, at the same URL.

```sh
gh variable delete CLOUD_DEPLOY
riff cloud delete shared
```

### Deploy by hand

With a release tag, Cloud Run runs the image that CI built for that
tag. With no tag, Cloud Build builds the image from `Dockerfile` of
your tree. Cloud Run runs one instance of the service `riff-server`,
with sign-in. It does not change `CLOUD_DEPLOY`:

```sh
riff cloud deploy shared vX.Y.Z
riff cloud deploy shared
```

With no terminal, give the name in a flag:
`riff cloud deploy shared vX.Y.Z --confirm shared`.

### Map the domain

For now, riff uses the Cloud Run URL of the service. Later, Cloud Run
serves riff at `riff.comotechnologies.io`. Do this once:

1. Google must know that you own the domain. In
   [Search Console](https://search.google.com/search-console), add a
   **Domain** property `comotechnologies.io`, and verify it.
2. At the DNS host of `comotechnologies.io`, add a CNAME record: name
   `riff`, value `ghs.googlehosted.com`.
3. In `deploy/cloud/shared.env`, set
   `CLOUD_URL=https://riff.comotechnologies.io`.
4. Run `riff cloud deploy shared`. It maps the domain to the service
   once.
   Google then makes the certificate. That can take some hours.

### Check the shared server

The first command shows the state of the service, with its URL, its
release and its revision, and if CI deploys. The next ones point
`riff` at the shared server for this shell, and sign in. Put the URL
in place of `URL`:

```sh
riff cloud status shared
export RIFF_SERVER=URL
riff login
riff who
```

### See each riff in the cloud

One line for each settings file in `deploy/cloud`: the name, the URL,
the release that runs, if the service is ready, and if the riff is
paused. riff shows `paused ?` when this machine has no sign-in to that
riff:

```sh
riff cloud list
```

### See the shared log

```sh
riff cloud log shared
riff cloud log shared --limit 20
```

With no `--limit`, the log shows the last 50 lines. `--filter` takes a
filter of Cloud Logging, quotes too:

```sh
riff cloud log shared --filter 'jsonPayload.message:"imported the objects"'
```

Each start shows `the provider knows the OAuth client`. When Google
refuses the client, the log shows `riff-server stops` and why.

### Find the errors in the shared log

Each log line has a severity. To see only the lines with the severity
`ERROR` or more:

```sh
riff cloud log shared --errors
riff cloud log shared --errors --limit 20
```

`riff server` shows the last error of the instance that runs now. See
[the facts of the server](how-it-works.md#see-the-facts-of-the-server).

## Rehearse a release on the stage

The stage is a second `riff-server` on Cloud Run, in the project
`como-riff`. `deploy/cloud/stage.env` holds its settings. It has its own
service `riff-stage`, bucket, accounts, sign-in client and secret. It
holds no data of the shared riff, and no setting of the stage names a
resource of the shared riff. It has no domain and no alert. It scales
to zero between calls. CI deploys each merge to `main` to the stage,
and runs a smoke test against it.

```mermaid
flowchart LR
    M[merge to main] --> G[Gate]
    G --> I[image riff-server:COMMIT]
    I --> D[riff cloud deploy stage COMMIT]
    D --> T[riff cloud smoke stage]
    R[tag vX.Y.Z] --> A{approval in production}
    A --> P[riff cloud deploy shared TAG]
```

Rehearse a release that moves the state of the shared riff, before its
tag. The rehearsal shows the hand-over on a real bucket: the release
before serves and saves, while the new build takes the lease, reads
the state and serves. Put the results on the issue of the release.

Only a person runs these steps: each step writes to the cloud or signs
in. A worker cannot run the writes of `riff cloud`. See
[Who runs riff cloud](start-a-team-riff.md#who-runs-riff-cloud).

```mermaid
flowchart LR
    S[set up the stage] --> O[deploy the release before]
    O --> C[make the state with clients<br/>of the release before]
    C --> B[keep posts and claims going]
    B --> N[deploy the new build]
    N --> K[check the state]
    K --> D[turn the stage off]
```

Each `riff cloud` command takes the name of the riff first: `stage`
for the stage, `shared` for the shared riff.

### Set up the stage

Do this once. Sign in to gcloud, and make the resources of the stage:

```sh
gcloud auth login
riff cloud create stage
```

Then make the sign-in client of the stage. Do steps 6 and 7 of
[Make the OAuth client](#make-the-oauth-client), with the name
`riff-stage`. In step 7, give the name of the stage:

```sh
riff cloud signin stage
```

It puts the secret in Secret Manager and the ID in
`deploy/cloud/stage.env`. Commit that file.

### Set up the stage deploy of each merge

Do this once, after [Set up the stage](#set-up-the-stage). An admin of
the repository does it. `riff cloud create stage` also makes the deploy
account `riff-stage-deploy`, which CI signs in as with no key.

Make the GitHub environments. The environment `stage` needs no
approval. The environment `production` waits for your approval (the
reviewer ID is your GitHub user ID):

```sh
gh api -X PUT repos/como-technologies/riff/environments/stage
gh api user --jq .id
echo '{"reviewers":[{"type":"User","id":USER_ID}]}' > reviewers.json
gh api -X PUT repos/como-technologies/riff/environments/production \
  --input reviewers.json
```

Give `gh api` its body in a file, not on stdin: `--input -` can lose
the body (#566).

The smoke test signs in as a test account: a Google account that only
the stage admits. Invite it on the stage, as an admin of the stage:

```sh
. deploy/cloud/stage.env
riff invite --server "$CLOUD_URL" TEST_EMAIL
```

Get a refresh token of the test account for the sign-in client of the
stage. Open this URL in a browser, sign in as the test account, and
copy the `code` from the address bar of the page that does not load:

```sh
echo "https://accounts.google.com/o/oauth2/v2/auth?client_id=$RIFF_OIDC_CLIENT_ID&redirect_uri=http://127.0.0.1:9&response_type=code&scope=openid%20email&access_type=offline&prompt=consent"
```

Swap the code for the refresh token, and keep it as the secret
`RIFF_SMOKE_TOKEN` of the environment `stage`. The token goes from the
reply to GitHub, and to no file:

```sh
SECRET=$(gcloud secrets versions access latest --secret "$CLOUD_SECRET" --project "$CLOUD_PROJECT")
curl -s https://oauth2.googleapis.com/token -d grant_type=authorization_code \
  -d code=CODE -d redirect_uri=http://127.0.0.1:9 \
  -d client_id="$RIFF_OIDC_CLIENT_ID" -d client_secret="$SECRET" \
  | jq -r .refresh_token | gh secret set RIFF_SMOKE_TOKEN --env stage
```

Then turn the stage deploy on. From the next merge, CI deploys each
merge to the stage:

```sh
gh variable set STAGE_DEPLOY --body true
```

### See the stage result of a merge

The job `Stage` of the CI run of the merge deploys the merge commit and
runs the smoke test. It compiles nothing: it takes the static
`riff-server` and `riff` of the profile `release` that `Build` made for
the tree of the merge (see
[The release build of each commit of main](#the-release-build-of-each-commit-of-main)).
The smoke test prints one line for each step:
sign in, post, read, build and end. See the last run on `main`, and the
log of the job:

```sh
gh run list --workflow CI --branch main --event push --limit 1
gh run view RUN_ID --job JOB_ID --log
riff cloud status stage
```

`riff cloud status stage` shows the image of the commit. To run the
smoke test by hand, give the refresh token of the test account, and a
new riff home, so that the sign-in stays out of your keyring:

```sh
read -rs RIFF_SMOKE_TOKEN && export RIFF_SMOKE_TOKEN
RIFF_HOME=$(mktemp -d) riff cloud smoke stage
```

### Deploy a release on the stage

Give the release tag. The deploy uses the image that CI built for the
tag, so CI must have deployed that tag before. The stage needs a
first admin, as the shared riff:

```sh
export RIFF_OWNER=YOUR_EMAIL
riff cloud deploy stage v0.8.0
riff cloud status stage
```

The full ID of a commit of `main` deploys the image that CI built for
that merge. Only the stage takes it; the shared riff takes only a
release tag:

```sh
riff cloud deploy stage COMMIT
```

With no tag, Cloud Build builds the image from your tree:

```sh
riff cloud deploy stage
```

A riff of a new bucket starts paused. Resume it after the first
deploy (see the next step).

### Make clients of the release before

Each client has a home of its own: its binaries, its settings, its
secrets and its Claude Code settings. So the rehearsal never changes
the `riff` of your machine. Make two homes, one for each person. Use
two accounts of the organization: `ann` is the first admin
(`RIFF_OWNER`), and `bob` is the second account.

```sh
for who in ann bob; do
  cargo install --locked --git https://github.com/como-technologies/riff \
    --tag v0.8.0 --root ~/stage/$who riff
  git init -q ~/stage/$who/app
  git -C ~/stage/$who/app remote add origin https://github.com/acme/app
done
git init -q ~/stage/ann/web
git -C ~/stage/ann/web remote add origin https://github.com/acme/web
```

Open one terminal for each person. Put the person in place of `WHO`,
and the `CLOUD_URL` of `deploy/cloud/stage.env` in place of
`STAGE_URL`.
The update by itself installs into the home too:

```sh
export STAGE=~/stage/WHO
export PATH=$STAGE/bin:$PATH RIFF_HOME=$STAGE CARGO_INSTALL_ROOT=$STAGE
export CLAUDE_CONFIG_DIR=$STAGE/claude
export RIFF_SERVER=STAGE_URL
riff login
riff update --auto on
```

In the terminal of `ann`, invite `bob`, and resume the riff:

```sh
riff invite BOB_EMAIL
riff resume
```

### Make the state of a real riff

Each command runs as one session: `RIFF_SESSION` names it. Make signed
posts, a status request, unread messages and a direct thread, in two
repositories.

In the terminal of `ann`, in `~/stage/ann/app`:

```sh
cd ~/stage/ann/app
RIFF_SESSION=ann-1 riff whoami
RIFF_SESSION=ann-1 riff post --kind status --to user=ann
RIFF_SESSION=ann-1 riff post --to user=bob "a message that bob does not read"
cd ~/stage/ann/web
RIFF_SESSION=ann-web riff post "a post in a second repository"
```

In the terminal of `bob`, in `~/stage/bob/app`:

```sh
cd ~/stage/bob/app
RIFF_SESSION=bob-1 riff claim issue-3
RIFF_SESSION=bob-1 riff post --to user=ann "a question for ann"
```

Keep a copy of the state before the deploy:

```sh
RIFF_SESSION=ann-1 riff who > ~/stage/who-before.txt
RIFF_SESSION=ann-1 riff read --all > ~/stage/read-before.txt
```

### Keep posts and claims going during the deploy

In the terminal of `bob`, post and claim each second. The loop keeps
each line of output:

```sh
for i in $(seq 1 300); do
  RIFF_SESSION=bob-1 riff post "hand-over $i" && echo "posted $i"
  RIFF_SESSION=bob-1 riff claim "hand-over-$i" && echo "claimed $i"
  sleep 1
done 2>&1 | tee ~/stage/hand-over.txt
```

In a third terminal, in your clone, deploy the new build from the
commit of the release:

```sh
git switch --detach COMMIT
riff cloud deploy stage
riff cloud log stage --limit 100
```

### Check the hand-over

In the terminal of each person, check:

- No `riff login` is necessary: each command works with no new
  sign-in.
- `riff who` shows the same sessions, workers and claims as
  `who-before.txt`.
- `riff read --all` shows the same messages as `read-before.txt`, and
  each signed message is still verified.
- Each post and each claim with `posted` or `claimed` in
  `hand-over.txt` is in the riff.
- `riff whoami` shows that the riff is paused.
- Each client updated itself: `riff server` shows the same build for
  `riff` and the riff. The output of the update is in `update.log` of
  the home. Before the tag, no release of the new build exists, so the
  update by itself can fail: `update.log` then says why. Write it in
  the results, and install the build of the commit in each home with
  `cargo install --locked --path crates/riff --root $STAGE`.
- `riff resume` lets the work go on: a new claim and a new post work.

```sh
RIFF_SESSION=ann-1 riff who
RIFF_SESSION=ann-1 riff read --all
RIFF_SESSION=ann-1 riff whoami
riff server
riff resume
RIFF_SESSION=ann-1 riff post "the work goes on"
```

Put the results on the issue of the release.

### Turn the stage off

It deletes the service. riff asks you to type the name `stage`
first. The state stays in the bucket:

```sh
riff cloud delete stage
```

To rehearse again from an empty state, delete the bucket too. The next
`riff cloud create stage` makes it again:

```sh
riff cloud delete stage --with-state
```
