//! `riff run ITEM` (#712, #716, #717, 01M4ZKX0NXN7E33VC3PSFGSPDT): one
//! work item in one rootless podman container, through the riff daemon.
//!
//! A real `riff daemon` of this build runs the containers. A fake
//! `podman` logs its arguments, the value of its `GH_TOKEN` and of its
//! `INVOCATION_ID`, and plays the container on the host: it runs `riff
//! relay` of this build, with the socket of the session. The relay
//! starts a fake `claude`: it logs its stdin, prints the events of one
//! turn, and ends when its stdin closes. A fake `gh` gives
//! the token, the issue and the pull request. A real `riff-server` holds
//! the claims and the posts. The clone is real: git clones a bare origin
//! on disk.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use isolated::Isolated;
use riff_client::sessions::LeadCause;
use riff_server::keys::At;
use serde_json::Value;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use crate::common::fake_github::FakeGitHub;

const GH_TOKEN: &str = "gho_FAKEtoken0123456789";
const ACCESS: &str = "sk-ant-oat01-FAKEaccess";
/// The access token is in it: the scrub hides all of the refresh token,
/// also after the access token in the list (01M7G01XCJGVYZBHW20GVGWG6K).
const REFRESH: &str = "sk-ant-oat01-FAKEaccess-FAKErefresh";
/// The part of the refresh token after the access token in it.
const REFRESH_REST: &str = REFRESH.split_at(ACCESS.len()).1;
/// Where an escape sequence splits a token in a tool result ([`split`]).
const SPLIT: usize = 7;
/// The escape sequences that split a token in a tool result, as JSON
/// writes them: a CSI, an ST, and an ESC with an intermediate byte.
const SPLITS: [&str; 3] = [r"\u001b[0m", r"\u001b\\", r#"\u001b\"X"#];
/// The parts of the tokens that no output shows: also the part after an
/// escape sequence that splits a token (01M7G9W5W1VMDJEETMXNXFK9ZD).
const NEVER_SHOWN: [&str; 5] = [
    GH_TOKEN,
    ACCESS,
    REFRESH_REST,
    GH_TOKEN.split_at(SPLIT).1,
    ACCESS.split_at(SPLIT).1,
];
const IMAGE: &str = "localhost/riff-session:test";
/// The image that `riff.toml` of the repository pins.
const PINNED: &str = "ghcr.io/como-technologies/riff-session@sha256:\
                      0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
/// What the fake `podman` writes to the terminal at an attach and at an
/// `exec -it`: the mouse reports of each move.
const MOUSE_ON: &str = "\x1b[?1003h";

/// The `riff.toml` of the repository: the image, one package source, and the
/// env and the volumes that the `riff.toml` of riff sets for its build cache.
fn riff_toml() -> String {
    format!(
        "[session]\nimage = \"{PINNED}\"\nsources = [\"pypi.org\"]\n\n\
         [session.env]\n\
         CARGO_HOME = \"$HOME/.cargo\"\n\
         SCCACHE_DIR = \"$HOME/.cache/sccache\"\n\
         RUSTC_WRAPPER = \"sccache\"\n\
         SCCACHE_IDLE_TIMEOUT = \"0\"\n\
         SCCACHE_IGNORE_SERVER_IO_ERROR = \"1\"\n\
         SCCACHE_CACHE_SIZE = \"40G\"\n\n\
         [session.volumes]\n\
         riff-cargo = \"$HOME/.cargo\"\n\
         riff-sccache = \"$HOME/.cache/sccache\"\n"
    )
}

/// Writes the program `path` with `body`.
fn script(path: &Path, body: &str) {
    isolated::write_program(path, body);
}

/// A fake `gh` that logs each call to `bin/gh.log`. `api user` gives the
/// account of mike on GitHub. The branch has no
/// pull request when `bin/no-pr` is there. The issue has the label
/// `no-verify` when `bin/no-verify` is there. `pr view` waits while
/// `bin/pr-hold` is there, and the view of the milestone of the issue
/// while `bin/milestone-hold` is there. For the look of a wave, the open
/// milestone is Wave 27, no pull request is open, and issue 12 is the
/// open issue of Wave 27 while `bin/wave-issue` is there. The default
/// branch of the repository is `main`, or the text of the file
/// `bin/branch`, and it does not read while `bin/branch-fails` is there. For the look at the default branch, the file `bin/gate`
/// holds the check runs of its head, and `issue create` files the fix
/// item 901.
fn fake_gh(bin: &Path) {
    let body = r#"#!/bin/sh
dir=$(dirname "$0")
echo "gh $*" >> "$dir/gh.log"
branch=main
[ -f "$dir/branch" ] && branch=$(cat "$dir/branch")
case "$*" in
  'api repos/como-technologies/riff --jq .default_branch')
    if [ -f "$dir/branch-fails" ]; then echo 'gh: HTTP 502' >&2; exit 1; fi
    echo "$branch" ;;
  'auth token') echo GHTOKEN ;;
  'api user') echo '{"login":"mike","id":7,"name":"Mike Sandman"}' ;;
  'api repos/como-technologies/riff --jq .permissions.push') echo true ;;
  'issue view 12 --json number,state,milestone,body')
    while [ -f "$dir/milestone-hold" ]; do sleep 0.05; done
    printf '%s\n' '{"number":12,"state":"OPEN","milestone":{"title":"Wave 27"},"body":"Add a line.\n\nDone when: x."}' ;;
  'issue view 12 --json number,labels')
    if [ -f "$dir/no-verify" ]; then echo '{"number":12,"labels":[{"name":"no-verify"}]}'
    else echo '{"number":12,"labels":[]}'; fi ;;
  'pr view worktree-issue-12 --json number,url,headRefOid,state')
    while [ -f "$dir/pr-hold" ]; do sleep 0.05; done
    [ -f "$dir/no-pr" ] && exit 1
    echo '{"number":40,"url":"https://github.com/como-technologies/riff/pull/40","headRefOid":"1a2b3c4d5e6f","state":"OPEN"}' ;;
  'api repos/como-technologies/riff/milestones?state=open&per_page=100')
    echo '[{"title":"Wave 27"}]' ;;
  'api repos/como-technologies/riff') echo "{\"default_branch\":\"$branch\"}" ;;
  "api repos/como-technologies/riff/rules/branches/$branch?per_page=100") echo '[{"type":"required_status_checks","parameters":{"required_status_checks":[{"context":"Gate"},{"context":"riff/verify"}]}}]' ;;
  "api repos/como-technologies/riff/commits/$branch/check-runs?check_name=Gate")
    if [ -f "$dir/gate" ]; then cat "$dir/gate"; else echo '{"check_runs":[]}'; fi ;;
  'label create '*) ;;
  'issue create '*) echo 'https://github.com/como-technologies/riff/issues/901' ;;
  'pr list --repo como-technologies/riff '*) echo '[]' ;;
  'issue list --repo como-technologies/riff '*)
    if [ -f "$dir/wave-issue" ]; then
      echo '[{"number":12,"body":"Done when: x.","comments":[],"milestone":{"title":"Wave 27"},"labels":[]}]'
    else echo '[]'; fi ;;
  *) exit 1 ;;
esac
"#;
    script(&bin.join("gh"), &body.replace("GHTOKEN", GH_TOKEN));
}

/// A fake `podman`. `image exists` fails when `bin/no-image` is there.
/// `unshare` makes each folder of its `find` or its `rm` writable, as the
/// root of the user namespace may write it, and runs it; it fails when
/// `bin/no-unshare` is there.
/// `pull` logs, and fails when `bin/no-pull` is there. `run` with
/// `--network=none` prints the version of `claude` and `gh` in the image,
/// and of `/usr/local/bin/gh` when `bin/own-gh` is there, else it fails as
/// podman does for a file that is not in the image. `run` logs, with its
/// nice value in `bin/run.nice` and the weight of the slice of riff at
/// its start in `bin/run.slice`, and
/// plays the container on the host: it runs the riff of the bind at
/// `/opt/riff/riff` as the entrypoint, `riff relay`, with the socket of
/// the bind at `/run/riff`. With `bin/clone`, it also makes the folder of
/// the volume of the clone, runs the relay in the working folder, and
/// gives it `RIFF_CLONE` and `GH_CONFIG_DIR` of its `-e` values, so the
/// relay clones as in a container. With `bin/clone-fails` too, the volume
/// has a file, so the clone fails. With `-d` (a terminal), it runs it in
/// the background, and `wait` waits for its end. `stop` logs, and ends the
/// `run`. `container inspect` says `true` while the `run` runs, and gives the text of
/// `bin/digest` as the image digest, or fails with no such file. `attach`
/// and `exec` log, and end at once. An `exec` whose command does not
/// start with `nice -n 19` fails with 127. `attach` and `exec -it` first turn
/// on the mouse reports of the terminal ([`MOUSE_ON`]). `volume inspect`
/// of `riff-sccache` gives the folder `bin/volume` when it is there.
/// `info` gives `bin/volumes` as the folder of the volumes, and `volume
/// inspect --all` gives no volume. `info` fails when `bin/no-info` is
/// there, with a warning line before its error, and `volume inspect
/// --all` when `bin/no-volumes` is there. With
/// `bin/no-network`, the
/// look-up of `exec ... getent` fails: the container has no network. With
/// `bin/exit-in-attach`, `attach`
/// first ends the `run`, as `/exit` in the lead does. A zombie counts as
/// ended. The `run`
/// with `-d` exits, so PID 1 becomes the parent of the relay. When PID 1
/// does not reap orphans, the relay stays a zombie after its end (#791).
/// When PID 1 reaps it, the process is dead (`X`) or gone in the look at
/// its state: that counts as ended too (#1874).
fn fake_podman(bin: &Path) {
    let body = r#"#!/bin/sh
dir=$(dirname "$0")
# True while the process $1 runs. A zombie (Z), a dead process (X) and a
# process that PID 1 reaped after the kill -0 have ended.
alive() {
  kill -0 "$1" 2>/dev/null || return 1
  case "$(sed -n 's/^.*) \(.\).*/\1/p' "/proc/$1/stat" 2>/dev/null)" in
    '' | Z | X) return 1 ;;
  esac
}
case "$1" in
  image) [ -f "$dir/no-image" ] && exit 1; exit 0 ;;
  pull) echo "podman $*" >> "$dir/podman.log"; [ -f "$dir/no-pull" ] && exit 125
    rm -f "$dir/no-image"; exit 0 ;;
  stop) echo "podman $*" >> "$dir/podman.log"; kill "$(cat "$dir/run.pid")"; exit 0 ;;
  # Each exec of riff runs its command at nice 19 in the container: else
  # it fails as for no such program (01M778VZCT30WV6VBP2GY1HNBD).
  exec) [ "$2" = -it ] && name=$3 || name=$2
    case " $* " in *" $name nice -n 19 "*) ;; *) exit 127 ;; esac
    # The count of the links of a file in the container: the file `links`
    # holds it.
    if [ "$6" = stat ]; then cat "$dir/links" 2>/dev/null; exit; fi
    # The look-up of a host in the container: exit 2 (no address) when the
    # file `no-network` is there.
    if [ "$6" = getent ]; then [ -f "$dir/no-network" ] && exit 2; exit 0; fi
    echo "podman $*" >> "$dir/podman.log"
    # The claude of a terminal turns on the mouse reports.
    [ "$2" = -it ] && printf '\033[?1003h'
    exit 0 ;;
  attach) echo "podman $*" >> "$dir/podman.log"
    printf '\033[?1003h'
    # The person types /exit in the lead: its container ends.
    if [ "$1" = attach ] && [ -f "$dir/exit-in-attach" ]; then
      kill "$(cat "$dir/run.pid")"
      while alive "$(cat "$dir/run.pid")"; do sleep 0.05; done
    fi
    exit 0 ;;
  wait)
    pid=$(cat "$dir/run.pid")
    while alive "$pid"; do sleep 0.05; done
    echo 0; exit 0 ;;
  container)
    # The image digest of the container: the file `digest`, else no answer.
    if [ "$4" = "{{.ImageDigest}}" ]; then cat "$dir/digest" 2>/dev/null || exit 1; exit 0; fi
    if [ -f "$dir/run.pid" ] && alive "$(cat "$dir/run.pid")"; then
      echo true
    else
      echo false
    fi
    exit 0 ;;
  # The folder of the volumes, and no volume. Each fails while the file
  # `no-info` or `no-volumes` is there: `info` with a warning line first.
  info) [ "$*" = "info --format {{.Store.VolumePath}}" ] || exit 2
    if [ -f "$dir/no-info" ]; then
      printf 'level=warning msg="old config"\nError: cannot read the store\n' >&2; exit 125
    fi
    echo "$dir/volumes"; exit 0 ;;
  volume)
    if [ "$*" = "volume inspect --all" ]; then
      if [ -f "$dir/no-volumes" ]; then echo 'Error: cannot list the volumes' >&2; exit 125; fi
      echo "[]"; exit 0
    fi
    [ "$*" = "volume inspect --format {{.Mountpoint}} riff-sccache" ] || exit 2
    [ -d "$dir/volume" ] || exit 125
    echo "$dir/volume"; exit 0 ;;
  # The root of the user namespace may write each folder: the fake makes
  # each folder under the folder of a find or an rm writable, then runs
  # it. It fails while the file `no-unshare` is there.
  unshare) echo "podman $*" >> "$dir/podman.log"
    if [ -f "$dir/no-unshare" ]; then echo 'Error: cannot unshare' >&2; exit 125; fi
    shift
    case "$1" in
      find) chmod -R u+w "$2" ;;
      rm) chmod -R u+w "$4" ;;
    esac
    exec "$@" ;;
  # The daemon reads the version of claude and gh in the image
  # (01M5SNTPHHXP54YBTV09JNRY3F): new enough, and no container starts.
  run) case " $* " in
    *" --network=none "*)
      case " $* " in
        *" --entrypoint claude "*)
          if [ -f "$dir/old-claude" ]; then echo "0.0.1 (Claude Code)"
          else echo "999.0.0 (Claude Code)"; fi ;;
        *" --entrypoint gh "*) echo "gh version 999.0.0 (2026-01-01)" ;;
        # The image has its own gh at /usr/local/bin/gh when the file
        # `own-gh` is there, else podman finds no such file (#1595).
        *" --entrypoint /usr/local/bin/gh "*)
          [ -f "$dir/own-gh" ] || exit 127
          echo "gh version 2.102.0 (2026-01-01)" ;;
      esac
      exit 0 ;;
    esac ;;
  *) exit 2 ;;
esac
printf '%s\n' "$@" > "$dir/run.args"
nice > "$dir/run.nice"
cat "$dir/slice.weight" > "$dir/run.slice" 2>/dev/null
printf '%s' "$GH_TOKEN" > "$dir/run.token"
printf '%s' "$INVOCATION_ID" > "$dir/run.invocation"
echo $$ > "$dir/run.pid"
shift
while [ $# -gt 0 ]; do
  case "$1" in
    -v)
      case "$2" in
        *:/opt/riff/riff:ro) relay="${2%:/opt/riff/riff:ro}" ;;
        *:/run/riff:ro) socket="${2%:/run/riff:ro}/riff.sock" ;;
      esac
      shift 2 ;;
    # With `clone`, the container gets the plan of its clone, the folder
    # of its gh and its new volume, as podman gives them.
    -e)
      case "$2" in
        RIFF_CLONE=*) plan="${2#RIFF_CLONE=}" ;;
        GH_CONFIG_DIR=*) ghdir="${2#GH_CONFIG_DIR=}" ;;
      esac
      shift 2 ;;
    --mount)
      case "$2" in
        type=volume,destination=*) volume="${2#type=volume,destination=}"; volume="${volume%%,*}" ;;
      esac
      shift 2 ;;
    -d) detach=1; shift ;;
    -w) workdir="$2"; shift 2; break ;;
    *) shift ;;
  esac
done
if [ -f "$dir/clone" ] && [ -n "$plan" ]; then
  mkdir -p "$volume" && cd "$workdir" || exit 125
  [ -f "$dir/clone-fails" ] && touch "$volume/mine"
  export RIFF_CLONE="$plan" GH_CONFIG_DIR="$ghdir"
fi
# The image, then the entrypoint /opt/riff/riff.
shift 2
if [ -n "$detach" ]; then
  env RIFF_SOCKET="$socket" "$relay" "$@" < /dev/null > "$dir/terminal.out" 2>&1 &
  echo $! > "$dir/run.pid"
  exit 0
fi
exec env RIFF_SOCKET="$socket" "$relay" "$@"
"#;
    script(&bin.join("podman"), body);
}

/// A fake `claude` in the container. It logs its arguments, its `PATH` and
/// its `RIFF_CLONE` (to `bin/claude.clone`),
/// takes the start text, waits while `bin/hold` is there, moves
/// `origin/main` of the clone to a new commit when `bin/new-base` is
/// there, commits a file in its working folder when `bin/commit` is
/// there, and prints
/// `bin/events`. When `bin/tools` is there, it first sends its lines to
/// the riff tools, through the `riff relay mcp` of its MCP config, and
/// logs the answers to `bin/mcp.out` until it has one for each request.
/// Then, for each of `bin/later` and `bin/last` that is there, it waits
/// for the file `.go` beside it, and prints it. It adds the rest of its
/// stdin to `bin/run.rest`, and ends when its stdin closes. With
/// `bin/linger`, it does not end then, as `claude -p` does not end while
/// a background task runs.
fn fake_claude(bin: &Path) {
    let body = r#"#!/bin/sh
dir=$(dirname "$0")
printf '%s\n' "$PATH" > "$dir/claude.path"
printf '%s\n' "$@" > "$dir/claude.args"
printf '%s' "${RIFF_CLONE-}" > "$dir/claude.clone"
IFS= read -r line
printf '%s\n' "$line" > "$dir/run.stdin"
while [ -f "$dir/hold" ]; do sleep 0.05; done
# With `new-base`, the default branch of origin in the clone moves to a
# new commit that the main clone does not have: the bundle needs it.
if [ -f "$dir/new-base" ]; then
  git -c user.name=w -c user.email=w@w -c commit.gpgsign=false commit -q --allow-empty -m base &&
    git update-ref refs/remotes/origin/main HEAD || exit 3
fi
# With `commit`, it commits a file in its working folder: the clone.
if [ -f "$dir/commit" ]; then
  echo work > work.md && git add work.md &&
    git -c user.name=w -c user.email=w@w -c commit.gpgsign=false commit -q -m "WIP: work" || exit 3
fi
echo "a line on stderr with GHTOKEN" >&2
if [ -f "$dir/tools" ]; then
  for arg; do config=$arg; done
  riff=$(printf '%s' "$config" | sed -n 's/.*"command":"\([^"]*\)".*/\1/p')
  mkfifo "$dir/mcp.in"
  "$riff" relay mcp < "$dir/mcp.in" > "$dir/mcp.out" &
  exec 3> "$dir/mcp.in"
  cat "$dir/tools" >&3
  want=$(grep -c '"id"' "$dir/tools")
  while [ "$(grep -c '"id"' "$dir/mcp.out")" -lt "$want" ]; do sleep 0.05; done
  exec 3>&-
  wait
fi
cat "$dir/events"
for stage in later last; do
  if [ -f "$dir/$stage" ]; then
    while [ ! -f "$dir/$stage.go" ]; do sleep 0.05; done
    cat "$dir/$stage"
  fi
done
cat >> "$dir/run.rest"
touch "$dir/run.closed"
if [ -f "$dir/linger" ]; then
  while :; do sleep 0.05; done
fi
"#;
    script(&bin.join("claude"), &body.replace("GHTOKEN", GH_TOKEN));
}

/// A fake `systemd-run` that logs each call to `bin/systemd-run.log`, and
/// runs the command after the `--` in its place, with the
/// `INVOCATION_ID` of its scope, as `systemd-run --scope` does
/// (01M5RG2AS2CYJPWGKTV7N2HNYP, 01M78TQ48B5JQXGRSDBGWMZDS7).
fn fake_systemd_run(bin: &Path) {
    let body = r#"#!/bin/sh
dir=$(dirname "$0")
echo "systemd-run $*" >> "$dir/systemd-run.log"
while [ "$1" != -- ]; do shift; done
shift
export INVOCATION_ID=riff-test-scope
exec "$@"
"#;
    script(&bin.join("systemd-run"), body);
}

/// A fake `systemctl --user` that logs each call to `bin/systemctl.log`.
/// `restart riff.service` starts `$FAKE_RIFF daemon` in the background,
/// as systemd does, and writes its pid to `bin/daemon.pid`. `disable
/// --now riff.service` stops it with a SIGTERM.
/// `is-active riff.service` says `active` while that daemon runs.
/// `is-active graphical-session.target` says `active` when the file
/// `bin/desktop` is there: a host with a desktop.
/// `show --property=MainPID` gives that pid. `--no-block try-restart
/// riff.service` does what the file `bin/try-restart` says: `stop` ends
/// this `systemctl` with a SIGTERM, as the stop of the unit does; other
/// text goes to stderr with the exit code 1. With no file, it exits 0.
/// `set-property --runtime riff.slice CPUWeight=N` writes N to
/// `bin/slice.weight`, or fails with the exit code 1 when `bin/no-slice`
/// is there.
pub fn fake_systemctl(bin: &Path) {
    let body = r#"#!/bin/sh
dir=$(dirname "$0")
echo "systemctl $*" >> "$dir/systemctl.log"
case "$*" in
  '--user set-property --runtime riff.slice CPUWeight='*)
    if [ -f "$dir/no-slice" ]; then
      echo 'Failed to set unit properties on riff.slice: Access denied' >&2; exit 1
    fi
    printf '%s\n' "${5#CPUWeight=}" > "$dir/slice.weight" ;;
  '--user is-active riff.service')
    if [ -f "$dir/daemon.pid" ] && kill -0 "$(cat "$dir/daemon.pid")" 2>/dev/null; then
      echo active; exit 0
    fi
    echo inactive; exit 3 ;;
  '--user is-active graphical-session.target')
    if [ -f "$dir/desktop" ]; then
      echo active; exit 0
    fi
    echo inactive; exit 3 ;;
  '--user show --property=MainPID --value riff.service')
    n=0
    while [ ! -s "$dir/daemon.pid" ] && [ $n -lt 200 ]; do sleep 0.05; n=$((n + 1)); done
    cat "$dir/daemon.pid" 2>/dev/null || echo 0 ;;
  '--user --no-block try-restart riff.service')
    if [ -f "$dir/try-restart" ]; then
      if [ "$(cat "$dir/try-restart")" = stop ]; then
        kill -TERM $$
      fi
      cat "$dir/try-restart" >&2
      exit 1
    fi ;;
  '--user disable --now riff.service')
    [ -f "$dir/daemon.pid" ] && kill "$(cat "$dir/daemon.pid")" 2>/dev/null ;;
  '--user restart riff.service')
    "$FAKE_RIFF" daemon >> "$dir/daemon.out" 2>&1 &
    echo $! > "$dir/daemon.pid" ;;
esac
exit 0
"#;
    script(&bin.join("systemctl"), body);
}

/// Waits until the text of `file` holds `part`.
pub async fn wait_for(file: &Path, part: &str) {
    let started = Instant::now();
    while !std::fs::read_to_string(file)
        .unwrap_or_default()
        .contains(part)
    {
        assert!(
            started.elapsed() < isolated::HANG,
            "{} has no {part:?}, it holds:\n{}",
            file.display(),
            std::fs::read_to_string(file).unwrap_or_default()
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// Asks the socket `riff.sock` in the folder `dir` of a session who it
/// is: one line of JSON. It connects through a descriptor of the folder,
/// as riff does, so a long path works.
fn who_is(dir: &Path) -> Value {
    use std::io::{BufRead, Write};
    use std::os::fd::AsRawFd;
    let folder = std::fs::File::open(dir).unwrap();
    let path = format!("/proc/self/fd/{}/riff.sock", folder.as_raw_fd());
    let mut conn = std::os::unix::net::UnixStream::connect(path).unwrap();
    // A relay of the protocol before this one: the daemon takes it.
    let hello = format!(
        "{{\"ask\":\"hello\",\"protocol\":{}}}\n",
        riff::daemon::PROTOCOL - 1
    );
    conn.write_all(hello.as_bytes()).unwrap();
    let mut line = String::new();
    std::io::BufReader::new(conn).read_line(&mut line).unwrap();
    serde_json::from_str(&line).unwrap()
}

/// `token` with the escape sequence `escape` after its first [`SPLIT`]
/// bytes.
fn split(token: &str, escape: &str) -> String {
    let (start, rest) = token.split_at(SPLIT);
    format!("{start}{escape}{rest}")
}

/// The tokens in the tool result of [`events`]: each one, the refresh
/// token, and each one split by each of [`SPLITS`].
fn leaked() -> Vec<String> {
    let mut all = vec![GH_TOKEN.to_owned(), ACCESS.to_owned(), REFRESH.to_owned()];
    for escape in SPLITS {
        all.extend([split(GH_TOKEN, escape), split(ACCESS, escape)]);
    }
    all
}

/// The line of the tool result of [`events`] on the terminal: one
/// `[secret]` for each token of [`leaked`].
fn tool_failed() -> String {
    let hidden = vec!["[secret]"; leaked().len()].join(" and ");
    format!("! the tool failed: token {hidden} leaked")
}

/// The second tool result of [`events`]: an OSC splits the access token
/// across two text blocks (01M7GKJNQ7TTGGWSF56YM8784Q).
fn osc_split() -> String {
    let (start, rest) = ACCESS.split_at(SPLIT);
    format!(
        r#"{{"type":"tool_result","is_error":true,"content":[{{"type":"text","text":"{start}\u001b]0;"}},{{"type":"text","text":"t\u0007{rest}"}}]}}"#
    )
}

/// The line of [`osc_split`] on the terminal.
const OSC_FAILED: &str = "! the tool failed: [secret] [secret]";

/// The events of one turn of a fake `claude`. A tool result holds the
/// tokens, also split by an escape sequence: riff must not show them.
fn events() -> String {
    let leaked = leaked().join(" and ");
    let osc = osc_split();
    [
        r#"{"type":"system","subtype":"init","session_id":"s","model":"claude-opus-5-5","permissionMode":"auto"}"#.to_owned(),
        r#"{"type":"assistant","message":{"content":[{"type":"text","text":"I read the issue."},{"type":"tool_use","name":"Bash","input":{"command":"gh issue view 12 --comments"}}]}}"#.to_owned(),
        format!(r#"{{"type":"user","message":{{"content":[{{"type":"tool_result","is_error":true,"content":"token {leaked} leaked"}},{osc}]}}}}"#),
        r#"{"type":"system","subtype":"vcs_state_changed","action":"push","branch":"worktree-issue-12"}"#.to_owned(),
        r#"{"type":"result","subtype":"success","is_error":false,"num_turns":3,"duration_ms":5000,"total_cost_usd":0.25,"result":"https://github.com/como-technologies/riff/pull/40"}"#.to_owned(),
    ]
    .join("\n")
        + "\n"
}

fn text(out: &[u8]) -> String {
    String::from_utf8_lossy(out).into_owned()
}

/// Runs `git ARGS` in `dir`, with no config of the person, and gives
/// its stdout.
pub(crate) fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {}", text(&out.stderr));
    text(&out.stdout).trim().to_owned()
}

/// The repository of the tests, a project of the riff of [`server`].
const REPO: &str = "como-technologies/riff";

/// The container of the lead of [`REPO`].
const LEAD_NAME: &str = "riff-lead-como-technologies-riff";

/// A riff-server of [`no_project`] where [`REPO`] is a project that
/// allows each host: a wave and a lead run only for a project (#1863).
async fn server() -> Arc<Served> {
    let served = no_project().await;
    crate::github_apps::enroll(&served.signed, &served.github, REPO, &[]).await;
    served
}

/// A real riff-server of this build that needs a sign-in, with the two
/// GitHub Apps of the riff on a fake GitHub that has them on
/// `como-technologies/riff`. So each session gets a token of an App: no
/// session gets the token of the person (01M6Z87A04EXTT1FFJSJ1EM6TB). It
/// has no project.
async fn no_project() -> Arc<Served> {
    let github = FakeGitHub::start().await;
    {
        let mut seen = github.seen();
        seen.installed = true;
        // The Apps are on the repository of the tests too.
        for app in [101, 202] {
            seen.added
                .insert(app, vec!["como-technologies/riff".into()]);
        }
        seen.hour = true;
    }
    let keys = crate::github_apps::keys_dir();
    let signed = crate::github_apps::serve(&github, At::Dir(keys.path().to_owned())).await;
    Arc::new(Served {
        signed,
        github,
        _keys: keys,
    })
}

/// A riff-server of [`server`], with its fake GitHub and the folder of
/// the keys of its Apps.
struct Served {
    /// The server: it fails the test at a call with no token.
    signed: crate::common::Signed,
    /// The fake GitHub of the Apps.
    github: FakeGitHub,
    _keys: tempfile::TempDir,
}

/// Each path in `dir`, below it, with the size of each file.
fn listing(dir: &Path) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut todo = vec![dir.to_owned()];
    while let Some(next) = todo.pop() {
        for entry in std::fs::read_dir(&next).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            let meta = std::fs::symlink_metadata(&path).unwrap();
            let name = path.strip_prefix(dir).unwrap().display().to_string();
            if meta.is_dir() {
                out.insert(format!("{name}/"));
                todo.push(path);
            } else {
                out.insert(format!("{name} {}", meta.len()));
            }
        }
    }
    out
}

/// One machine: its environment, the fakes, the origin, the main clone
/// of the person, and its riff daemon.
struct Machine {
    env: Isolated,
    bin: tempfile::TempDir,
    _origin: tempfile::TempDir,
    main: PathBuf,
    server: String,
    /// The signed server of `server`, with its Apps.
    _signed: Option<Arc<Served>>,
    daemon: Option<std::process::Child>,
    /// The quiet limit of the daemon, when the test sets one.
    quiet: Option<Duration>,
    /// The time of no write that makes a lead idle for the daemon, when the
    /// test sets one.
    lead_idle: Option<Duration>,
    /// The time between two looks of the daemon at its facts, when the test
    /// sets one.
    facts_every: Option<Duration>,
    /// The name of this host in each command of riff.
    host: &'static str,
}

impl Drop for Machine {
    fn drop(&mut self) {
        if let Some(mut daemon) = self.daemon.take() {
            let _ = daemon.kill();
            let _ = daemon.wait();
        }
    }
}

impl Machine {
    async fn new() -> Machine {
        Machine::with_quiet(None).await
    }

    /// A machine whose daemon has the quiet limit `quiet`.
    async fn with_quiet(quiet: Option<Duration>) -> Machine {
        Machine::with_server(quiet, server().await).await
    }

    /// A machine with a riff-server that needs no sign-in. The proxy of
    /// [`Proxy`] has another URL than the server. A token binds to the
    /// URL of the server (DPoP), so a signed call through the proxy fails.
    async fn open() -> Machine {
        let (listener, url) = crate::common::listen().await;
        Machine::open_on(listener, url).await
    }

    /// As [`Machine::open`], on `listener` with the URL `url`.
    async fn open_on(listener: TcpListener, url: String) -> Machine {
        tokio::spawn(async move { axum::serve(listener, riff_server::router()).await.unwrap() });
        Machine::build(None, url, None).await
    }

    /// A machine whose daemon has the quiet limit `quiet`, with the
    /// riff-server `server`.
    async fn with_server(quiet: Option<Duration>, signed: Arc<Served>) -> Machine {
        Machine::build(quiet, signed.signed.to_string(), Some(signed)).await
    }

    async fn build(
        quiet: Option<Duration>,
        server: String,
        signed: Option<Arc<Served>>,
    ) -> Machine {
        let env = Isolated::new();
        let bin = tempfile::tempdir().unwrap();
        fake_gh(bin.path());
        fake_podman(bin.path());
        fake_systemd_run(bin.path());
        fake_claude(bin.path());
        fake_systemctl(bin.path());
        std::fs::write(bin.path().join("events"), events()).unwrap();

        // The origin: OWNER/REPO from its path, as on GitHub.
        let origin = tempfile::tempdir().unwrap();
        let bare = origin.path().join("como-technologies/riff.git");
        std::fs::create_dir_all(&bare).unwrap();
        git(&bare, &["init", "-q", "--bare", "-b", "main"]);
        let seed = origin.path().join("seed");
        std::fs::create_dir_all(&seed).unwrap();
        git(&seed, &["init", "-q", "-b", "main"]);
        std::fs::write(seed.join("README.md"), "riff\n").unwrap();
        std::fs::write(seed.join("riff.toml"), riff_toml()).unwrap();
        git(&seed, &["add", "README.md", "riff.toml"]);
        git(&seed, &["commit", "-q", "-m", "one"]);
        git(&seed, &["push", "-q", bare.to_str().unwrap(), "main"]);
        let main = env.path().join("src/riff");
        std::fs::create_dir_all(main.parent().unwrap()).unwrap();
        git(
            env.path(),
            &[
                "clone",
                "-q",
                bare.to_str().unwrap(),
                main.to_str().unwrap(),
            ],
        );

        // The home of the person: a git config, the sign-in of claude
        // for 3 hours, and a gh config: no container gets a bind of it
        // (01M6WPMP035A93SM6SAJGS6MTC).
        let home = env.home();
        std::fs::write(home.join(".gitconfig"), "[user]\n\tname = Mike\n").unwrap();
        std::fs::create_dir_all(home.join(".claude")).unwrap();
        Machine::sign_in(&home, 180);
        std::fs::create_dir_all(home.join(".config/gh")).unwrap();
        std::fs::write(home.join(".config/gh/hosts.yml"), "github.com:\n").unwrap();

        let mut machine = Machine {
            env,
            bin,
            _origin: origin,
            main,
            server,
            _signed: signed,
            daemon: None,
            quiet,
            lead_idle: None,
            facts_every: None,
            host: "thelio",
        };
        machine.start_daemon().await;
        machine
    }

    /// Starts `riff daemon` of this machine as systemd does: with an
    /// `INVOCATION_ID`. Waits until it listens.
    async fn start_daemon(&mut self) {
        // The free memory of a test host is no matter: no floor.
        self.ok(None, &["daemon", "limit", "--floor", "0"]).await;
        let log = self.bin.path().join("daemon.out");
        let out = std::fs::File::create(&log).unwrap();
        let mut daemon = self.command(None, &["daemon"]);
        if let Some(quiet) = self.quiet {
            daemon.env(riff::daemon::QUIET_VAR, quiet.as_millis().to_string());
        }
        if let Some(idle) = self.lead_idle {
            daemon.env(riff::daemon::LEAD_IDLE_VAR, idle.as_millis().to_string());
        }
        if let Some(every) = self.facts_every {
            daemon.env(
                riff::daemon::facts::EVERY_VAR,
                every.as_millis().to_string(),
            );
        }
        let daemon = daemon
            .env("INVOCATION_ID", "riff-test-unit")
            .stdout(out.try_clone().unwrap())
            .stderr(out)
            .spawn()
            .unwrap();
        self.daemon = Some(daemon);
        wait_for(&log, "The riff daemon listens on").await;
    }

    /// Stops the daemon with a SIGTERM, as systemd does, and gives its
    /// exit.
    async fn stop_daemon(&mut self) -> std::process::ExitStatus {
        let mut daemon = self.daemon.take().unwrap();
        let pid = nix::unistd::Pid::from_raw(daemon.id() as i32);
        nix::sys::signal::kill(pid, nix::sys::signal::Signal::SIGTERM).unwrap();
        tokio::task::spawn_blocking(move || daemon.wait().unwrap())
            .await
            .unwrap()
    }

    /// The folder of the socket of the session in the container `name`.
    fn socket_dir(&self, name: &str) -> PathBuf {
        self.env.riff_home().join("daemon/sessions").join(name)
    }

    /// The sign-in of claude, for `minutes` from now.
    fn sign_in(home: &Path, minutes: i64) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        let file = serde_json::json!({"claudeAiOauth": {
            "accessToken": ACCESS,
            "refreshToken": REFRESH,
            "expiresAt": now + minutes * 60_000,
        }});
        std::fs::write(home.join(".claude/.credentials.json"), file.to_string()).unwrap();
    }

    /// The token of `riff claude-token` on this machine: the lead needs
    /// it (01M77Y6ZQ76DTX470STN8ATTA9).
    fn claude_token(&self) {
        let secrets = self.env.riff_home().join("secrets");
        riff_client::secrets::file_set(&secrets, riff::claude_token::NAME, "sk-ant-oat01-FAKElead")
            .unwrap();
    }

    /// `riff ARGS` in the main clone, with the fakes first in `PATH`. A
    /// `session` makes it a command of that session.
    fn command(&self, session: Option<&str>, args: &[&str]) -> Command {
        let path = format!(
            "{}:{}",
            self.bin.path().display(),
            std::env::var("PATH").unwrap()
        );
        crate::common::sign_in(&self.server, &self.env.riff_home(), "mike");
        let mut cmd = self.env.riff();
        cmd.args(args)
            .current_dir(&self.main)
            .env("RIFF_SERVER", &self.server)
            .env("RIFF_USER", "mike")
            .env("USER", "mike")
            .env("RIFF_HOST", self.host)
            .env("PATH", path);
        if let Some(session) = session {
            cmd.env("RIFF_SESSION", session);
        }
        cmd
    }

    async fn run(&self, session: Option<&str>, args: &[&str]) -> Output {
        let mut cmd = self.command(session, args);
        tokio::task::spawn_blocking(move || cmd.output().unwrap())
            .await
            .unwrap()
    }

    async fn ok(&self, session: Option<&str>, args: &[&str]) -> String {
        let out = self.run(session, args).await;
        assert!(out.status.success(), "riff {args:?}: {}", text(&out.stderr));
        text(&out.stdout)
    }

    /// `riff ARGS` of the person in the main clone, as on the host `host`:
    /// a riff home of its own, with the sign-in of the person and no
    /// daemon. The daemon of this machine is the daemon of another host.
    async fn run_on(&self, host: &str, args: &[&str]) -> Output {
        let home = tempfile::tempdir().unwrap();
        crate::common::sign_in(&self.server, home.path(), "mike");
        let mut cmd = self.command(None, args);
        cmd.env("RIFF_HOST", host).env("RIFF_HOME", home.path());
        tokio::task::spawn_blocking(move || cmd.output().unwrap())
            .await
            .unwrap()
    }

    /// A lead runs the riff, so a claim works. `whoami` registers the
    /// session. When `lead` finds no session, the failure shows what
    /// `whoami` printed and what `riff who` lists (#1401).
    async fn lead(&self) {
        self.ok(Some("lead1"), &["whoami"]).await;
        crate::common::lead_by_person(&self.server, &self.main, self.host, "mike", "lead1").await;
        self.ok(Some("lead1"), &["resume", "--riff"]).await;
    }

    /// The riff daemon of this host starts the lead of the project
    /// (01M77PT9TNP97MA89SYZPBJ6QY, 01M77Y6ZBV7C8Z332SAFKQCZ5A): the person
    /// resumes the riff, and `riff host join` gives the host the part
    /// workers and the lead loop. The loop claims the free claim lead and
    /// starts the lead in its container. Then `riff host leave` ends the
    /// wave and the lead loop: the lead runs on, and the host has the part
    /// lead only. The lead needs the claude token ([`Machine::claude_token`]).
    /// It gives the session ID of the lead.
    async fn daemon_lead(&self) -> String {
        self.ok(None, &["resume", "--riff"]).await;
        self.ok(None, &["host", "join"]).await;
        self.lead_starts().await;
        self.ok(None, &["host", "leave"]).await;
        lead_session_of(self)
    }

    /// Waits until the riff daemon of this host runs the container of the
    /// lead, and its fake claude got its first prompt.
    async fn lead_starts(&self) {
        self.status_until(LEAD_NAME).await;
        wait_for(&self.bin.path().join("run.args"), "--session-id").await;
    }

    /// Waits until the riff daemon of this host runs no container of the
    /// lead.
    async fn lead_ends(&self) {
        let started = Instant::now();
        while self
            .ok(None, &["daemon", "status"])
            .await
            .contains(LEAD_NAME)
        {
            assert!(started.elapsed() < isolated::HANG, "the lead did not end");
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }

    /// The one session folder of the item. Its lock file
    /// `ITEM-ID8.lock` is beside it.
    fn folder(&self, item: &str) -> PathBuf {
        let sessions = self.env.riff_home().join("sessions");
        let found: Vec<PathBuf> = std::fs::read_dir(&sessions)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| {
                p.is_dir()
                    && p.file_name()
                        .unwrap()
                        .to_string_lossy()
                        .starts_with(&format!("{item}-"))
            })
            .collect();
        assert_eq!(found.len(), 1, "{found:?}");
        found[0].clone()
    }

    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.bin.path().join(name)).unwrap_or_default()
    }

    /// `riff daemon status`, again until it has `part`.
    async fn status_until(&self, part: &str) -> String {
        let started = Instant::now();
        loop {
            let status = self.ok(None, &["daemon", "status"]).await;
            if status.contains(part) {
                return status;
            }
            assert!(
                started.elapsed() < isolated::HANG,
                "no {part:?} in: {status}"
            );
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }
}

/// 01M5SMW28KT5D5HPRH7KAZ8TVC: a `riff.toml` with no env and no volumes
/// gives the session none. riff sets no variable and no volume of a
/// language or a tool: no `RUSTC_WRAPPER`, no cargo or sccache volume, no
/// `CARGO_BUILD_JOBS`. The caps are only `--cpus` and `--memory`.
#[tokio::test]
async fn a_riff_toml_with_no_env_and_no_volumes_gives_the_session_none() {
    let machine = Machine::new().await;
    machine.lead().await;
    std::fs::write(
        machine.main.join("riff.toml"),
        format!("[session]\nimage = \"{PINNED}\"\n"),
    )
    .unwrap();
    git(&machine.main, &["commit", "-q", "-am", "no env"]);
    git(&machine.main, &["push", "-q", "origin", "main"]);

    let out = machine
        .run(None, &["run", "issue-12", "--image", IMAGE])
        .await;
    let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
    assert!(out.status.success(), "{stdout}\n{stderr}");
    let args = machine.read("run.args");
    for none in [
        "RUSTC_WRAPPER",
        "CARGO",
        "SCCACHE",
        "riff-cargo",
        "riff-sccache",
        "RUST",
    ] {
        assert!(!args.contains(none), "{none} in\n{args}");
    }
    // The caps stay: `--cpus` and `--memory`.
    let lines: Vec<&str> = args.lines().collect();
    assert!(lines.windows(2).any(|w| w == ["--cpus", "8"]), "{args}");
    assert!(lines.windows(2).any(|w| w == ["--memory", "8g"]), "{args}");
}

/// 01M5SMVVC4GQS310CVK3H9CMQ7: the env and the volumes come from the
/// merged `riff.toml`. An edit in the working tree that is not merged
/// changes nothing, and `$HOME` is the home of the person.
#[tokio::test]
async fn the_env_and_the_volumes_of_a_session_are_the_ones_of_the_merged_riff_toml() {
    let machine = Machine::new().await;
    machine.lead().await;
    let home = machine.env.home().display().to_string();
    let config = |env: &str| {
        format!(
            "[session]\nimage = \"{PINNED}\"\n\n[session.env]\n{env} = \"$HOME/.pip\"\n\n\
             [session.volumes]\nriff-pip = \"$HOME/.pip\"\n"
        )
    };
    std::fs::write(machine.main.join("riff.toml"), config("PIP_CACHE_DIR")).unwrap();
    git(&machine.main, &["commit", "-q", "-am", "pip"]);
    git(&machine.main, &["push", "-q", "origin", "main"]);
    // Not merged: this edit changes nothing.
    std::fs::write(machine.main.join("riff.toml"), config("NOT_MERGED")).unwrap();

    let out = machine
        .run(None, &["run", "issue-12", "--image", IMAGE])
        .await;
    let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
    assert!(out.status.success(), "{stdout}\n{stderr}");
    let args = machine.read("run.args");
    assert!(
        args.contains(&format!("\nPIP_CACHE_DIR={home}/.pip\n")),
        "{args}"
    );
    assert!(
        args.contains(&format!("\nriff-pip:{home}/.pip\n")),
        "{args}"
    );
    assert!(!args.contains("NOT_MERGED"), "{args}");
    assert!(!args.contains("RUSTC_WRAPPER"), "{args}");
    assert!(!args.contains("riff-cargo"), "{args}");
}

/// 01M7EW2106JGGTSZKMRG4N9SH0, 01M7EZCTGNFJ4CWN0WYXKJKRYV (#2158): `podman
/// info` and `podman volume inspect --all` fail, and the `riff.toml` binds
/// two volumes with write. No container starts, and `riff run` and the log
/// of the daemon say why. `riff daemon status` shows both causes in one
/// line: the volume inspect ran after the failed info, and the warning
/// line of `info` joins its error. Then only the volume inspect fails: its
/// cause is the last one. When podman lists its volumes again, the item
/// starts, the log says so one time, and the line goes. The good look at
/// the start of the daemon, with no fault before it, writes no line.
#[tokio::test]
async fn no_session_with_a_volume_starts_while_podman_cannot_list_its_volumes() {
    let machine = Machine::new().await;
    machine.lead().await;
    // The daemon answers after its look at its start.
    let status = machine.ok(None, &["daemon", "status"]).await;
    assert!(!status.contains("Volumes:"), "{status}");
    let read = "riff reads the folders of the podman volumes again: the sessions with a volume \
                start.\n";
    let log = machine.read("daemon.out");
    assert!(!log.contains(read), "{log}");
    let (no_info, no_volumes) = (
        machine.bin.path().join("no-info"),
        machine.bin.path().join("no-volumes"),
    );
    std::fs::write(&no_info, "").unwrap();
    std::fs::write(&no_volumes, "").unwrap();

    let out = machine
        .run(None, &["run", "issue-12", "--image", IMAGE])
        .await;
    let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
    assert!(!out.status.success(), "{stdout}\n{stderr}");
    let both = "podman info --format {{.Store.VolumePath}}: level=warning msg=\"old config\" \
                Error: cannot read the store; podman volume inspect --all: Error: cannot list \
                the volumes";
    let why = format!(
        "riff cannot read the folders of the podman volumes, so it starts no container that \
         binds a volume with write: {both}"
    );
    assert!(stderr.contains(&why), "{stderr}");
    let log = machine.read("daemon.out");
    assert!(log.contains(&format!("riff daemon: {why}\n")), "{log}");
    assert!(machine.read("run.args").is_empty());
    let status = machine.ok(None, &["daemon", "status"]).await;
    let line = "Volumes: riff cannot read the folders of the podman volumes, for ";
    assert!(status.contains(line), "{status}");
    let cause = format!(
        "No session with a volume starts. The last cause: {both}. riff reads them again at the \
         next start of a session with a volume.\n"
    );
    assert!(status.contains(&cause), "{status}");

    // podman info works, and the volume inspect still fails.
    std::fs::remove_file(&no_info).unwrap();
    let out = machine
        .run(None, &["run", "issue-12", "--image", IMAGE])
        .await;
    let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
    assert!(!out.status.success(), "{stdout}\n{stderr}");
    assert!(machine.read("run.args").is_empty());
    let status = machine.ok(None, &["daemon", "status"]).await;
    let inspect = "The last cause: podman volume inspect --all: Error: cannot list the volumes. \
                   riff reads them again";
    assert!(status.contains(inspect), "{status}");

    std::fs::remove_file(&no_volumes).unwrap();
    let out = machine
        .run(None, &["run", "issue-12", "--image", IMAGE])
        .await;
    let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
    assert!(out.status.success(), "{stdout}\n{stderr}");
    assert!(machine.read("run.args").contains("riff-cargo:"));
    let log = machine.read("daemon.out");
    assert_eq!(log.matches(read).count(), 1, "{log}");
    let status = machine.ok(None, &["daemon", "status"]).await;
    assert!(!status.contains("Volumes:"), "{status}");
}

/// 01M6VAQWECJ6N6VJF66KCMNYD1: a new item starts with `claude --model
/// MODEL`, with `model` in `[session]` of the merged `riff.toml`. An edit
/// in the working tree that is not merged changes nothing.
#[tokio::test]
async fn a_new_item_starts_with_the_model_of_the_merged_riff_toml() {
    let machine = Machine::new().await;
    machine.lead().await;
    let config = |model: &str| format!("[session]\nimage = \"{PINNED}\"\nmodel = \"{model}\"\n");
    std::fs::write(machine.main.join("riff.toml"), config("sonnet")).unwrap();
    git(&machine.main, &["commit", "-q", "-am", "sonnet"]);
    git(&machine.main, &["push", "-q", "origin", "main"]);
    // Not merged: this edit changes nothing.
    std::fs::write(machine.main.join("riff.toml"), config("haiku")).unwrap();

    let out = machine
        .run(None, &["run", "issue-12", "--image", IMAGE])
        .await;
    let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
    assert!(out.status.success(), "{stdout}\n{stderr}");
    let args = machine.read("run.args");
    let lines: Vec<&str> = args.lines().collect();
    let at = lines.iter().position(|a| *a == "claude").unwrap();
    assert_eq!(
        lines[at..at + 5],
        ["claude", "--effort", "xhigh", "--model", "sonnet"],
        "{args}"
    );
    assert_eq!(
        lines.iter().filter(|a| **a == "--model").count(),
        1,
        "{args}"
    );
    assert!(!args.contains("haiku"), "{args}");
}

/// 01M6W7VC9REZKE87T6YT5Z47A2: riff refuses `ANTHROPIC_MODEL` in
/// `[session.env]` of the merged `riff.toml`, also beside `model` in
/// `[session]`. The error names the key and the file, and says where the
/// model goes. No container starts.
#[tokio::test]
async fn riff_run_refuses_anthropic_model_in_the_env_of_the_riff_toml() {
    let machine = Machine::new().await;
    machine.lead().await;
    std::fs::write(
        machine.main.join("riff.toml"),
        format!(
            "[session]\nimage = \"{PINNED}\"\nmodel = \"opus\"\n\n\
             [session.env]\nANTHROPIC_MODEL = \"opus\"\n"
        ),
    )
    .unwrap();
    git(&machine.main, &["commit", "-q", "-am", "model in the env"]);
    git(&machine.main, &["push", "-q", "origin", "main"]);

    let out = machine
        .run(None, &["run", "issue-12", "--image", IMAGE])
        .await;
    let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
    assert!(!out.status.success(), "{stdout}\n{stderr}");
    assert!(
        stderr.contains(
            "riff.toml of origin/main: [session.env] ANTHROPIC_MODEL: riff sets the model \
             itself, with claude --model. Put model = \"opus\" in [session]"
        ),
        "{stderr}"
    );
    assert!(machine.read("run.args").is_empty());
    machine.ok(Some("lead1"), &["claim", "issue-12"]).await;
}

#[tokio::test]
async fn riff_run_gives_the_container_each_bind_and_value_and_writes_nothing_in_the_home() {
    let machine = Machine::new().await;
    machine.lead().await;
    let home = machine.env.home();
    std::fs::write(home.join(".claude.json"), r#"{"theme":"dark"}"#).unwrap();
    let before = listing(&home);

    // With no --image: the image that riff.toml pins. podman does not
    // have it, so riff pulls it.
    std::fs::write(machine.bin.path().join("no-image"), "").unwrap();
    let out = machine.run(None, &["run", "issue-12"]).await;
    let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
    assert!(out.status.success(), "{stdout}\n{stderr}");
    assert_eq!(
        machine.read("podman.log"),
        format!("podman pull {PINNED}\n")
    );
    assert!(stdout.contains(&format!("The riff daemon pulls the image {PINNED}.")));

    // The home of the person has no new file, and no file changed size.
    assert_eq!(listing(&home), before);

    // The arguments of podman: each bind and value, in order.
    let folder = machine.folder("issue-12");
    let clone = folder.join("clone");
    let git_dir = PathBuf::from(git(
        &machine.main,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    ));
    let args: Vec<String> = machine.read("run.args").lines().map(String::from).collect();
    let session = args[args.iter().position(|a| a == "--session-id").unwrap() + 1].clone();
    assert_eq!(session.len(), 36, "{session}");
    let short = &session[..8];
    assert!(folder.ends_with(format!("issue-12-{short}")), "{folder:?}");
    let (h, c, o, r) = (
        home.display().to_string(),
        clone.display().to_string(),
        git_dir.display().to_string(),
        riff::run::refs_in(&folder).display().to_string(),
    );
    let claude = folder.join("claude").display().to_string();
    let refs = riff::run::refs_in(&folder);
    let plan = riff::session_clone::Plan {
        path: clone.clone(),
        origin: riff::session_clone::Origin::github(REPO).unwrap(),
        main: git_dir.clone(),
        refs: refs.clone(),
        base: "main".parse().unwrap(),
        checkout: riff::session_clone::Checkout::Branch {
            name: "worktree-issue-12".parse().unwrap(),
            earlier: false,
            no_github: false,
        },
    }
    .to_var()
    .unwrap();
    // The folder of the token of the session: no token of the person
    // (01M6Z87A04EXTT1FFJSJ1EM6TB).
    let gh = folder.join("gh").display().to_string();
    let name = format!("riff-issue-12-{short}");
    let socket = machine.socket_dir(&name).display().to_string();
    let riff = machine.env.riff_path().display().to_string();
    let want: Vec<String> = [
        "run",
        "--rm",
        "-i",
        "--sig-proxy=false",
        "--name",
        &format!("riff-issue-12-{short}"),
        "--userns=keep-id",
        "--init",
        "--memory",
        "8g",
        "--cpus",
        "8",
        // 01M7755V17SGY2NW231WJ12WXN: the lowest CPU weight.
        "--cgroup-conf",
        "cpu.weight=1",
        // 01M778VSP6Z29FCPGX5S76ME1T: the container runs in the slice of
        // riff.
        "--cgroup-parent",
        "riff.slice",
        // 01M7DYR99QK609NF61GGCN75QQ: each tmpfs of the home has a size
        // of 1 GiB, so a large write there does not fill the memory.
        "--mount",
        &format!("type=tmpfs,destination={h},tmpfs-mode=0700,tmpfs-size=1g,U=true"),
        // The folders of the home: each folder above a bind, and the
        // folders of each session. The session user owns each
        // (01M748WY71EFVZR6SG5CCEQYE0).
        "--mount",
        &format!("type=tmpfs,destination={h}/.cache,tmpfs-mode=0755,tmpfs-size=1g,U=true"),
        "--mount",
        &format!("type=tmpfs,destination={h}/.local,tmpfs-mode=0755,tmpfs-size=1g,U=true"),
        "--mount",
        &format!("type=tmpfs,destination={h}/.local/share,tmpfs-mode=0755,tmpfs-size=1g,U=true"),
        "--mount",
        &format!("type=tmpfs,destination={h}/.local/state,tmpfs-mode=0755,tmpfs-size=1g,U=true"),
        // #2139: the clone is an empty volume of the container, and no
        // folder of the host. The relay clones there.
        "--mount",
        &format!("type=volume,destination={c},U=true"),
        // 01M7FMJJB0TZM8875T7GQZAJEA: the objects of the main clone, and
        // the list of the branches of its `origin` that the host wrote,
        // with no write: no config, no ref, no hook, no log.
        "-v",
        &format!("{o}/objects:{o}/objects:ro"),
        "-v",
        &format!("{r}:{r}:ro"),
        "-v",
        &format!("{h}/.gitconfig:{h}/.gitconfig:ro"),
        "-v",
        &format!("{claude}:{h}/.claude"),
        "-v",
        &format!("{h}/.claude/.credentials.json:{h}/.claude/.credentials.json:ro"),
        "-v",
        &format!("riff-cargo:{h}/.cargo"),
        "-v",
        &format!("riff-sccache:{h}/.cache/sccache"),
        "-v",
        &format!("{gh}:{gh}:ro"),
        "-v",
        &format!("{socket}:/run/riff:ro"),
        "-v",
        &format!("{riff}:/opt/riff/riff:ro"),
        // The same binary is the gh of the container (#1582).
        "-v",
        &format!("{riff}:/usr/local/bin/gh:ro"),
        "-e",
        &format!("HOME={h}"),
        "-e",
        "USER=mike",
        "-e",
        "LOGNAME=mike",
        "-e",
        "GIT_CONFIG_COUNT=5",
        "-e",
        "GIT_CONFIG_KEY_0=commit.gpgsign",
        "-e",
        "GIT_CONFIG_VALUE_0=false",
        "-e",
        "GIT_CONFIG_KEY_1=credential.https://github.com.helper",
        "-e",
        "GIT_CONFIG_VALUE_1=",
        "-e",
        "GIT_CONFIG_KEY_2=credential.https://github.com.helper",
        "-e",
        "GIT_CONFIG_VALUE_2=!gh auth git-credential",
        "-e",
        &format!("CLAUDE_CONFIG_DIR={h}/.claude"),
        "-e",
        &format!("RIFF_CLONE={plan}"),
        "-e",
        &format!("CARGO_HOME={h}/.cargo"),
        "-e",
        &format!("SCCACHE_DIR={h}/.cache/sccache"),
        "-e",
        "RUSTC_WRAPPER=sccache",
        "-e",
        "SCCACHE_IDLE_TIMEOUT=0",
        "-e",
        "SCCACHE_IGNORE_SERVER_IO_ERROR=1",
        "-e",
        "SCCACHE_CACHE_SIZE=40G",
        "-e",
        &format!("GH_CONFIG_DIR={gh}"),
        "-e",
        "GIT_CONFIG_KEY_3=user.name",
        "-e",
        "GIT_CONFIG_VALUE_3=riff-acme[bot]",
        "-e",
        "GIT_CONFIG_KEY_4=user.email",
        "-e",
        "GIT_CONFIG_VALUE_4=1101+riff-acme[bot]@users.noreply.github.com",
        "-e",
        "RIFF_SOCKET=/run/riff/riff.sock",
        "-e",
        "RIFF_USER=mike",
        "-w",
        &c,
        PINNED,
        "/opt/riff/riff",
        "relay",
        "--",
        "claude",
        "--effort",
        "xhigh",
        "--model",
        "opus",
        "-p",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--verbose",
        "--session-id",
        &session,
        "--permission-mode",
        "auto",
    ]
    .map(String::from)
    .to_vec();
    assert_eq!(args, want);
    // 01M7755V17SGY2NW231WJ12WXN: podman of a worker runs at nice 19.
    assert_eq!(machine.read("run.nice").trim(), "19");
    // 01M778VSP6Z29FCPGX5S76ME1T: the slice of riff has the lowest CPU
    // weight before the container starts in it.
    assert_eq!(machine.read("run.slice").trim(), "1");
    assert!(
        machine
            .read("systemctl.log")
            .contains("systemctl --user set-property --runtime riff.slice CPUWeight=1\n"),
        "{}",
        machine.read("systemctl.log")
    );

    // The relay starts claude with the riff tools: the MCP server riff
    // runs riff relay mcp, with the binary of the relay.
    let claude_args: Vec<String> = machine
        .read("claude.args")
        .lines()
        .map(String::from)
        .collect();
    assert_eq!(claude_args[..14], want[want.len() - 14..]);
    assert_eq!(claude_args[14], "--mcp-config");
    let config: Value = serde_json::from_str(&claude_args[15]).unwrap();
    assert_eq!(
        config,
        serde_json::json!({"mcpServers": {"riff": {
            "type": "stdio",
            "command": riff,
            "args": ["relay", "mcp"],
        }}})
    );

    // No token of the person (01M6Z87A04EXTT1FFJSJ1EM6TB): podman gets no
    // GH_TOKEN, and the session gets a token of the session App of
    // riff-server, for its one repository, with the rights of a worker.
    assert_eq!(machine.read("run.token"), "");
    assert!(!args.iter().any(|a| a.contains(GH_TOKEN)));
    let (app, asked) = {
        let github = machine._signed.as_ref().unwrap().github.seen();
        assert!(!github.tokens.is_empty(), "no token of an App");
        github.asked[0].clone()
    };
    assert_eq!(app, 101);
    assert_eq!(
        asked["repositories"],
        serde_json::json!(["riff"]),
        "{asked}"
    );
    assert_eq!(asked["permissions"]["contents"], "write", "{asked}");
    // The daemon runs podman with no INVOCATION_ID of systemd, also not
    // the one of its scope, so conmon is in a scope of its own
    // (01M78TQ48B5JQXGRSDBGWMZDS7).
    assert_eq!(machine.read("run.invocation"), "");
    // 01M5RG2AS2CYJPWGKTV7N2HNYP: the daemon runs in a unit, so it starts
    // podman in a scope of its own. Else pasta, the network of the
    // container, stays in the cgroup of the unit.
    assert_eq!(
        machine.read("systemd-run.log").lines().next().unwrap(),
        format!(
            "systemd-run --user --scope --slice riff.slice --collect --quiet -- \
             env -u INVOCATION_ID nice -n 19 podman {}",
            args.join(" ")
        )
    );
    // The socket folder of the session goes at its end.
    assert!(!machine.socket_dir(&name).exists());

    // The start text: one stream-json line, then stdin closes after the
    // result.
    let start: Value = serde_json::from_str(machine.read("run.stdin").trim()).unwrap();
    assert_eq!(start["type"], "user");
    let start = start["message"]["content"][0]["text"].as_str().unwrap();
    // The body form ends with the trailers of the session and of its
    // person on GitHub (01M6WZ2CB56PNSYKEX4E0ZJV3Y).
    let frame = format!(
        "Closes #12\n\nSUMMARY\n\nIssue: #12\nMilestone: Wave 27\nRiff-Session: {session}\n\
         Co-authored-by: Mike Sandman <7+mike@users.noreply.github.com>\n"
    );
    for part in [
        "Do the work item issue-12",
        "git push -u origin worktree-issue-12",
        &format!("Riff-Session: {session}"),
        &frame,
        "gh pr merge --auto --squash NUMBER",
    ] {
        assert!(start.contains(part), "{part}\nnot in\n{start}");
    }
    assert!(machine.bin.path().join("run.closed").exists());

    // The terminal shows the events, with no secret.
    for part in [
        "You hold issue-12 in como-technologies/riff.",
        "start: model claude-opus-5-5, permission mode auto",
        "I read the issue.",
        "> Bash: gh issue view 12 --comments",
        &tool_failed(),
        OSC_FAILED,
        "vcs_state_changed: action push, branch worktree-issue-12",
        "end: success, 3 turns, 5 s, 0.25 USD",
        "The pull request #40: https://github.com/como-technologies/riff/pull/40",
        &format!("  clone: {c}, in the container"),
    ] {
        assert!(stdout.contains(part), "{part}\nnot in\n{stdout}");
    }
    assert!(
        stderr.contains("a line on stderr with [secret]"),
        "{stderr}"
    );
    let log = std::fs::read_to_string(folder.join("events.jsonl")).unwrap();
    assert_eq!(log.lines().count(), 5, "{log}");
    let daemon = machine.read("daemon.out");
    for secret in NEVER_SHOWN {
        for (name, shown) in [
            ("stdout", &stdout),
            ("stderr", &stderr),
            ("events", &log),
            ("the daemon", &daemon),
        ] {
            assert!(!shown.contains(secret), "{name} has a secret:\n{shown}");
        }
    }

    // The clone: the host makes none, and no folder of the host is at its
    // path (#2139). The relay clones in the container from its plan.
    assert!(!clone.exists(), "the host made a clone");
    assert!(!machine.env.riff_home().join("new-clones").exists());
    // The first-run answers of claude, so a takeover asks no question
    // (01M51JACH6TQP318ZFG6NQ9GRM).
    let answers: Value =
        serde_json::from_str(&std::fs::read_to_string(folder.join("claude/.claude.json")).unwrap())
            .unwrap();
    assert_eq!(answers["hasCompletedOnboarding"], true);
    assert_eq!(answers["theme"], "dark");
    assert_eq!(answers["projects"][&c]["hasTrustDialogAccepted"], true);
    // claude adds no attribution line, so the trailers end the PR body
    // (01M4ZD48DHAKJ1EHX6QHYAQ7ZM).
    let settings: Value = serde_json::from_str(
        &std::fs::read_to_string(folder.join("claude/settings.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(settings["includeCoAuthoredBy"], false);
    // The classic renderer of claude: no mouse reports in the terminal of
    // a takeover (01M6XVBRT2T838TX53SSXR6HRH).
    assert_eq!(settings["tui"], "default");
    // The rules of the session place for a worker, so the auto mode check
    // does not refuse a step of the start text
    // (01M5084K4YQCZF20XA0P2485SG).
    let worker = riff::permissions::session_rules(riff::permissions::Role::Worker);
    assert_eq!(
        settings["permissions"]["allow"],
        serde_json::json!(worker.allow)
    );
    // A worker adds to an issue with a comment, and does not change its
    // body or its title (01M6FZXZ9267YKMH97E6A2Y2EP).
    assert_eq!(
        settings["permissions"]["deny"],
        serde_json::json!(worker.deny)
    );
    let allow = settings["permissions"]["allow"].as_array().unwrap();
    let deny = settings["permissions"]["deny"].as_array().unwrap();
    assert!(
        allow.contains(&"Bash(gh issue comment *)".into()),
        "{allow:?}"
    );
    assert!(
        !allow.contains(&"Bash(gh issue edit *)".into()),
        "{allow:?}"
    );
    for step in [
        "gh issue edit 12 --body-file /tmp/body.md",
        "gh issue edit 12 --title New",
        "gh issue edit 12 -b text",
        "gh issue edit 12 -F /tmp/body.md",
    ] {
        assert!(
            deny.iter()
                .any(|r| riff::permissions::matches(r.as_str().unwrap(), step)),
            "{step}\nis not denied by\n{deny:?}"
        );
    }
    // No dialog of auto mode, and the places of riff work, with the
    // riff server of the session (01M516HEX3GVTN9K2QS12A4PG3).
    assert_eq!(settings["skillOverrides"]["auto-mode-setup"], "off");
    let environment = settings["autoMode"]["environment"].as_array().unwrap();
    assert_eq!(environment[0], "$defaults");
    assert!(
        environment.iter().any(|e| e
            .as_str()
            .unwrap()
            .starts_with("Key internal services: the riff server at http")),
        "{environment:?}"
    );
    // The package sources come from `sources` in the merged riff.toml
    // (01M5SMPA9WN40DMQFNE3V1H4SK): pypi.org, and no crates.io.
    let sources: Vec<&str> = environment
        .iter()
        .map(|e| e.as_str().unwrap())
        .filter(|e| e.starts_with("Trusted internal domains: ") && !e.contains("ghcr.io"))
        .collect();
    assert_eq!(sources.len(), 1, "{environment:?}");
    assert!(
        sources[0].starts_with("Trusted internal domains: pypi.org."),
        "{sources:?}"
    );

    // The lead got the verify request, and the item is free again.
    let thread = machine.ok(Some("lead1"), &["read", "--all"]).await;
    assert!(
        thread.contains(&format!(
            "verify request: issue-12, PR #40, branch worktree-issue-12, commit 1a2b3c4, from \
             riff run {short}."
        )),
        "{thread}"
    );
    machine.ok(Some("lead1"), &["claim", "issue-12"]).await;
}

/// 01M6QCDHZ5KNMFXQB9X3ZYRF3N (#1595): an image that has its own `gh` at
/// `/usr/local/bin/gh` keeps it. The daemon asks the image once, binds the
/// relay but no wrapper there, and `riff daemon status` names the image.
/// An image with no such file gets the wrapper.
#[tokio::test]
async fn riff_run_binds_no_gh_wrapper_over_the_gh_of_an_image_that_has_it_there() {
    let machine = Machine::new().await;
    machine.lead().await;
    let riff = machine.env.riff_path().display().to_string();
    let wrapper = format!("{riff}:/usr/local/bin/gh:ro");
    let note = "riff counts no gh call of a session of these images";

    // An image with no gh at the path: the wrapper is there.
    let out = machine
        .run(None, &["run", "issue-12", "--image", IMAGE])
        .await;
    assert!(out.status.success(), "{}", text(&out.stderr));
    let args = machine.read("run.args");
    assert!(args.contains(&wrapper), "{args}");
    let status = machine.ok(None, &["daemon", "status"]).await;
    assert!(!status.contains(note), "{status}");

    // Another image has the file: the session keeps it.
    std::fs::write(machine.bin.path().join("own-gh"), "").unwrap();
    let own = "localhost/riff-own-gh:test";
    let out = machine
        .run(None, &["run", "issue-12", "--image", own])
        .await;
    assert!(out.status.success(), "{}", text(&out.stderr));
    let args = machine.read("run.args");
    assert!(
        args.contains(&format!("{riff}:/opt/riff/riff:ro")),
        "{args}"
    );
    assert!(!args.contains("/usr/local/bin/gh"), "{args}");
    let status = machine.ok(None, &["daemon", "status"]).await;
    assert!(
        status.contains(&format!(
            "{note}, as they have their own gh at /usr/local/bin/gh: {own}.\n"
        )),
        "{status}"
    );
}

/// A lead holds the verify of the item while the session works. When
/// `claude` ends, `riff run` sends no verify request, and shows the hold
/// (01M5157TYDEHZHDXSC1AHCRDRN). It still releases the item, and ends
/// with 0.
#[tokio::test]
async fn riff_run_sends_no_verify_request_when_a_lead_holds_the_verify() {
    let machine = Machine::new().await;
    machine.lead().await;
    let hold = machine.bin.path().join("hold");
    std::fs::write(&hold, "").unwrap();
    let child = machine
        .command(None, &["run", "issue-12", "--image", IMAGE])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    wait_for(&machine.bin.path().join("run.stdin"), "user").await;
    machine
        .ok(
            Some("lead1"),
            &["plan", "hold", "verify-issue-12", "a scratch item"],
        )
        .await;
    std::fs::remove_file(&hold).unwrap();

    let out = output_of(child).await;
    let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
    assert!(out.status.success(), "{stdout}\n{stderr}");
    assert!(stdout.contains("The pull request #40"), "{stdout}");
    assert!(
        stdout.contains(
            "riff run sends no verify request for issue-12: verify-issue-12 is held by the lead \
             (the session mike/lead1) since "
        ),
        "{stdout}"
    );
    assert!(stdout.contains(": a scratch item\n"), "{stdout}");
    let thread = machine.ok(Some("lead1"), &["read", "--all"]).await;
    assert!(!thread.contains("verify request: issue-12"), "{thread}");
    machine.ok(Some("lead1"), &["claim", "issue-12"]).await;
}

/// `riff daemon cache` and `riff daemon status` show the size of the
/// volume now (01M5781930TF6XBX7ME7RAMX2X). riff keeps no size: the size
/// is a variable of the `riff.toml` of the repository, and the command
/// takes no size (01M5SMW28KT5D5HPRH7KAZ8TVC). A clear while the session
/// runs empties the volume, keeps its folder, and the session goes on to
/// its end (01M5781A4PRTTYRHH5GJ1GHN7G).
#[tokio::test]
async fn riff_daemon_cache_shows_the_volume_and_a_clear_empties_it_while_a_session_runs() {
    let machine = Machine::new().await;
    machine.lead().await;
    let shown = machine.ok(None, &["daemon", "cache"]).await;
    assert!(
        shown.contains("The compile cache of the container sessions: no volume riff-sccache yet."),
        "{shown}"
    );
    assert!(!shown.contains("at most"), "{shown}");
    let size = machine.run(None, &["daemon", "cache", "20G"]).await;
    assert!(!size.status.success(), "{size:?}");
    assert!(
        !machine
            .env
            .riff_home()
            .join("daemon")
            .join("cache.json")
            .exists()
    );
    let volume = machine.bin.path().join("volume");
    std::fs::create_dir_all(volume.join("a/b")).unwrap();
    std::fs::write(volume.join("a/b/f"), vec![1u8; 3 << 20]).unwrap();
    std::fs::write(volume.join("g"), b"o").unwrap();

    let hold = machine.bin.path().join("hold");
    std::fs::write(&hold, "").unwrap();
    let child = machine
        .command(None, &["run", "issue-12", "--image", IMAGE])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    wait_for(&machine.bin.path().join("run.stdin"), "user").await;
    let args = machine.read("run.args");
    // The size is the variable of the riff.toml of the repository.
    assert!(args.contains("\nSCCACHE_CACHE_SIZE=40G\n"), "{args}");

    let status = machine.ok(None, &["daemon", "status"]).await;
    assert!(
        status.contains(
            "The compile cache of the container sessions: 3MB now, in the volume riff-sccache.\n\
             Empty it with: riff daemon cache --clear"
        ),
        "{status}"
    );
    let cleared = machine.ok(None, &["daemon", "cache", "--clear"]).await;
    assert!(
        cleared.contains("riff deleted each file of the compile cache of the container sessions."),
        "{cleared}"
    );
    assert!(cleared.contains(": 0MB now, in the volume"), "{cleared}");
    assert!(volume.is_dir());
    assert_eq!(std::fs::read_dir(&volume).unwrap().count(), 0);

    std::fs::remove_file(&hold).unwrap();
    let out = output_of(child).await;
    assert!(
        out.status.success(),
        "{}\n{}",
        text(&out.stdout),
        text(&out.stderr)
    );
}

/// The issue has the label `no-verify`, as the scratch item of the
/// real-session test has. `riff run` sends no verify request
/// (01M5157V0P92EBHF4M7N9K0RGR), also with no hold: a worker that runs
/// the test cannot hold the verify.
#[tokio::test]
async fn riff_run_sends_no_verify_request_for_an_issue_with_the_label_no_verify() {
    let machine = Machine::new().await;
    machine.lead().await;
    std::fs::write(machine.bin.path().join("no-verify"), "").unwrap();

    let out = machine
        .run(None, &["run", "issue-12", "--image", IMAGE])
        .await;
    let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
    assert!(out.status.success(), "{stdout}\n{stderr}");
    assert!(stdout.contains("The pull request #40"), "{stdout}");
    assert!(
        stdout.contains(&riff::text::run_no_verify(
            "issue-12",
            &riff::text::no_verify_label(12)
        )),
        "{stdout}"
    );
    let log = machine.read("gh.log");
    assert!(
        log.contains("gh issue view 12 --json number,labels"),
        "{log}"
    );
    let thread = machine.ok(Some("lead1"), &["read", "--all"]).await;
    assert!(!thread.contains("verify request: issue-12"), "{thread}");
    machine.ok(Some("lead1"), &["claim", "issue-12"]).await;
}

/// 01M6Z87JY83V3KR72E2AG8V8KG: `riff run ITEM --no-github` runs a session
/// that needs no GitHub. The daemon asks riff-server for no token, and
/// the container gets no `GH_TOKEN` and no `hosts.yml`. The start text
/// holds the body of the issue, and tells the session to push nothing.
/// With no pull request, `riff run` names the command that pushes the
/// branch, and exits with 0.
#[tokio::test]
async fn riff_run_with_no_github_asks_for_no_token_and_names_the_push() {
    let machine = Machine::new().await;
    machine.lead().await;
    std::fs::write(machine.bin.path().join("no-pr"), "").unwrap();

    let out = machine
        .run(None, &["run", "issue-12", "--image", IMAGE, "--no-github"])
        .await;
    let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
    assert!(out.status.success(), "{stdout}\n{stderr}");
    // The fake container runs no clone, so the relay wrote no bundle: the
    // session made no commit that origin does not have.
    let push = riff::text::run_pushed_nothing(None, "worktree-issue-12");
    assert!(stdout.contains(&push), "{stdout}");
    // The relay writes the bundle in `out/` of the folder of the session:
    // a folder with write, and no git tree.
    let out_dir = machine.folder("issue-12").join("out");
    let o = out_dir.display();
    assert!(
        machine
            .read("run.args")
            .lines()
            .any(|a| a == format!("{o}:{o}")),
        "{}",
        machine.read("run.args")
    );
    assert!(out_dir.is_dir());
    assert!(
        machine
            ._signed
            .as_ref()
            .unwrap()
            .github
            .seen()
            .tokens
            .is_empty()
    );
    let args = machine.read("run.args");
    assert!(!args.lines().any(|a| a == "GH_TOKEN"), "{args}");
    let gh = machine.folder("issue-12").join("gh");
    assert!(
        args.lines()
            .any(|a| a == format!("GH_CONFIG_DIR={}", gh.display())),
        "{args}"
    );
    assert!(!gh.join("hosts.yml").exists());
    assert_eq!(machine.read("run.token"), "");
    let start: Value = serde_json::from_str(machine.read("run.stdin").trim()).unwrap();
    let start = start["message"]["content"][0]["text"].as_str().unwrap();
    for part in [
        "You have no GitHub",
        "Do not push, and open no pull request",
        "The issue #12, as riff read it on the host:\n\nAdd a line.\n\nDone when: x.",
    ] {
        assert!(start.contains(part), "{part}\nnot in\n{start}");
    }
    assert!(!start.contains("gh pr create"), "{start}");
    machine.ok(Some("lead1"), &["claim", "issue-12"]).await;
}

/// 01M7EY3P0Q8TQF5QRTRDWCYCTQ, 01M7EY3WHQQP9330CZ736HK0FJ: the work
/// session of `riff run --no-github` runs `riff relay` with the plan of
/// its clone, as in its container: with `RIFF_SOCKET`, in the folder of
/// the sessions, where the guard refuses the git of the host. With no
/// token, the relay clones from the main clone only, with `origin` on
/// GitHub, and the session commits. The relay writes the bundle, `riff
/// run` copies it with its checks into the folder of the session and
/// names the copy, and the main clone fetches the branch from the copy.
#[tokio::test]
async fn a_session_with_no_github_clones_in_its_container_and_riff_run_takes_its_bundle() {
    let machine = Machine::new().await;
    machine.lead().await;
    for file in ["no-pr", "clone", "commit"] {
        std::fs::write(machine.bin.path().join(file), "").unwrap();
    }

    let out = machine
        .run(None, &["run", "issue-12", "--image", IMAGE, "--no-github"])
        .await;
    let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
    assert!(out.status.success(), "{stdout}\n{stderr}");
    let folder = machine.folder("issue-12");
    let copy = folder.join("worktree-issue-12.bundle");
    let push = riff::text::run_pushed_nothing(Some(&copy), "worktree-issue-12");
    assert!(stdout.contains(&push), "{stdout}");
    let clone = folder.join("clone");
    // The relay of a work session keeps the plan from `claude`.
    assert_eq!(machine.read("claude.clone"), "");
    assert!(!machine.read("claude.args").is_empty());
    assert_eq!(
        git(&clone, &["remote", "get-url", "origin"]),
        format!("https://github.com/{REPO}.git")
    );
    assert_eq!(
        git(&clone, &["branch", "--show-current"]),
        "worktree-issue-12"
    );
    let at = copy.to_string_lossy();
    git(&machine.main, &["fetch", "-q", &at, "worktree-issue-12"]);
    assert_eq!(
        git(&machine.main, &["log", "-1", "--format=%s", "FETCH_HEAD"]),
        "WIP: work"
    );
    // On the host, with no `RIFF_SOCKET`, the guard refuses git in the
    // folder of the sessions: only a container clones there.
    let plan = riff::session_clone::Plan {
        path: folder.with_file_name("issue-13-2b3c4d5e").join("clone"),
        origin: riff::session_clone::Origin::github(REPO).unwrap(),
        main: machine.main.join(".git"),
        refs: riff::run::refs_in(&folder),
        base: "main".parse().unwrap(),
        checkout: riff::session_clone::Checkout::Default,
    };
    let refused = machine
        .env
        .riff()
        .args(["relay", "--terminal", "--", "true"])
        .env_remove("RIFF_SOCKET")
        .env(riff::session_clone::VAR, plan.to_var().unwrap())
        .output()
        .unwrap();
    assert!(!refused.status.success(), "{refused:?}");
    assert!(
        text(&refused.stderr).contains("riff runs no git on the host"),
        "{}",
        text(&refused.stderr)
    );
}

/// 01M7FDN99KZE54CX17DDEP787V, 01M7FDN9C91TDYPQSFBRHVHRAC: an earlier
/// session pushed the branch of the item from another clone, and opened
/// its pull request. The main clone does not have the branch. `riff run
/// --no-github` fetches it into the main clone before the start, so the
/// clone of the session, which fetches nothing, goes on from it. At the
/// end, `riff run` takes the bundle also with the open pull request, and
/// names the copy. It sends the verify request, as for each session.
#[tokio::test]
async fn a_session_with_no_github_goes_on_from_the_branch_of_origin_and_gives_its_bundle() {
    let machine = Machine::new().await;
    machine.lead().await;
    for file in ["clone", "commit"] {
        std::fs::write(machine.bin.path().join(file), "").unwrap();
    }
    // The main clone fetches only `main`, as a clone of one branch does:
    // only the fetch of `riff run` gets the branch of the item.
    let only_main = "+refs/heads/main:refs/remotes/origin/main";
    git(&machine.main, &["config", "remote.origin.fetch", only_main]);
    let url = git(&machine.main, &["remote", "get-url", "origin"]);
    let other = machine.env.path().join("other");
    git(
        machine.env.path(),
        &["clone", "-q", &url, other.to_str().unwrap()],
    );
    git(&other, &["switch", "-q", "-c", "worktree-issue-12"]);
    std::fs::write(other.join("work.md"), "earlier\n").unwrap();
    git(&other, &["add", "work.md"]);
    git(&other, &["commit", "-q", "-m", "WIP: earlier"]);
    git(&other, &["push", "-q", "origin", "worktree-issue-12"]);
    let remotes = git(&machine.main, &["branch", "-r"]);
    assert!(!remotes.contains("worktree-issue-12"), "{remotes}");

    let out = machine
        .run(None, &["run", "issue-12", "--image", IMAGE, "--no-github"])
        .await;
    let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
    assert!(out.status.success(), "{stdout}\n{stderr}");
    let folder = machine.folder("issue-12");
    let clone = folder.join("clone");
    assert_eq!(
        git(&clone, &["log", "-2", "--format=%s"]),
        "WIP: work\nWIP: earlier"
    );
    assert!(
        machine
            .read("run.stdin")
            .contains("work of an earlier session")
    );
    let copy = folder.join("worktree-issue-12.bundle");
    let push = riff::text::run_pushed_nothing(Some(&copy), "worktree-issue-12");
    assert!(stdout.contains(&push), "{stdout}");
    assert!(stdout.contains("The pull request #40"), "{stdout}");
    let thread = machine.ok(Some("lead1"), &["read", "--all"]).await;
    assert!(
        thread.contains("verify request: issue-12, PR #40"),
        "{thread}"
    );
}

/// #2139, 01M7G824SYKB3BN2MN9A9JKAG0, 01M7GE3KYR7JZHDV5S7PKAZX57: a
/// clone that fails in the container of a work session starts no
/// `claude`, and `riff run` ends with 1. The relay gives its key, then
/// its note to the daemon on the socket of the session: `riff run` shows
/// the note once, as a line of the daemon, and the daemon writes it to
/// its log. The relay has no terminal, so it does not print the note on
/// its stderr, and the note is no event.
#[tokio::test]
async fn a_work_session_whose_clone_fails_starts_no_claude() {
    let machine = Machine::new().await;
    machine.lead().await;
    for file in ["no-pr", "clone", "clone-fails"] {
        std::fs::write(machine.bin.path().join(file), "").unwrap();
    }
    let out = machine
        .run(None, &["run", "issue-12", "--image", IMAGE, "--no-github"])
        .await;
    let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
    assert!(!out.status.success(), "{stdout}\n{stderr}");
    assert_eq!(machine.read("claude.args"), "", "claude started");
    let fault = "has files and no clone";
    let note = stdout
        .lines()
        .find(|line| line.contains(fault))
        .unwrap_or_else(|| panic!("no note in\n{stdout}\n{stderr}"));
    let failed = riff::text::relay_clone_failed("");
    assert!(note.starts_with(failed.trim_end()), "{note}");
    assert_eq!(stdout.matches(fault).count(), 1, "{stdout}");
    assert!(!stderr.contains(fault), "{stderr}");
    let events = std::fs::read_to_string(machine.folder("issue-12").join("events.jsonl"))
        .unwrap_or_default();
    assert!(!events.contains(fault), "{events}");
    let args = machine.read("run.args");
    let args: Vec<&str> = args.lines().collect();
    let name = args[args.iter().position(|a| *a == "--name").unwrap() + 1];
    let log = machine.read("daemon.out");
    let line = riff::text::daemon_relay_note(name, note);
    assert_eq!(log.matches(&line).count(), 1, "{log}");
}

/// 01M7FDN9C91TDYPQSFBRHVHRAC, 01M7FMJJDJN9Q5ZPA7ECTGK1MD: the relay of a
/// session with no GitHub writes its bundle, and `claude` ends with 0.
/// The bundle needs a commit that the main clone does not have, so `git
/// bundle unbundle` refuses its copy. `riff run` says why, names no
/// copy, and ends with 1.
#[tokio::test]
async fn riff_run_refuses_a_bundle_that_does_not_unbundle_and_ends_with_1() {
    let machine = Machine::new().await;
    machine.lead().await;
    for file in ["no-pr", "clone", "new-base", "commit"] {
        std::fs::write(machine.bin.path().join(file), "").unwrap();
    }

    let out = machine
        .run(None, &["run", "issue-12", "--image", IMAGE, "--no-github"])
        .await;
    let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
    assert_eq!(out.status.code(), Some(1), "{stdout}\n{stderr}");
    let folder = machine.folder("issue-12");
    let bundle = folder.join("out/worktree-issue-12.bundle");
    assert!(bundle.is_file(), "the relay wrote no bundle");
    let refused = riff::text::run_bundle_refused(&bundle, "git bundle unbundle");
    let (start, _) = refused.split_at(refused.find(": git bundle unbundle").unwrap());
    assert!(stdout.contains(start), "{stdout}");
    assert!(stdout.contains("prerequisite"), "{stdout}");
    assert!(!folder.join("worktree-issue-12.bundle").exists());
    let none = riff::text::run_pushed_nothing(None, "worktree-issue-12");
    assert!(!stdout.contains(&none), "{stdout}");
}

/// 01M7FDN99KZE54CX17DDEP787V: the fetch of the branch of the item into
/// the main clone before a session of `riff run --no-github` fails:
/// `origin` has the branch, and the main clone has the lock file of
/// `origin/worktree-issue-12`, as when another git writes the ref, so git
/// cannot write it. `riff run` starts no container, the error names the
/// fetch, and the item is free again. The default branch came once, in
/// the step of the image (01M7G81XGBPP23H9T7V0WX87QZ).
#[tokio::test]
async fn a_fetch_for_no_github_that_fails_starts_no_container() {
    let machine = Machine::new().await;
    machine.lead().await;
    let main = &machine.main;
    let url = git(main, &["remote", "get-url", "origin"]);
    git(
        main,
        &["commit", "-q", "--allow-empty", "-m", "WIP: earlier"],
    );
    git(main, &["push", "-q", &url, "HEAD:worktree-issue-12"]);
    let lock = main.join(".git/refs/remotes/origin/worktree-issue-12.lock");
    std::fs::create_dir_all(lock.parent().unwrap()).unwrap();
    std::fs::write(&lock, "").unwrap();

    let out = machine
        .run(None, &["run", "issue-12", "--image", IMAGE, "--no-github"])
        .await;
    let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
    assert!(!out.status.success(), "{stdout}\n{stderr}");
    assert!(stderr.contains("fetch"), "{stderr}");
    assert!(stderr.contains("worktree-issue-12.lock"), "{stderr}");
    assert!(!stdout.contains("riff cannot fetch"), "{stdout}");
    assert!(!machine.bin.path().join("run.args").exists());
    machine.ok(Some("lead1"), &["claim", "issue-12"]).await;
}

/// 01M6QCDH3VXFFEFEWJT1H2HQT0 (#1597): the calls of `gh` of `riff run` are
/// in the tally of the daemon as the caller `run`: the milestone of the
/// issue before the claim, and the pull request after the session. No call
/// is left with the name `other`.
#[tokio::test]
async fn riff_run_adds_its_calls_of_gh_to_the_tally_of_the_daemon() {
    let machine = Machine::new().await;
    machine.lead().await;

    let out = machine
        .run(None, &["run", "issue-12", "--image", IMAGE])
        .await;
    assert!(out.status.success(), "{}", text(&out.stderr));

    let folder = machine.env.riff_home().join("daemon");
    let calls = riff::ghcalls::Tally::in_folder(&folder).read(riff::daemon::now_ms());
    let kinds: Vec<_> = calls
        .iter()
        .filter(|c| c.caller == "run")
        .map(|c| (c.kind.as_str(), c.points))
        .collect();
    assert!(kinds.contains(&("issue view", 1)), "{calls:?}");
    assert!(kinds.contains(&("pr view", 1)), "{calls:?}");
    assert!(calls.iter().all(|c| c.caller != "other"), "{calls:?}");
}

#[tokio::test]
async fn riff_run_goes_on_from_the_branch_of_an_earlier_session() {
    let machine = Machine::new().await;
    machine.lead().await;
    // An earlier session pushed the branch of the item.
    git(&machine.main, &["switch", "-q", "-c", "worktree-issue-12"]);
    std::fs::write(machine.main.join("work.md"), "earlier\n").unwrap();
    git(&machine.main, &["add", "work.md"]);
    git(&machine.main, &["commit", "-q", "-m", "WIP: earlier"]);
    git(
        &machine.main,
        &["push", "-q", "origin", "worktree-issue-12"],
    );
    git(&machine.main, &["switch", "-q", "main"]);

    let out = machine
        .run(None, &["run", "issue-12", "--image", IMAGE])
        .await;
    assert!(out.status.success(), "{}", text(&out.stderr));
    // The host makes no clone: the relay clones the branch of origin in
    // the container (#2139), and the start text says to go on from it.
    assert!(!machine.folder("issue-12").join("clone").exists());
    let args: Vec<String> = machine.read("run.args").lines().map(String::from).collect();
    let plan = lead_plan(&args);
    let branch = riff::session_clone::Checkout::Branch {
        name: "worktree-issue-12".parse().unwrap(),
        earlier: true,
        no_github: false,
    };
    assert_eq!(plan.checkout, branch);
    assert!(
        machine
            .read("run.stdin")
            .contains("work of an earlier session")
    );
}

/// 01M51STPHXSSZMHF9T7Z85097R, 01M51STPMEM62Z8B26YM2CH6QH,
/// 01M51SVXQK037E20R7WAY66532: the main clone pins another image in its
/// working tree, and origin has the merged pin. `riff host join`, the
/// image step of `riff update --check` and `riff run` each use the merged
/// pin, and say in one line that the local pin
/// differs. Only the image of this folder in `riff update --check` reads
/// the working tree. A tag in the working tree stops nothing.
#[tokio::test]
async fn only_the_merged_pin_counts_and_a_local_pin_gives_one_line() {
    let mut machine = Machine::new().await;
    let local = format!(
        "ghcr.io/como-technologies/riff-session@sha256:{}",
        "f".repeat(64)
    );
    let config = machine.main.join("riff.toml");
    std::fs::write(&config, format!("[session]\nimage = \"{local}\"\n")).unwrap();
    let differs = riff::text::image_local_differs(&config, &local, PINNED, "origin/main");
    let says = |out: &str, line: &str| {
        assert!(out.lines().any(|l| l == line), "{line}\nnot in\n{out}");
        assert_eq!(out.matches(line).count(), 1, "{out}");
    };

    // riff host join: the riff is paused, so the wave starts nothing.
    let out = machine.ok(None, &["host", "join"]).await;
    says(&out, &differs);

    // The update step of the wave: the merged pin. Only the image of this
    // folder is the pin of the working tree.
    std::fs::write(machine.bin.path().join("no-image"), "").unwrap();
    let out = machine.run(None, &["update", "--check"]).await;
    let stdout = text(&out.stdout);
    says(&stdout, &format!("como-technologies/riff: {differs}"));
    for line in [
        format!(
            "not in step  the session image of como-technologies/riff: podman does not have \
             {PINNED}. Fix: podman pull {PINNED}"
        ),
        format!(
            "not in step  the session image of this folder: podman does not have {local}. Fix: \
             podman pull {local}"
        ),
    ] {
        says(&stdout, &line);
    }
    // The update step at the start of the daemon: the same line in its
    // log.
    machine.stop_daemon().await;
    machine.start_daemon().await;
    wait_for(
        &machine.bin.path().join("daemon.out"),
        &format!("como-technologies/riff: {differs}"),
    )
    .await;
    machine.ok(None, &["host", "leave"]).await;

    // riff run pulls and runs the merged pin.
    machine.lead().await;
    let out = machine.run(None, &["run", "issue-12"]).await;
    let stdout = text(&out.stdout);
    assert!(out.status.success(), "{stdout}\n{}", text(&out.stderr));
    says(&stdout, &differs);
    assert_eq!(
        machine.read("podman.log"),
        format!("podman pull {PINNED}\n")
    );
    let args = machine.read("run.args");
    assert!(args.lines().any(|a| a == PINNED), "{args}");
    assert!(!args.contains(&local), "{args}");

    // A tag in the working tree: riff says why, and pulls the merged pin.
    std::fs::write(&config, format!("[session]\nimage = \"{IMAGE}\"\n")).unwrap();
    std::fs::write(machine.bin.path().join("no-image"), "").unwrap();
    let out = machine.ok(None, &["host", "join"]).await;
    let line = out
        .lines()
        .find(|l| l.contains("names a tag"))
        .unwrap_or_else(|| panic!("no line of the tag in\n{out}"));
    assert!(
        line.ends_with(&format!(
            "riff uses the merged pin {PINNED} of origin/main."
        )),
        "{line}"
    );
    assert!(out.contains(&riff::text::run_pulling(PINNED)), "{out}");
    let log = machine.read("podman.log");
    assert!(!log.contains(IMAGE), "{log}");
    machine.ok(None, &["host", "leave"]).await;
}

#[tokio::test]
async fn a_failed_check_takes_no_claim_and_starts_no_container() {
    let machine = Machine::new().await;
    machine.lead().await;

    // podman does not have the image, and cannot pull it.
    let (no_image, no_pull) = (
        machine.bin.path().join("no-image"),
        machine.bin.path().join("no-pull"),
    );
    std::fs::write(&no_image, "").unwrap();
    std::fs::write(&no_pull, "").unwrap();
    let out = machine
        .run(None, &["run", "issue-12", "--image", IMAGE])
        .await;
    assert!(!out.status.success());
    assert!(
        text(&out.stderr).contains(&format!(
            "The image {IMAGE} is not on this machine, and podman cannot pull it."
        )),
        "{}",
        text(&out.stderr)
    );
    assert_eq!(machine.read("podman.log"), format!("podman pull {IMAGE}\n"));
    std::fs::remove_file(&no_image).unwrap();
    std::fs::remove_file(&no_pull).unwrap();

    Machine::sign_in(&machine.env.home(), 30);
    let out = machine
        .run(None, &["run", "issue-12", "--image", IMAGE])
        .await;
    assert!(!out.status.success());
    assert!(
        text(&out.stderr).contains("riff run needs 60 minutes or more"),
        "{}",
        text(&out.stderr)
    );

    let out = machine.run(None, &["run", "verify-issue-12"]).await;
    assert!(!out.status.success());
    assert!(text(&out.stderr).contains("riff run takes an issue"));

    assert!(machine.read("run.args").is_empty());
    assert!(!machine.env.riff_home().join("sessions").exists());
    machine.ok(Some("lead1"), &["claim", "issue-12"]).await;
}

/// 01M778VSP6Z29FCPGX5S76ME1T: when systemd does not give the slice of
/// riff its weight, no container starts, and the error names the
/// command.
#[tokio::test]
async fn riff_run_starts_no_container_when_the_slice_of_riff_gets_no_weight() {
    let machine = Machine::new().await;
    machine.lead().await;
    std::fs::write(machine.bin.path().join("no-slice"), "").unwrap();
    let out = machine
        .run(None, &["run", "issue-12", "--image", IMAGE])
        .await;
    let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
    assert!(!out.status.success(), "{stdout}\n{stderr}");
    assert!(
        stderr.contains(
            "systemctl --user set-property --runtime riff.slice CPUWeight=1: Failed to set unit \
             properties on riff.slice: Access denied"
        ),
        "{stdout}\n{stderr}"
    );
    assert!(machine.read("run.args").is_empty());
}

#[tokio::test]
async fn riff_run_starts_no_container_for_an_item_that_another_session_holds() {
    let machine = Machine::new().await;
    machine.lead().await;
    machine.ok(Some("other"), &["claim", "issue-12"]).await;

    let out = machine
        .run(None, &["run", "issue-12", "--image", IMAGE])
        .await;
    assert_eq!(out.status.code(), Some(1), "{}", text(&out.stderr));
    assert!(machine.read("run.args").is_empty());
}

/// Starts `riff run issue-12` with a `claude` that starts and never ends
/// its turn. Gives the `riff run`, the name of the container and the
/// session ID, when the container has the start text.
async fn hanging_run(machine: &Machine) -> (std::process::Child, String, String) {
    std::fs::write(
        machine.bin.path().join("events"),
        r#"{"type":"system","subtype":"init","model":"m","permissionMode":"auto"}"#.to_owned()
            + "\n",
    )
    .unwrap();
    let mut cmd = machine.command(None, &["run", "issue-12", "--image", IMAGE]);
    let child = cmd
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    wait_for(&machine.bin.path().join("run.stdin"), "user").await;
    let args = machine.read("run.args");
    let args: Vec<&str> = args.lines().collect();
    let session = args[args.iter().position(|a| *a == "--session-id").unwrap() + 1].to_owned();
    (child, format!("riff-issue-12-{}", &session[..8]), session)
}

/// Waits for the end of `child`, and gives its output.
async fn output_of(child: std::process::Child) -> Output {
    tokio::task::spawn_blocking(move || child.wait_with_output().unwrap())
        .await
        .unwrap()
}

#[tokio::test]
async fn a_stop_of_riff_run_stops_the_container_and_releases_the_item() {
    let machine = Machine::new().await;
    machine.lead().await;
    let (child, name, session) = hanging_run(&machine).await;

    // While the session runs: the daemon shows it, and its socket tells
    // which session asks.
    let status = machine.ok(None, &["daemon", "status"]).await;
    assert!(
        status.contains(&format!("  {name}  issue-12  session {session}  for ")),
        "{status}"
    );
    let who = who_is(&machine.socket_dir(&name));
    assert_eq!(who["say"], "session", "{who}");
    assert_eq!(who["session"], session.as_str());
    assert_eq!(who["item"], "issue-12");
    assert_eq!(who["name"], name.as_str());

    let pid = nix::unistd::Pid::from_raw(child.id() as i32);
    nix::sys::signal::kill(pid, nix::sys::signal::Signal::SIGTERM).unwrap();
    let out = output_of(child).await;
    assert_eq!(out.status.code(), Some(1), "{}", text(&out.stderr));
    assert_eq!(
        machine.read("podman.log").trim(),
        format!("podman stop {name}")
    );
    assert!(
        text(&out.stdout).contains(&format!("riff run stops the container {name}")),
        "{}",
        text(&out.stdout)
    );
    assert!(!machine.socket_dir(&name).exists());
    machine.ok(Some("lead1"), &["claim", "issue-12"]).await;
}

/// An event of `claude`: the background task `wait for just check`
/// runs.
const ONE_TASK: &str = r#"{"type":"system","subtype":"background_tasks_changed","tasks":[{"task_id":"b1","task_type":"local_bash","description":"wait for just check"}]}"#;

/// The result of the first turn of a fake `claude`.
const RESULT: &str = r#"{"type":"result","subtype":"success","is_error":false,"num_turns":1,"duration_ms":5000,"total_cost_usd":0.25}"#;

/// The name of the container of the session of the last `riff run`.
fn container(machine: &Machine) -> String {
    let args = machine.read("run.args");
    let args: Vec<&str> = args.lines().collect();
    let session = args[args.iter().position(|a| *a == "--session-id").unwrap() + 1];
    format!("riff-issue-12-{}", &session[..8])
}

#[tokio::test]
async fn a_session_that_waits_for_a_background_task_stops_at_the_quiet_limit() {
    let quiet = Duration::from_secs(1);
    let machine = Machine::with_quiet(Some(quiet)).await;
    machine.lead().await;
    // claude ends its turn, and a background task runs on. claude does
    // not end when its input closes, and gives no event.
    let init = r#"{"type":"system","subtype":"init","model":"m","permissionMode":"auto"}"#;
    std::fs::write(
        machine.bin.path().join("events"),
        [init, RESULT, ONE_TASK].join("\n") + "\n",
    )
    .unwrap();
    std::fs::write(machine.bin.path().join("linger"), "").unwrap();

    let out = machine
        .run(None, &["run", "issue-12", "--image", IMAGE])
        .await;
    let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
    // The daemon stopped the session: riff run exits with 1.
    assert_eq!(out.status.code(), Some(1), "{stdout}\n{stderr}");
    let name = container(&machine);
    let quiet_line = riff::text::daemon_quiet(&name, quiet);
    for part in [
        "end: success, 1 turns, 5 s, 0.25 USD",
        "wait: claude waits for 1 background task: wait for just check",
        &quiet_line,
        "The pull request #40",
    ] {
        assert!(stdout.contains(part), "{part}\nnot in\n{stdout}");
    }
    assert!(machine.read("daemon.out").contains(&quiet_line));
    assert_eq!(
        machine.read("podman.log").trim(),
        format!("podman stop {name}")
    );

    // riff run sent the verify request, and released the item.
    let thread = machine.ok(Some("lead1"), &["read", "--all"]).await;
    assert!(
        thread.contains("verify request: issue-12, PR #40, branch worktree-issue-12"),
        "{thread}"
    );
    machine.ok(Some("lead1"), &["claim", "issue-12"]).await;
}

#[tokio::test]
async fn a_new_turn_after_a_background_task_is_no_quiet_and_riff_run_shows_it() {
    let quiet = Duration::from_secs(3);
    let machine = Machine::with_quiet(Some(quiet)).await;
    machine.lead().await;
    // The first turn ends while a background task runs. The end of the
    // task starts a new turn of claude.
    let init = r#"{"type":"system","subtype":"init","model":"m","permissionMode":"auto"}"#;
    std::fs::write(
        machine.bin.path().join("events"),
        [init, ONE_TASK, RESULT].join("\n") + "\n",
    )
    .unwrap();
    let later = [
        r#"{"type":"system","subtype":"task_notification","task_id":"b1","status":"completed","summary":"wait for just check"}"#,
        r#"{"type":"system","subtype":"background_tasks_changed","tasks":[]}"#,
        init,
        r#"{"type":"assistant","message":{"content":[{"type":"text","text":"The check passed."}]}}"#,
        r#"{"type":"result","subtype":"success","is_error":false,"num_turns":2,"duration_ms":7000,"total_cost_usd":0.3}"#,
    ];
    std::fs::write(machine.bin.path().join("later"), later.join("\n") + "\n").unwrap();

    let child = machine
        .command(None, &["run", "issue-12", "--image", IMAGE])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    wait_for(&machine.bin.path().join("run.stdin"), "user").await;
    let log = machine.folder("issue-12").join("events.jsonl");
    wait_for(&log, "\"result\"").await;
    // The task ends within the quiet limit.
    tokio::time::sleep(quiet / 3).await;
    std::fs::write(machine.bin.path().join("later.go"), "").unwrap();

    let out = output_of(child).await;
    let stdout = text(&out.stdout);
    assert!(out.status.success(), "{stdout}\n{}", text(&out.stderr));
    for part in [
        "end: success, 1 turns, 5 s, 0.25 USD\nwait: claude waits for 1 background task: wait for just check\n",
        "wait: each background task ended",
        "The check passed.",
        "end: success, 2 turns, 7 s, 0.30 USD",
        "The pull request #40",
    ] {
        assert!(stdout.contains(part), "{part}\nnot in\n{stdout}");
    }
    // No stop.
    assert_eq!(machine.read("podman.log"), "");
    assert!(!machine.read("daemon.out").contains("gave no event"));
    machine.ok(Some("lead1"), &["claim", "issue-12"]).await;
}

#[tokio::test]
async fn a_restart_of_the_daemon_loses_no_event_and_riff_run_goes_on() {
    let mut machine = Machine::new().await;
    machine.lead().await;
    // claude prints its first event, then two events while the daemon is
    // away, then the rest when the test says so.
    let all = events();
    let lines: Vec<&str> = all.lines().collect();
    std::fs::write(
        machine.bin.path().join("later"),
        lines[1..3].join("\n") + "\n",
    )
    .unwrap();
    std::fs::write(
        machine.bin.path().join("last"),
        lines[3..].join("\n") + "\n",
    )
    .unwrap();
    let (child, name, _) = hanging_run(&machine).await;
    let log = machine.folder("issue-12").join("events.jsonl");
    wait_for(&log, "\"init\"").await;

    // systemd stops the unit of the daemon with a SIGTERM.
    let stopped = machine.stop_daemon().await;
    assert!(stopped.success(), "{stopped}");
    assert!(
        machine
            .read("daemon.out")
            .contains("It stopped no session: each container runs on."),
        "{}",
        machine.read("daemon.out")
    );
    // No podman stop. The podman run of the daemon passes no signal to
    // the container, and has no INVOCATION_ID: conmon is not in the
    // cgroup of the unit.
    assert_eq!(machine.read("podman.log"), "");
    assert!(
        machine
            .read("run.args")
            .lines()
            .any(|a| a == "--sig-proxy=false")
    );
    assert_eq!(machine.read("run.invocation"), "");

    // claude goes on while the daemon is away: the relay keeps its
    // events.
    std::fs::write(machine.bin.path().join("later.go"), "").unwrap();

    // A new daemon takes up the session. The relay sends it the kept
    // events, and riff run follows the session again.
    machine.start_daemon().await;
    // The daemon listens before it takes up the session: wait for the
    // line.
    let taken = format!("The riff daemon takes up the session in the container {name}");
    wait_for(&machine.bin.path().join("daemon.out"), &taken).await;
    wait_for(&log, "I read the issue.").await;
    // The take-up starts no podman: the one scope of the first daemon
    // holds the container (01M5RG2AS2CYJPWGKTV7N2HNYP).
    assert_eq!(machine.read("systemd-run.log").lines().count(), 1);

    // riff daemon events shows the session from its start.
    let shown = machine.bin.path().join("events.out");
    let view = machine
        .command(None, &["daemon", "events", &name])
        .stdout(std::fs::File::create(&shown).unwrap())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    wait_for(&shown, "> Bash: gh issue view 12 --comments").await;
    std::fs::write(machine.bin.path().join("last.go"), "").unwrap();

    // riff run ends as with no restart: the verify request, the release.
    let out = output_of(child).await;
    let stdout = text(&out.stdout);
    assert!(out.status.success(), "{stdout}\n{}", text(&out.stderr));
    for part in [
        format!("The riff daemon went away. The container {name} runs on."),
        format!("The riff daemon is back. riff run follows {name} again"),
        "The pull request #40".to_owned(),
    ] {
        assert!(stdout.contains(&part), "{part}\nnot in\n{stdout}");
    }
    // Each event one time, on the terminal and in the log, with no
    // secret.
    // The first event is the one of hanging_run.
    let failed = tool_failed();
    let parts = [
        "start: model m, permission mode auto",
        "I read the issue.",
        "> Bash: gh issue view 12 --comments",
        failed.as_str(),
        OSC_FAILED,
        "vcs_state_changed: action push, branch worktree-issue-12",
        "end: success, 3 turns, 5 s, 0.25 USD",
    ];
    for part in parts {
        assert_eq!(stdout.matches(part).count(), 1, "{part}\nin\n{stdout}");
    }
    let logged = std::fs::read_to_string(&log).unwrap();
    assert_eq!(logged.lines().count(), 5, "{logged}");
    assert!(
        NEVER_SHOWN.iter().all(|secret| !logged.contains(secret)),
        "{logged}"
    );

    // The view showed each event from the start, and the end.
    let view = output_of(view).await;
    assert!(view.status.success(), "{}", text(&view.stderr));
    let viewed = std::fs::read_to_string(&shown).unwrap();
    for part in parts {
        assert_eq!(viewed.matches(part).count(), 1, "{part}\nin\n{viewed}");
    }
    assert!(
        viewed.contains(&format!("The container {name} ended with the exit code 0.")),
        "{viewed}"
    );
    machine.ok(Some("lead1"), &["claim", "issue-12"]).await;
}

/// 01M5SMQBTA3HQXPKKK01ZGFB4H: the container of a session lost its network
/// at the restart of the daemon, and runs on with no network. The new
/// daemon stops it and frees its item: the wave starts the item again.
#[tokio::test]
async fn a_new_daemon_stops_a_session_with_no_network_and_frees_its_item() {
    let mut machine = Machine::new().await;
    machine.lead().await;
    let (child, name, _) = hanging_run(&machine).await;
    let log = machine.folder("issue-12").join("events.jsonl");
    wait_for(&log, "\"init\"").await;
    let stopped = machine.stop_daemon().await;
    assert!(stopped.success(), "{stopped}");

    std::fs::write(machine.bin.path().join("no-network"), "").unwrap();
    machine.start_daemon().await;
    let daemon_out = machine.bin.path().join("daemon.out");
    wait_for(&daemon_out, &riff::text::daemon_no_network(&name)).await;
    wait_for(
        &machine.bin.path().join("podman.log"),
        &format!("podman stop {name}"),
    )
    .await;
    // The session ends, and riff run with it. The item is free.
    let out = output_of(child).await;
    assert!(!out.status.success(), "{}", text(&out.stdout));
    machine.ok(Some("lead1"), &["claim", "issue-12"]).await;
}

/// 01M5SMQBTA3HQXPKKK01ZGFB4H: a lead that lost its network at the restart
/// of the daemon runs on. The daemon says so, and `riff daemon status`
/// shows the line as long as the lead runs.
#[tokio::test]
async fn a_new_daemon_tells_the_person_that_a_lead_lost_its_network() {
    let mut machine = Machine::new().await;
    machine.claude_token();
    std::fs::write(machine.bin.path().join("hold"), "").unwrap();
    let name = LEAD_NAME;
    machine.daemon_lead().await;
    let stopped = machine.stop_daemon().await;
    assert!(stopped.success(), "{stopped}");

    std::fs::write(machine.bin.path().join("no-network"), "").unwrap();
    machine.start_daemon().await;
    let line = riff::text::lead_lost_network("como-technologies/riff", name);
    wait_for(&machine.bin.path().join("daemon.out"), &line).await;
    let status = machine.ok(None, &["daemon", "status"]).await;
    assert!(status.contains(&format!("{line}\n")), "{status}");
    // The daemon stops no lead: the person does.
    assert!(!machine.read("podman.log").contains("podman stop"));

    // The lead ends: the line goes with it.
    std::fs::remove_file(machine.bin.path().join("hold")).unwrap();
    let started = Instant::now();
    while machine.ok(None, &["daemon", "status"]).await.contains(name) {
        assert!(started.elapsed() < isolated::HANG, "the lead did not end");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// 01M5TC24PB3YC2CC8BA275WSEN: `riff update` replaces the riff, and the
/// daemon starts again. The new daemon takes up the lead, sees that its
/// container binds the old riff, and starts the lead again on the new one
/// when the lead is idle: `claude --resume` of the same session.
#[tokio::test]
async fn a_new_daemon_starts_the_idle_lead_again_on_the_new_riff_with_claude_resume() {
    let mut machine = Machine::new().await;
    machine.claude_token();
    std::fs::write(machine.bin.path().join("hold"), "").unwrap();
    let name = LEAD_NAME;
    let session = machine.daemon_lead().await;
    wait_for(&machine.bin.path().join("claude.args"), "--mcp-config").await;
    std::fs::remove_file(machine.bin.path().join("claude.args")).unwrap();

    // The riff on disk is another file than the one that the container
    // binds: in the container the old file has no link. The lead is idle.
    let stopped = machine.stop_daemon().await;
    assert!(stopped.success(), "{stopped}");
    std::fs::write(machine.bin.path().join("links"), "0\n").unwrap();
    machine.lead_idle = Some(Duration::from_millis(1));
    machine.start_daemon().await;

    // The daemon tells the person, stops the container, and starts it again.
    let line = riff::text::lead_started_again(name);
    wait_for(&machine.bin.path().join("daemon.out"), &line).await;
    let log = machine.read("podman.log");
    assert!(log.contains(&format!("podman stop {name}")), "{log}");
    let args = machine.read("run.args");
    let args: Vec<&str> = args.lines().collect();
    let at = args.iter().position(|a| *a == "--resume").unwrap();
    assert_eq!(args[at + 1], session, "the same conversation");
    assert!(!args.contains(&"--session-id"), "{args:?}");
    let at = args.iter().position(|a| *a == "/opt/riff/riff").unwrap();
    assert_eq!(
        args[at..at + 5],
        ["/opt/riff/riff", "relay", "--terminal", "--", "claude"]
    );
    wait_for(&machine.bin.path().join("claude.args"), "--resume").await;
    let claude = machine.read("claude.args");
    assert!(
        claude.contains(&format!("--resume\n{session}\n")),
        "{claude}"
    );
    // 01M6VAQWECJ6N6VJF66KCMNYD1: the lead that starts again has the
    // model of the riff.toml too.
    assert!(claude.contains("\n--model\nopus\n"), "{claude}");
    assert!(
        claude.contains("--dangerously-skip-permissions\n"),
        "{claude}"
    );
    assert!(
        claude.contains(&riff::text::lead_again("como-technologies/riff")),
        "{claude}"
    );
    // The new container binds the new riff: the daemon looks no more.
    isolated::write_whole(machine.bin.path().join("links"), "1\n");
    let status = machine.ok(None, &["daemon", "status"]).await;
    assert!(status.contains(name), "{status}");
    // #2099: the log and the status name the update as the cause.
    let cause = LeadCause::Update;
    let log = machine.read("daemon.out");
    let starts = riff::text::lead_starts(REPO, name, &session, &cause);
    assert!(log.contains(&starts), "{log}");
    let shown = format!("  cause: {}\n", riff::text::lead_cause(&cause));
    assert!(status.contains(&shown), "{status}");

    // The person ends the lead: the daemon ends its session.
    std::fs::remove_file(machine.bin.path().join("hold")).unwrap();
    let started = Instant::now();
    while machine.ok(None, &["daemon", "status"]).await.contains(name) {
        assert!(started.elapsed() < isolated::HANG, "the lead did not end");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

#[tokio::test]
async fn a_session_uses_the_riff_tools_through_the_relay() {
    let machine = Machine::new().await;
    machine.lead().await;
    // claude calls whoami and post through the MCP server of its relay.
    // claim, release, leave and move act on the host: they refuse
    // (01M4ZV3B6T2KB09WJ59F07HXET).
    let host = machine.bin.path().display().to_string();
    let calls = [
        r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"claude-code","version":"2"}}}"#.to_owned(),
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#.to_owned(),
        r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"whoami","arguments":{}}}"#.to_owned(),
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"post","arguments":{"body":"hello from the container"}}}"#.to_owned(),
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"claim","arguments":{"item":"issue-13"}}}"#.to_owned(),
        r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"release","arguments":{"item":"issue-12"}}}"#.to_owned(),
        r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"leave","arguments":{}}}"#.to_owned(),
        format!(r#"{{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{{"name":"move","arguments":{{"path":"{host}"}}}}}}"#),
        r#"{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"whoami","arguments":{}}}"#.to_owned(),
    ];
    std::fs::write(machine.bin.path().join("tools"), calls.join("\n") + "\n").unwrap();

    let out = machine
        .run(None, &["run", "issue-12", "--image", IMAGE])
        .await;
    assert!(out.status.success(), "{}", text(&out.stderr));
    let args = machine.read("run.args");
    let args: Vec<&str> = args.lines().collect();
    let session = args[args.iter().position(|a| *a == "--session-id").unwrap() + 1];

    // The tools act as the session of riff run, which holds the item.
    let answers: Vec<Value> = machine
        .read("mcp.out")
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let answer = |id: u64| {
        answers
            .iter()
            .find(|a| a["id"] == id)
            .unwrap_or_else(|| panic!("no answer {id} in {answers:?}"))
            .clone()
    };
    let text = |id: u64| {
        answer(id)["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let whoami = text(1);
    assert!(whoami.contains(&format!("session={session}")), "{whoami}");
    assert!(whoami.contains("claim=issue-12"), "{whoami}");
    assert_ne!(answer(2)["result"]["isError"], true, "{answers:?}");
    let thread = machine.ok(Some("lead1"), &["read", "--all"]).await;
    assert!(thread.contains("hello from the container"), "{thread}");

    for (id, tool) in [(3, "claim"), (4, "release"), (5, "leave"), (6, "move")] {
        assert_eq!(answer(id)["result"]["isError"], true, "{answers:?}");
        assert_eq!(text(id), riff::text::not_in_a_container(tool));
    }
    // The claim and the place of the session stay. riff run releases
    // the item at its end.
    assert_eq!(text(7), whoami);
    machine.ok(Some("lead1"), &["claim", "issue-12"]).await;
}

/// A TCP proxy in front of the riff-server of a test. While it is away,
/// it reads each request, gives no reply and keeps the connection open,
/// as a riff-server while its new instance starts. A connection that
/// got a request while the proxy was away stays silent. Each other
/// connection goes to the server.
struct Proxy {
    url: String,
    away: Arc<AtomicBool>,
    /// The request line of each request that got no reply, for example
    /// `POST /v1/post HTTP/1.1`.
    held: Held,
}

/// See [`Proxy::held`].
type Held = Arc<Mutex<Vec<String>>>;

impl Proxy {
    async fn new(server: &str) -> Proxy {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let target = server.trim_start_matches("http://").to_owned();
        let away = Arc::new(AtomicBool::new(false));
        let held = Held::default();
        let (a, h) = (away.clone(), held.clone());
        tokio::spawn(async move {
            while let Ok((client, _)) = listener.accept().await {
                tokio::spawn(pass(client, target.clone(), a.clone(), h.clone()));
            }
        });
        Proxy { url, away, held }
    }

    fn away(&self, away: bool) {
        self.away.store(away, Ordering::SeqCst);
    }

    fn held(&self) -> usize {
        self.held.lock().unwrap().len()
    }

    /// True when a request to `path` got no reply.
    fn holds(&self, path: &str) -> bool {
        let line = format!(" {path} ");
        self.held.lock().unwrap().iter().any(|l| l.contains(&line))
    }
}

/// Passes the bytes of one connection between `client` and the server
/// at `target`, until a request comes while the proxy is away. Then it
/// drops each byte of the client until the client closes.
async fn pass(client: TcpStream, target: String, away: Arc<AtomicBool>, held: Held) {
    let Ok(server) = TcpStream::connect(&target).await else {
        return;
    };
    let (mut from_client, mut to_client) = client.into_split();
    let (mut from_server, mut to_server) = server.into_split();
    let back = tokio::spawn(async move {
        let _ = tokio::io::copy(&mut from_server, &mut to_client).await;
    });
    let mut chunk = [0; 8192];
    while let Ok(n) = from_client.read(&mut chunk).await
        && n > 0
    {
        if away.load(Ordering::SeqCst) {
            let request = String::from_utf8_lossy(&chunk[..n]);
            let line = request.lines().next().unwrap_or_default().to_owned();
            held.lock().unwrap().push(line);
            while matches!(from_client.read(&mut chunk).await, Ok(n) if n > 0) {}
            break;
        }
        if to_server.write_all(&chunk[..n]).await.is_err() {
            break;
        }
    }
    back.abort();
}

/// riff-server stops answering at the end of a run, as while a new
/// instance starts (#740, 01M4ZQVVGQYXTAVRB69C7YPC3Y). The verify
/// request gets no reply, and its connection stays open. `riff run`
/// tries again past the short budget, and sends the verify request and
/// the release when the server answers again.
#[tokio::test]
async fn riff_run_sends_the_verify_request_and_the_release_when_the_server_answers_again() {
    let machine = Machine::open().await;
    machine.lead().await;
    let proxy = Proxy::new(&machine.server).await;
    let hold = machine.bin.path().join("hold");
    std::fs::write(&hold, "").unwrap();
    // A short budget of 1 s, and a try of 300 ms: a short call fails
    // while the server is away. A riff with no sign-in gives no token of
    // an App: the session needs no GitHub (01M6Z87JY83V3KR72E2AG8V8KG).
    let child = machine
        .command(None, &["run", "issue-12", "--image", IMAGE, "--no-github"])
        .env("RIFF_SERVER", &proxy.url)
        .env(riff_client::link::BUDGET_VAR, "1000")
        .env(riff_client::link::TRY_VAR, "300")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    wait_for(&machine.bin.path().join("run.stdin"), "user").await;

    // The server goes away. Then claude ends its turn.
    proxy.away(true);
    let away = Instant::now();
    std::fs::remove_file(&hold).unwrap();
    while proxy.held() < 2 || away.elapsed() < Duration::from_secs(3) {
        assert!(away.elapsed() < isolated::HANG, "{} held", proxy.held());
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    // Three short budgets later: no verify request yet, and the item is
    // still held.
    let thread = machine.ok(Some("lead1"), &["read", "--all"]).await;
    assert!(!thread.contains("verify request: issue-12"), "{thread}");
    still_held(&machine).await;
    proxy.away(false);

    let out = output_of(child).await;
    let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
    assert!(out.status.success(), "{stdout}\n{stderr}");
    assert!(stdout.contains("The pull request #40"), "{stdout}");
    let thread = machine.ok(Some("lead1"), &["read", "--all"]).await;
    assert_eq!(
        thread
            .matches("verify request: issue-12, PR #40, branch worktree-issue-12")
            .count(),
        1,
        "{thread}"
    );
    machine.ok(Some("lead1"), &["claim", "issue-12"]).await;
}

/// riff-server stops answering at the end of a run. `riff run` gets
/// `signal` while its first end step, a call to `path`, waits (#756,
/// 01M4ZYFJFTX9ZEX7QT4QH7E9T6). Gives the output of `riff run` and the
/// time from the signal to its end.
async fn a_signal_in_the_end_steps(
    machine: &Machine,
    path: &str,
    signal: nix::sys::signal::Signal,
) -> (Output, Duration) {
    machine.lead().await;
    let proxy = Proxy::new(&machine.server).await;
    let hold = machine.bin.path().join("hold");
    std::fs::write(&hold, "").unwrap();
    // A riff with no sign-in gives no token of an App: the session needs
    // no GitHub (01M6Z87JY83V3KR72E2AG8V8KG).
    let child = machine
        .command(None, &["run", "issue-12", "--image", IMAGE, "--no-github"])
        .env("RIFF_SERVER", &proxy.url)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    wait_for(&machine.bin.path().join("run.stdin"), "user").await;

    // The server goes away. Then claude ends its turn, and the first end
    // step waits for the server.
    proxy.away(true);
    let away = Instant::now();
    std::fs::remove_file(&hold).unwrap();
    while !proxy.holds(path) {
        assert!(away.elapsed() < isolated::HANG, "{} held", proxy.held());
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let pid = nix::unistd::Pid::from_raw(child.id() as i32);
    nix::sys::signal::kill(pid, signal).unwrap();
    let sent = Instant::now();
    let out = output_of(child).await;
    (out, sent.elapsed())
}

/// The session still holds `issue-12`: the lead cannot claim it.
async fn still_held(machine: &Machine) {
    let taken = machine.run(Some("lead1"), &["claim", "issue-12"]).await;
    assert!(
        !text(&taken.stdout).contains("You hold"),
        "{}",
        text(&taken.stdout)
    );
}

/// 01M5ST2QHBG5S6F2H0FPJ5A24P (#1474): the OS gives the port of a test
/// that ended to a later test. A machine at an open riff-server then
/// held the sign-in of the signed server that had the port: `whoami` of
/// a session got no session token and did not register it, and `lead
/// --session` found no session. A signed server that ended leaves no
/// sign-in at its URL.
#[tokio::test]
async fn a_machine_at_the_url_of_an_ended_signed_server_holds_no_sign_in() {
    let (listener, url) = crate::common::listen().await;
    let (elsewhere, _) = crate::common::listen().await;
    let ended = crate::common::start_signed_at(elsewhere, &url, None, |router| router).await;
    drop(ended);

    let machine = Machine::open_on(listener, url.clone()).await;
    machine.lead().await;
    let secrets = machine.env.riff_home().join("secrets");
    let held = riff_client::secrets::file_get(&secrets, &riff_client::login::secret_name(&url));
    assert_eq!(held.unwrap(), None);
}

#[tokio::test]
async fn a_sigint_stops_the_wait_of_the_verify_request() {
    use riff::text::{RUN_END, RUN_RELEASE, RUN_VERIFY_REQUEST, run_not_sent};

    let machine = Machine::open().await;
    // The verify request first reads the holds (01M5157TYDEHZHDXSC1AHCRDRN).
    let (out, took) =
        a_signal_in_the_end_steps(&machine, "/v1/plan/show", nix::sys::signal::Signal::SIGINT)
            .await;
    let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
    assert!(
        took < Duration::from_secs(5),
        "{took:?}\n{stdout}\n{stderr}"
    );
    assert_eq!(out.status.code(), Some(1), "{stdout}\n{stderr}");
    assert!(stdout.contains("The pull request #40"), "{stdout}");
    let not_sent = run_not_sent("issue-12", &[RUN_VERIFY_REQUEST, RUN_RELEASE, RUN_END]);
    assert!(stdout.contains(&not_sent), "{stdout}");
    let thread = machine.ok(Some("lead1"), &["read", "--all"]).await;
    assert!(!thread.contains("verify request: issue-12"), "{thread}");
    still_held(&machine).await;
}

#[tokio::test]
async fn a_sigterm_stops_the_wait_of_the_release() {
    use riff::text::{RUN_END, RUN_RELEASE, run_not_sent};

    let machine = Machine::open().await;
    // With no pull request, the release is the first end step.
    std::fs::write(machine.bin.path().join("no-pr"), "").unwrap();
    let (out, took) =
        a_signal_in_the_end_steps(&machine, "/v1/release", nix::sys::signal::Signal::SIGTERM).await;
    let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
    assert!(
        took < Duration::from_secs(5),
        "{took:?}\n{stdout}\n{stderr}"
    );
    assert_eq!(out.status.code(), Some(1), "{stdout}\n{stderr}");
    // The session had no GitHub (01M6Z87JY83V3KR72E2AG8V8KG).
    assert!(stdout.contains("so it pushed nothing"), "{stdout}");
    let not_sent = run_not_sent("issue-12", &[RUN_RELEASE, RUN_END]);
    assert!(stdout.contains(&not_sent), "{stdout}");
    still_held(&machine).await;
}

/// A SIGTERM after the end of the session, while `gh pr view` finds the
/// pull request, stops `riff run` before its first end step (#770,
/// 01M51JG5Y47184401EWT4HVEG0). riff waits for no signal then, so only
/// the streams of the session keep it.
#[tokio::test]
async fn a_sigterm_while_riff_finds_the_pull_request_stops_it_before_the_end_steps() {
    use riff::text::{RUN_END, RUN_RELEASE, RUN_VERIFY_REQUEST, run_not_sent};

    let machine = Machine::new().await;
    machine.lead().await;
    let hold = machine.bin.path().join("pr-hold");
    std::fs::write(&hold, "").unwrap();
    let child = machine
        .command(None, &["run", "issue-12", "--image", IMAGE])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    wait_for(
        &machine.bin.path().join("gh.log"),
        "gh pr view worktree-issue-12",
    )
    .await;
    let pid = nix::unistd::Pid::from_raw(child.id() as i32);
    nix::sys::signal::kill(pid, nix::sys::signal::Signal::SIGTERM).unwrap();
    std::fs::remove_file(&hold).unwrap();

    let out = output_of(child).await;
    let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
    assert_eq!(out.status.code(), Some(1), "{stdout}\n{stderr}");
    assert!(stdout.contains("The pull request #40"), "{stdout}");
    let not_sent = run_not_sent("issue-12", &[RUN_VERIFY_REQUEST, RUN_RELEASE, RUN_END]);
    assert!(stdout.contains(&not_sent), "{stdout}");
    let thread = machine.ok(Some("lead1"), &["read", "--all"]).await;
    assert!(!thread.contains("verify request: issue-12"), "{thread}");
    still_held(&machine).await;
}

#[tokio::test]
async fn riff_run_with_no_daemon_takes_no_claim_and_says_how_to_start_it() {
    let mut machine = Machine::new().await;
    machine.lead().await;
    machine.stop_daemon().await;

    let out = machine
        .run(None, &["run", "issue-12", "--image", IMAGE])
        .await;
    assert_eq!(out.status.code(), Some(1));
    let stderr = text(&out.stderr);
    let socket = machine.env.riff_home().join("daemon/riff.sock");
    assert!(
        stderr.contains(&format!("No riff daemon answers on {}", socket.display())),
        "{stderr}"
    );
    assert!(stderr.contains("Start it: riff daemon install"), "{stderr}");
    assert!(machine.read("run.args").is_empty());
    assert!(!machine.env.riff_home().join("sessions").exists());
    machine.ok(Some("lead1"), &["claim", "issue-12"]).await;
}

/// `riff host join` asks the daemon to run the wave of the repository of
/// the clone, and `riff host leave` ends it (01M4ZV3B6J89KJQ0F14YWTZMJQ,
/// #1643). `riff daemon status` shows the limit, the wave and the parts
/// of the host (01M4ZV3B6HAFTSC2K63FMC5FYA). The riff is paused, so the
/// wave starts nothing.
#[tokio::test]
async fn riff_host_join_and_leave_ask_the_daemon() {
    let machine = Machine::new().await;
    let out = machine.ok(None, &["host", "join"]).await;
    assert!(
        out.contains("The riff daemon runs the wave of como-technologies/riff."),
        "{out}"
    );
    let waves = machine.env.riff_home().join("daemon/waves.json");
    let kept = std::fs::read_to_string(&waves).unwrap();
    assert!(
        kept.contains(&format!("{:?}", machine.main.display().to_string())),
        "{kept}"
    );
    let status = machine.ok(None, &["daemon", "status"]).await;
    assert!(
        status.contains("The limit of this host: 3 live sessions, and 0 GB"),
        "{status}"
    );
    assert!(
        status.contains("Waves:\n  como-technologies/riff  "),
        "{status}"
    );
    assert!(
        status.contains("Parts of this host:\n  como-technologies/riff  workers\n"),
        "{status}"
    );
    let out = machine.ok(None, &["host", "leave"]).await;
    assert!(
        out.contains(&riff::text::leave_stops("como-technologies/riff")),
        "{out}"
    );
    let status = machine.ok(None, &["daemon", "status"]).await;
    assert!(!status.contains("Waves:"), "{status}");
    assert!(!status.contains("Parts of this host:"), "{status}");
    let out = machine.run(None, &["host", "leave"]).await;
    assert!(!out.status.success());
    let stderr = text(&out.stderr);
    assert!(
        stderr.contains(&riff::text::leave_not_joined("como-technologies/riff")),
        "{stderr}"
    );
}

/// 01M77FHMPV0NQ407TKC2F7J41Q, 01M77FHTXBCWA4FG793TEB5XCY: `riff host
/// join` in a repository that is no project of the riff fails with the
/// fix, and asks the daemon nothing: no wave and no part. A host that the
/// project does not allow fails too, with a fix that names each host.
/// When the project allows the host, the join runs the wave.
#[tokio::test]
async fn riff_host_join_refuses_a_repository_that_is_no_project_and_a_host_that_it_does_not_allow()
{
    let served = no_project().await;
    let machine = Machine::with_server(None, served.clone()).await;
    let no_wave = |status: &str| !status.contains("Waves:") && !status.contains("Parts of");

    let out = machine.run(None, &["host", "join"]).await;
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let stderr = text(&out.stderr);
    assert!(stderr.contains(&riff::text::no_project(REPO)), "{stderr}");
    let status = machine.ok(None, &["daemon", "status"]).await;
    assert!(no_wave(&status), "{status}");

    let github = &served.github;
    crate::github_apps::enroll(&served.signed, github, REPO, &["pangolin"]).await;
    let out = machine.run(None, &["host", "join"]).await;
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let stderr = text(&out.stderr);
    let fix = riff::text::host_not_allowed(REPO, "thelio", &["pangolin".into()]);
    assert!(stderr.contains(&fix), "{stderr}");
    assert!(
        fix.contains("riff project init --host pangolin --host thelio"),
        "{fix}"
    );
    let status = machine.ok(None, &["daemon", "status"]).await;
    assert!(no_wave(&status), "{status}");

    crate::github_apps::enroll(&served.signed, github, REPO, &["pangolin", "thelio"]).await;
    let out = machine.ok(None, &["host", "join"]).await;
    assert!(out.contains(&riff::text::wave_asked(REPO)), "{out}");
}

/// 01M77FHMTD5Y5FXRD903S2ZGCX: the loop of the wave reads the projects
/// before each look. A host that the project no longer allows starts no
/// new session, and `riff daemon status` says why. So does a repository
/// that the riff forgot. The host keeps the part workers.
#[tokio::test]
async fn a_host_that_the_project_no_longer_allows_shows_why_in_the_daemon_status() {
    let served = server().await;
    let mut machine = Machine::with_server(None, served.clone()).await;
    machine.ok(None, &["host", "join"]).await;
    crate::github_apps::enroll(&served.signed, &served.github, REPO, &["pangolin"]).await;
    // The new start of the daemon starts the loop, and it looks at once.
    machine.stop_daemon().await;
    machine.start_daemon().await;
    let word = riff::text::wave_host_not_allowed("thelio");
    let status = machine
        .status_until(&format!("Waves:\n  {REPO}  {word}\n"))
        .await;
    assert!(
        status.contains(&format!("Parts of this host:\n  {REPO}  workers\n")),
        "{status}"
    );
    assert!(machine.read("run.args").is_empty());
}

/// 01M77Y6ZBV7C8Z332SAFKQCZ5A: `riff lead start` starts no lead. In a
/// repository with no lead, it exits with 1, says that the daemon of a host
/// that joined the project starts the lead, and starts no container, here
/// in a repository that is no project of the riff too
/// (01M77FHTT8BZ2YN1SV7H1X3NG8).
#[tokio::test]
async fn riff_lead_start_with_no_lead_starts_none_and_names_riff_host_join() {
    let machine = Machine::with_server(None, no_project().await).await;
    machine.claude_token();
    let out = machine.run(None, &["lead", "start"]).await;
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
    assert_eq!(
        stderr.trim(),
        riff::text::lead_not_here(REPO, "thelio", None)
    );
    assert!(!stdout.contains("The lead of"), "{stdout}");
    assert!(machine.read("run.args").is_empty());
    let status = machine.ok(None, &["daemon", "status"]).await;
    assert!(!status.contains(LEAD_NAME), "{status}");
}

/// #1643, 01M6QRDB7KVR8954B00RTETEK4: the leave of a host holds over a
/// restart of the daemon, which is also what an update does to it. The
/// restarted daemon runs no wave, serves nothing, and the rollout of the
/// lead asks for no wave: the host has no part workers.
#[tokio::test]
async fn riff_host_leave_holds_over_a_restart_of_the_daemon() {
    use riff::rollout::{WaveState, wave_state};
    let mut machine = Machine::new().await;
    machine.lead().await;
    let dir = machine.env.riff_home().join("daemon");
    let (repo, limit) = ("como-technologies/riff", riff::daemon::STATUS_WAIT);
    // A host that never joined: no ask of the rollout.
    assert_eq!(wave_state(&dir, repo, limit).await, WaveState::NoWorkers);

    machine.ok(None, &["host", "join"]).await;
    assert_eq!(wave_state(&dir, repo, limit).await, WaveState::Runs);
    machine.ok(None, &["host", "leave"]).await;
    assert_eq!(wave_state(&dir, repo, limit).await, WaveState::NoWorkers);

    // A new start of the daemon, as an update makes it.
    machine.stop_daemon().await;
    machine.start_daemon().await;
    assert_eq!(wave_state(&dir, repo, limit).await, WaveState::NoWorkers);
    let status = machine.ok(None, &["daemon", "status"]).await;
    assert!(!status.contains("Waves:"), "{status}");
    assert!(!status.contains("Parts of this host:"), "{status}");
    let kept = std::fs::read_to_string(dir.join("parts.json")).unwrap();
    assert_eq!(kept.trim(), "{}", "{kept}");
    // It is no first start: the daemon gives no parts.
    assert!(
        !machine
            .read("daemon.out")
            .contains("gave this host its parts")
    );
    // Not even a waves file of an older state brings the wave back.
    machine.stop_daemon().await;
    let old = serde_json::json!({repo: {
        "repo": repo, "main": machine.main, "server": machine.server, "host": "thelio",
    }});
    std::fs::write(dir.join("waves.json"), old.to_string()).unwrap();
    machine.start_daemon().await;
    let status = machine.ok(None, &["daemon", "status"]).await;
    assert!(!status.contains("Waves:"), "{status}");
    assert_eq!(wave_state(&dir, repo, limit).await, WaveState::NoWorkers);

    // A join gives the part again, and it holds over a restart too.
    machine.ok(None, &["host", "join"]).await;
    machine.stop_daemon().await;
    machine.start_daemon().await;
    assert_eq!(wave_state(&dir, repo, limit).await, WaveState::Runs);
    let status = machine.ok(None, &["daemon", "status"]).await;
    assert!(
        status.contains("Parts of this host:\n  como-technologies/riff  workers\n"),
        "{status}"
    );
    machine.ok(None, &["host", "leave"]).await;
}

/// #1643, 01M6QRCW89MXNTVKSCS2BCE0GX: a host that runs a wave gets the part
/// workers at the first start of the new riff. An older riff left the wave
/// in `waves.json` and no `parts.json`: the daemon gives the part, runs the
/// wave, and the rollout asks nothing more.
#[tokio::test]
async fn a_host_that_runs_a_wave_gets_the_part_workers_at_the_first_start_of_the_new_riff() {
    use riff::rollout::{WaveState, wave_state};
    let mut machine = Machine::new().await;
    machine.lead().await;
    let dir = machine.env.riff_home().join("daemon");
    let repo = "como-technologies/riff";
    machine.stop_daemon().await;
    // The state of an older riff.
    std::fs::remove_file(dir.join("parts.json")).unwrap();
    let old = serde_json::json!({repo: {
        "repo": repo, "main": machine.main, "server": machine.server, "host": "thelio",
    }});
    std::fs::write(dir.join("waves.json"), old.to_string()).unwrap();
    machine.start_daemon().await;

    let status = machine.ok(None, &["daemon", "status"]).await;
    assert!(
        status.contains("Parts of this host:\n  como-technologies/riff  workers\n"),
        "{status}"
    );
    assert!(
        status.contains("Waves:\n  como-technologies/riff  "),
        "{status}"
    );
    let kept = std::fs::read_to_string(dir.join("parts.json")).unwrap();
    let kept: serde_json::Value = serde_json::from_str(&kept).unwrap();
    assert_eq!(
        kept,
        serde_json::json!({repo: {"workers": true, "lead": false}})
    );
    let limit = riff::daemon::STATUS_WAIT;
    assert_eq!(wave_state(&dir, repo, limit).await, WaveState::Runs);
    assert!(
        machine
            .read("daemon.out")
            .contains("gave this host its parts: como-technologies/riff workers")
    );
    // The first start gives the parts one time: a leave holds after it.
    machine.ok(None, &["host", "leave"]).await;
    machine.stop_daemon().await;
    machine.start_daemon().await;
    let status = machine.ok(None, &["daemon", "status"]).await;
    assert!(!status.contains("Waves:"), "{status}");
}

/// #1643, 01M6QRDB7KVR8954B00RTETEK4: `riff host leave --now` ends the session
/// that runs and frees its item on riff-server. `riff host leave` alone lets
/// the session go on to its end.
#[tokio::test]
async fn riff_host_leave_now_ends_the_sessions_and_frees_their_items() {
    let machine = Machine::new().await;
    machine.lead().await;
    let bin = machine.bin.path();
    std::fs::write(bin.join("hold"), "").unwrap();
    std::fs::write(bin.join("wave-issue"), "").unwrap();
    machine.ok(None, &["host", "join"]).await;

    // The wave starts issue 12: a session claims it.
    let started = Instant::now();
    loop {
        let status = machine.ok(None, &["daemon", "status"]).await;
        let who = machine.ok(None, &["who", "--long"]).await;
        if status.contains("riff-issue-12-") && who.contains("claim=issue-12") {
            break;
        }
        assert!(
            started.elapsed() < isolated::HANG,
            "no session:\n{status}\n{who}\n{}",
            machine.read("daemon.out")
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    // The body form of the start text of the wave ends with the trailers
    // of the session and of its person on GitHub
    // (01M6WZ2CB56PNSYKEX4E0ZJV3Y).
    wait_for(&bin.join("run.stdin"), "user").await;
    let start: Value = serde_json::from_str(machine.read("run.stdin").trim()).unwrap();
    let start = start["message"]["content"][0]["text"].as_str().unwrap();
    let session = start
        .split("Milestone: Wave 27\nRiff-Session: ")
        .nth(1)
        .and_then(|rest| rest.lines().next())
        .unwrap_or_else(|| panic!("no Riff-Session line in\n{start}"));
    assert!(
        start.contains(&format!(
            "Riff-Session: {session}\nCo-authored-by: Mike Sandman <7+mike@users.noreply.github.com>\n"
        )),
        "{start}"
    );
    assert!(
        start.contains(&format!("--trailer \"Riff-Session: {session}\"")),
        "{start}"
    );

    // A leave alone: the host loses the part, the session goes on.
    let out = machine.ok(None, &["host", "leave"]).await;
    assert!(
        out.contains(&riff::text::leave_stops("como-technologies/riff")),
        "{out}"
    );
    assert!(
        out.contains(&riff::text::leave_goes_on("como-technologies/riff", 1)),
        "{out}"
    );
    let status = machine.ok(None, &["daemon", "status"]).await;
    assert!(status.contains("riff-issue-12-"), "{status}");
    assert!(!status.contains("Waves:"), "{status}");

    // --now ends it and frees the item, with no part workers any more.
    let out = machine.ok(None, &["host", "leave", "--now"]).await;
    assert!(out.contains(&riff::text::daemon_freed("issue-12")), "{out}");
    let started = Instant::now();
    loop {
        let status = machine.ok(None, &["daemon", "status"]).await;
        let who = machine.ok(None, &["who", "--long"]).await;
        if !status.contains("riff-issue-12-") && !who.contains("claim=issue-12") {
            break;
        }
        assert!(
            started.elapsed() < isolated::HANG,
            "the session did not end:\n{status}\n{who}"
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    // The host has nothing to leave now.
    let out = machine.run(None, &["host", "leave", "--now"]).await;
    assert!(!out.status.success());
    std::fs::remove_file(bin.join("wave-issue")).unwrap();
    std::fs::remove_file(bin.join("hold")).unwrap();
}

/// 01M77PT9TNP97MA89SYZPBJ6QY, 01M77Y6ZBV7C8Z332SAFKQCZ5A: the riff daemon of
/// a host that joined starts the lead with a terminal, and `riff lead start`
/// only attaches to it. On another host, `riff lead start` names the host
/// of the lead and the step there, and attaches to nothing.
#[tokio::test]
async fn the_daemon_starts_the_lead_with_a_terminal_and_riff_lead_start_attaches_to_it() {
    let machine = Machine::new().await;
    machine.claude_token();
    // The fake claude of the lead waits until the test ends it.
    std::fs::write(machine.bin.path().join("hold"), "").unwrap();
    let name = LEAD_NAME;
    let session = machine.daemon_lead().await;
    // #2099: the log and the status name the lead loop as the cause.
    let cause = LeadCause::LeadLoop;
    let log = machine.read("daemon.out");
    assert!(
        log.contains(&riff::text::lead_starts(REPO, name, &session, &cause)),
        "{log}"
    );
    let status = machine.ok(None, &["daemon", "status"]).await;
    let shown = format!("  cause: {}\n", riff::text::lead_cause(&cause));
    assert!(status.contains(&shown), "{status}");
    // On another host: the host of the lead and the step there.
    let there = machine.run_on("pangolin", &["lead", "start"]).await;
    assert_eq!(there.status.code(), Some(1), "{there:?}");
    let lead: riff_core::name::SessionUri = format!("riff://mike@thelio/{REPO}?session={session}")
        .parse()
        .unwrap();
    assert_eq!(
        text(&there.stderr).trim(),
        riff::text::lead_not_here(REPO, "pangolin", Some(&lead))
    );
    assert!(machine.read("podman.log").is_empty());
    let out = machine.ok(None, &["lead", "start"]).await;
    assert!(out.contains(&riff::text::lead_runs(REPO, name)), "{out}");
    assert!(out.contains(riff::text::LEAD_DETACH), "{out}");
    assert_eq!(
        machine.read("podman.log").trim(),
        format!("podman attach {name}")
    );

    // The daemon runs it with a terminal: the relay runs claude in its
    // own place, with the riff tools.
    let args = machine.read("run.args");
    let args: Vec<&str> = args.lines().collect();
    assert_eq!(args[..5], ["run", "--rm", "-d", "-i", "-t"]);
    // 01M5RG2AS2CYJPWGKTV7N2HNYP: in a scope of its own, so a stop of the
    // unit leaves the network of the lead. 01M78TQ48B5JQXGRSDBGWMZDS7:
    // podman gets no INVOCATION_ID of the scope, so its conmon is in a
    // scope of its own too.
    assert_eq!(
        machine.read("systemd-run.log").trim_end(),
        format!(
            "systemd-run --user --scope --slice riff.slice --collect --quiet -- \
             env -u INVOCATION_ID nice -n 19 podman {}",
            args.join(" ")
        )
    );
    assert_eq!(machine.read("run.invocation"), "");
    // 01M7755V17SGY2NW231WJ12WXN: the lead runs at nice 19, with the
    // lowest CPU weight.
    assert_eq!(machine.read("run.nice").trim(), "19");
    assert!(
        args.windows(2)
            .any(|w| w == ["--cgroup-conf", "cpu.weight=1"]),
        "{args:?}"
    );
    // 01M778VSP6Z29FCPGX5S76ME1T: the lead runs in the slice of riff, and
    // the slice has the lowest CPU weight before the start.
    assert!(
        args.windows(2)
            .any(|w| w == ["--cgroup-parent", "riff.slice"]),
        "{args:?}"
    );
    assert_eq!(machine.read("run.slice").trim(), "1");
    let at = args.iter().position(|a| *a == "/opt/riff/riff").unwrap();
    assert_eq!(
        args[at..at + 5],
        ["/opt/riff/riff", "relay", "--terminal", "--", "claude"]
    );
    wait_for(&machine.bin.path().join("claude.args"), "--mcp-config").await;
    // 01M5QVCVXWBBG1BMGRVBQS25W9: `! riff` in the terminal of the lead
    // runs the riff of the container. Its folder is first on the PATH of
    // claude, and the PATH of the container follows.
    let path = machine.read("claude.path");
    let path = path.trim_end();
    let (first, rest) = path.split_once(':').unwrap();
    assert_eq!(first, "/opt/riff", "{path}");
    // The fake claude is in the PATH that follows.
    let bin = machine.bin.path();
    assert!(
        rest.split(':').any(|folder| Path::new(folder) == bin),
        "{path}"
    );
    let claude = machine.read("claude.args");
    // 01M6VAQWECJ6N6VJF66KCMNYD1: a riff.toml with no model gives the
    // lead opus.
    assert!(claude.contains("\n--model\nopus\n"), "{claude}");
    // 01M5GG2X5F1HXCQJ2JJWV6305K: the lead skips the permission checks,
    // and has no permission mode.
    assert!(
        claude.contains("--dangerously-skip-permissions\n"),
        "{claude}"
    );
    assert!(!claude.contains("--permission-mode"), "{claude}");
    assert!(
        claude.contains("You are the lead of como-technologies/riff"),
        "{claude}"
    );
    assert!(!claude.contains("\n-p\n"), "{claude}");

    // Its folder: a Claude folder with the first-run answers, and no
    // clone: the lead clones in its container (#2139).
    let folder = machine.env.riff_home().join("leads/como-technologies-riff");
    assert!(!folder.join("clone").exists());
    let json: Value =
        serde_json::from_slice(&std::fs::read(folder.join("claude/.claude.json")).unwrap())
            .unwrap();
    assert_eq!(json["hasCompletedOnboarding"], true);
    let clone = folder.join("clone").display().to_string();
    assert_eq!(json["projects"][&clone]["hasTrustDialogAccepted"], true);

    assert!(
        !out.contains(&riff::text::lead_sign_in_stale(name)),
        "{out}"
    );
    // The daemon shows it, and a second start attaches again.
    let status = machine.ok(None, &["daemon", "status"]).await;
    assert!(status.contains(name), "{status}");
    // 01M5NJ87YEHHGJBANM7CRYV56Z: the host replaced the sign-in file that
    // the lead holds: the attach says so first.
    isolated::write_whole(machine.bin.path().join("links"), "0\n");
    let again = machine.ok(None, &["lead", "start"]).await;
    assert!(
        again.contains(&riff::text::lead_runs("como-technologies/riff", name)),
        "{again}"
    );
    assert!(
        again.contains(&riff::text::lead_sign_in_stale(name)),
        "{again}"
    );
    assert_eq!(
        machine.read("podman.log").matches("podman attach").count(),
        2
    );
    // 01M51PD7Q24N252V66NFEHY49N: the lead runs on after the attach.
    // 01M6XVBRQMBMK68K8GCDRZ5GJ5: the reset of the modes of the terminal
    // comes after the attach, before the line of riff.
    let reset = format!(
        "{MOUSE_ON}{}{}",
        riff::runtime::TERMINAL_RESET,
        riff::text::lead_detached(name)
    );
    for out in [&out, &again] {
        assert!(out.contains(&reset), "{out:?}");
        assert!(!out.contains(&riff::text::lead_ended(name)), "{out}");
    }

    // The person ends the lead: the daemon ends its session.
    std::fs::remove_file(machine.bin.path().join("hold")).unwrap();
    let started = Instant::now();
    while machine.ok(None, &["daemon", "status"]).await.contains(name) {
        assert!(started.elapsed() < isolated::HANG, "the lead did not end");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// 01M77PT9TNP97MA89SYZPBJ6QY, 01M51STPHXSSZMHF9T7Z85097R: the riff daemon
/// starts the lead only from a wave of the repository that it runs
/// ([`riff::lead::claim_start`]): from the main clone of the wave, with
/// the image of the merged `riff.toml`. A host that runs no wave of the
/// repository starts no lead, also with the riff running and the claude
/// token there.
#[tokio::test]
async fn the_daemon_starts_the_lead_from_the_main_clone_of_its_wave_with_the_merged_image() {
    let machine = Machine::new().await;
    machine.claude_token();
    let hold = machine.bin.path().join("hold");
    std::fs::write(&hold, "").unwrap();
    // The working tree pins another image: only the merged pin counts.
    let local = format!(
        "ghcr.io/como-technologies/riff-session@sha256:{}",
        "f".repeat(64)
    );
    let config = format!("[session]\nimage = \"{local}\"\n");
    std::fs::write(machine.main.join("riff.toml"), config).unwrap();

    // No wave of the repository runs on the host: no lead starts.
    machine.ok(None, &["resume", "--riff"]).await;
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert!(machine.read("run.args").is_empty());
    let status = machine.ok(None, &["daemon", "status"]).await;
    assert!(!status.contains(LEAD_NAME), "{status}");

    // `riff host join` runs the wave, and its lead loop starts the lead.
    machine.ok(None, &["host", "join"]).await;
    machine.lead_starts().await;
    machine.ok(None, &["host", "leave"]).await;
    let args: Vec<String> = machine.read("run.args").lines().map(String::from).collect();
    assert!(args.iter().any(|a| a == PINNED), "{args:?}");
    assert!(!args.contains(&local), "{args:?}");
    // The lead clones in its container from the git dir of the main clone
    // of the wave, and the container binds its objects and the list of
    // its branches of `origin`, with no write (#2139,
    // 01M7FMJJB0TZM8875T7GQZAJEA): the same rule as for each session.
    let git_dir = PathBuf::from(git(
        &machine.main,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    ));
    let o = git_dir.display().to_string();
    main_binds_only_objects(&args, &o);
    let whole = format!("{o}:{o}:ro");
    assert!(!args.contains(&whole), "{args:?}");
    let plan = lead_plan(&args);
    assert_eq!(plan.main, git_dir);
    assert_eq!(plan.checkout, riff::session_clone::Checkout::Default);

    std::fs::remove_file(&hold).unwrap();
    machine.lead_ends().await;
}

/// 01M77Y6ZQ76DTX470STN8ATTA9: with no claude token, the riff daemon of a
/// host that joined starts no lead, and the line of its log names the
/// step. `riff lead start` starts none either.
#[tokio::test]
async fn a_host_with_no_claude_token_starts_no_lead_and_its_log_names_the_step() {
    let machine = Machine::new().await;
    machine.ok(None, &["resume", "--riff"]).await;
    machine.ok(None, &["host", "join"]).await;
    wait_for(
        &machine.bin.path().join("daemon.out"),
        riff::text::LEAD_NEEDS_TOKEN,
    )
    .await;
    assert!(machine.read("run.args").is_empty());
    let status = machine.ok(None, &["daemon", "status"]).await;
    assert!(!status.contains(LEAD_NAME), "{status}");
    let out = machine.run(None, &["lead", "start"]).await;
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert_eq!(
        text(&out.stderr).trim(),
        riff::text::lead_not_here(REPO, "thelio", None)
    );
    machine.ok(None, &["host", "leave"]).await;
}

/// 01M51PD7Q24N252V66NFEHY49N: the person types `/exit` in the lead, so
/// its container ends in the attach. `riff lead start` says that the
/// lead ended, not that the person left its terminal.
#[tokio::test]
async fn riff_lead_start_says_that_the_lead_ended_when_it_ends_in_the_attach() {
    let machine = Machine::new().await;
    machine.claude_token();
    std::fs::write(machine.bin.path().join("hold"), "").unwrap();
    std::fs::write(machine.bin.path().join("exit-in-attach"), "").unwrap();
    let name = LEAD_NAME;
    machine.daemon_lead().await;
    let out = machine.ok(None, &["lead", "start"]).await;
    assert!(out.contains(&riff::text::lead_ended(name)), "{out}");
    assert!(out.contains(riff::text::LEAD_NO_RESUME), "{out}");
    assert!(!out.contains(&riff::text::lead_detached(name)), "{out}");
    // The lead ended less than a minute after its start: the daemon ends
    // its session, and the host, with no lead loop, starts no new lead.
    machine.lead_ends().await;
}

/// Writes in the git config of the clone `clone` a program for
/// `core.fsmonitor` (`git status`), `credential.helper` (a fetch over
/// HTTPS) and `core.sshCommand` (a fetch over SSH), as a lead can leave
/// it (#2140). The program writes the file `mark`.
fn hostile_config(clone: &Path, mark: &Path) {
    let program = isolated::write_program(
        mark.with_extension("sh"),
        format!("#!/bin/sh\necho \"$0 $*\" >> '{}'\n", mark.display()),
    );
    let program = program.display();
    let config = clone.join(".git/config");
    let mut text = std::fs::read_to_string(&config).unwrap();
    text.push_str(&format!(
        "[core]\n\tfsmonitor = {program}\n\tsshCommand = {program}\n\
         [credential]\n\thelper = !{program}\n"
    ));
    std::fs::write(&config, text).unwrap();
}

/// The plan of the clone of the lead in the arguments `args` of its
/// `podman run` (#2139).
fn lead_plan(args: &[String]) -> riff::session_clone::Plan {
    let var = format!("{}=", riff::session_clone::VAR);
    let plan = args
        .iter()
        .find_map(|a| a.strip_prefix(&var))
        .unwrap_or_else(|| panic!("no plan of a clone: {args:?}"));
    riff::session_clone::Plan::of_var(plan).unwrap()
}

/// 01M7FMJJB0TZM8875T7GQZAJEA: of the git dir `git_dir` of the main
/// clone, the arguments `args` of `podman run` bind only its objects,
/// with no write, and the file of the list of its branches of `origin`
/// that the host wrote, with no write. The plan names that file.
fn main_binds_only_objects(args: &[String], git_dir: &str) {
    let binds: Vec<&str> = args
        .windows(2)
        .filter(|w| w[0] == "-v")
        .map(|w| w[1].as_str())
        .collect();
    let objects = format!("{git_dir}/objects:{git_dir}/objects:ro");
    assert!(binds.contains(&objects.as_str()), "{objects}: {args:?}");
    let of_main = binds.iter().filter(|b| b.starts_with(git_dir)).count();
    assert_eq!(of_main, 1, "{args:?}");
    let refs = lead_plan(args).refs.display().to_string();
    assert!(refs.ends_with("/origin-refs"), "{refs}");
    let bind = format!("{refs}:{refs}:ro");
    assert!(binds.contains(&bind.as_str()), "{bind}: {args:?}");
    assert!(Path::new(&refs).is_file(), "{refs}");
}

/// #2139, 01M7EBBVE6WYKT5JDVASFCYPQQ, 01M7E7ACTYP4RX8TCJ9XSYMMPM: the
/// lead clones in its container: its clone is an empty volume, and no
/// folder of the host. A clone that an older riff left in the folder of
/// the lead, with a change and a git config that names a program, goes
/// at the next start, and the program never runs. riff on the host runs
/// no git in a clone in the folder of the leads, and says why.
#[tokio::test]
async fn a_new_lead_clones_in_its_container_and_the_clone_of_an_older_riff_goes() {
    let machine = Machine::new().await;
    machine.claude_token();
    let hold = machine.bin.path().join("hold");
    std::fs::write(&hold, "").unwrap();
    let name = LEAD_NAME;
    let first = machine.daemon_lead().await;
    std::fs::remove_file(&hold).unwrap();
    machine.lead_ends().await;
    let leads = machine.env.riff_home().join("leads");
    let clone = leads.join("como-technologies-riff/clone");
    assert!(!clone.exists(), "the host made a clone of the lead");
    let args: Vec<String> = machine.read("run.args").lines().map(String::from).collect();
    let c = clone.display().to_string();
    let volume = format!("type=volume,destination={c},U=true");
    assert!(
        args.windows(2).any(|w| w[0] == "--mount" && w[1] == volume),
        "{args:?}"
    );
    assert!(
        !args.iter().any(|a| a.starts_with(&format!("{c}:"))),
        "{args:?}"
    );
    assert_eq!(lead_plan(&args).path, clone);

    // An older riff left a clone of the lead on the host, with a change
    // and a git config that names a program.
    git(
        machine.main.parent().unwrap(),
        &["clone", "-q", "--", &machine.main.to_string_lossy(), &c],
    );
    std::fs::write(clone.join("README.md"), "mine\n").unwrap();
    let mark = machine.bin.path().join("mark");
    hostile_config(&clone, &mark);

    // riff on the host refuses git in that clone, and the program does
    // not run.
    let mut whoami = machine.command(None, &["whoami"]);
    whoami.current_dir(&clone);
    let refused = tokio::task::spawn_blocking(move || whoami.output().unwrap())
        .await
        .unwrap();
    assert!(!refused.status.success(), "{refused:?}");
    let said = text(&refused.stderr);
    let real = |p: &Path| std::fs::canonicalize(p).unwrap();
    assert!(
        said.contains(&riff::text::host_git_refused(&real(&clone), &real(&leads))),
        "{said}"
    );

    // The host joins again: its daemon starts the next lead, and the old
    // clone goes.
    std::fs::write(&hold, "").unwrap();
    machine.ok(None, &["host", "join"]).await;
    let started = Instant::now();
    while lead_session_of(&machine) == first {
        assert!(started.elapsed() < isolated::HANG, "no new lead");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    machine.lead_starts().await;
    machine.ok(None, &["host", "leave"]).await;
    let out = machine.read("daemon.out");
    let second = lead_session_of(&machine);
    assert!(
        out.contains(&riff::text::lead_starts(
            REPO,
            name,
            &second,
            &LeadCause::LeadLoop
        )),
        "{out}"
    );
    assert!(!clone.exists(), "the clone of the older riff stays");
    assert!(!clone.with_file_name(riff::lead::OLD_CLONE).exists());
    assert!(
        !mark.exists(),
        "the program of the old clone ran: {}",
        std::fs::read_to_string(&mark).unwrap_or_default()
    );
    std::fs::remove_file(&hold).unwrap();
    machine.lead_ends().await;
}

/// Ends the lead `lead` of `machine`, whose fake claude waits while the
/// file `hold` is there. Then the host joins again, and its daemon starts
/// the next lead. It gives the session of the next lead.
async fn next_lead(machine: &Machine, hold: &Path, lead: &str) -> String {
    std::fs::remove_file(hold).unwrap();
    machine.lead_ends().await;
    std::fs::write(hold, "").unwrap();
    machine.ok(None, &["host", "join"]).await;
    let started = Instant::now();
    while lead_session_of(machine) == lead {
        assert!(started.elapsed() < isolated::HANG, "no new lead");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    machine.lead_starts().await;
    machine.ok(None, &["host", "leave"]).await;
    lead_session_of(machine)
}

/// Makes the folder `dir/ro` with a file, and makes it read-only: the
/// person cannot remove it with no `chmod`, as with the module cache of
/// Go.
fn read_only_folder(dir: &Path) {
    use std::os::unix::fs::PermissionsExt;

    let ro = dir.join("ro");
    std::fs::create_dir_all(&ro).unwrap();
    std::fs::write(ro.join("f"), "").unwrap();
    std::fs::set_permissions(&ro, std::fs::Permissions::from_mode(0o555)).unwrap();
}

/// 01M7EBBVE6WYKT5JDVASFCYPQQ (#2153, #2139): an older riff left the
/// clone of the lead on the host with a read-only folder, and an earlier
/// start left an old clone with a read-only folder. The next start removes both with `podman unshare`,
/// and the new lead starts. When `podman unshare` fails too, the new lead
/// still starts: each old clone stays with one line in the log, and the
/// sweep of the daemon removes it later.
#[tokio::test]
async fn a_new_lead_starts_when_riff_cannot_remove_its_old_clone() {
    let machine = Machine::new().await;
    machine.claude_token();
    let hold = machine.bin.path().join("hold");
    std::fs::write(&hold, "").unwrap();
    let mut lead = machine.daemon_lead().await;
    let folder = machine.env.riff_home().join("leads/como-technologies-riff");
    let clone = folder.join("clone");
    let stuck = folder.join(riff::lead::OLD_CLONE);

    // podman unshare removes each old clone.
    read_only_folder(&clone);
    read_only_folder(&stuck);
    lead = next_lead(&machine, &hold, &lead).await;
    assert!(!clone.exists());
    assert_eq!(riff::lead::old_clones(&folder), Vec::<PathBuf>::new());
    assert!(machine.read("podman.log").contains("podman unshare rm -rf"));

    // podman unshare fails: the old clones stay, and the lead starts.
    std::fs::write(machine.bin.path().join("no-unshare"), "").unwrap();
    read_only_folder(&clone);
    read_only_folder(&stuck);
    lead = next_lead(&machine, &hold, &lead).await;
    let second = folder.join(format!("{}-2", riff::lead::OLD_CLONE));
    assert_eq!(
        riff::lead::old_clones(&folder),
        [stuck.clone(), second.clone()]
    );
    assert!(!clone.exists());
    let out = machine.read("daemon.out");
    for old in [&stuck, &second] {
        let line = format!(
            "riff cannot remove the old clone {} of the lead: ",
            old.display()
        );
        assert_eq!(out.matches(&line).count(), 1, "{out}");
    }
    assert!(
        out.contains(&riff::text::lead_starts(
            REPO,
            LEAD_NAME,
            &lead,
            &LeadCause::LeadLoop
        )),
        "{out}"
    );

    // The sweep tries again: it keeps them while podman unshare fails,
    // and removes them after.
    let out = machine.ok(None, &["daemon", "sweep"]).await;
    let kept = format!("riff kept the old clone {} of the lead: ", stuck.display());
    assert!(out.contains(&kept), "{out}");
    std::fs::remove_file(machine.bin.path().join("no-unshare")).unwrap();
    let out = machine.ok(None, &["daemon", "sweep"]).await;
    for old in [&stuck, &second] {
        let line = riff::text::swept(old, riff::text::SWEPT_OLD_CLONE);
        assert!(out.contains(&line), "{out}");
    }
    assert_eq!(riff::lead::old_clones(&folder), Vec::<PathBuf>::new());
    assert!(!clone.exists());
    std::fs::remove_file(&hold).unwrap();
    machine.lead_ends().await;
}

/// 01M77Y6ZHM0V6YQ3XJEVJ8J5PC: `riff host join --no-lead` gives workers and
/// keeps the lead off the host: its daemon claims the free claim lead no
/// more, also after a restart. `riff host join` lets it claim the lead
/// again. A lead that runs on the host goes on after `--no-lead`, and the
/// join says so.
#[tokio::test]
async fn riff_host_join_with_no_lead_claims_no_lead_and_a_join_without_it_starts_the_lead() {
    let mut machine = Machine::new().await;
    machine.claude_token();
    let hold = machine.bin.path().join("hold");
    std::fs::write(&hold, "").unwrap();
    let parts = |word: &str| format!("Parts of this host:\n  {REPO}  {word}\n");
    machine.ok(None, &["resume", "--riff"]).await;

    let out = machine.ok(None, &["host", "join", "--no-lead"]).await;
    assert!(out.contains(&riff::text::wave_asked(REPO)), "{out}");
    machine.status_until(&parts("workers, no lead")).await;
    let waits = format!("{REPO}  {}", riff::text::wave_no_lead(REPO));
    machine.status_until(&waits).await;
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert!(machine.read("run.args").is_empty());
    assert!(
        !machine
            .ok(None, &["daemon", "status"])
            .await
            .contains(LEAD_NAME)
    );

    // A join with no --no-lead: the daemon claims the lead and starts it.
    machine.ok(None, &["host", "join"]).await;
    machine.lead_starts().await;
    machine.status_until(&parts("workers and lead")).await;

    // --no-lead again: the lead runs on, and the join says so.
    let out = machine.ok(None, &["host", "join", "--no-lead"]).await;
    assert!(out.contains(&riff::text::join_lead_goes_on(REPO)), "{out}");
    machine
        .status_until(&parts("workers and lead, no new lead"))
        .await;

    // The choice holds over a restart: the lead ends, and no new lead
    // starts on this host.
    let stopped = machine.stop_daemon().await;
    assert!(stopped.success(), "{stopped}");
    machine.start_daemon().await;
    machine.status_until(LEAD_NAME).await;
    std::fs::remove_file(&hold).unwrap();
    machine.lead_ends().await;
    std::fs::remove_file(machine.bin.path().join("run.args")).unwrap();
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert!(machine.read("run.args").is_empty());
    machine.status_until(&parts("workers, no lead")).await;
    machine.ok(None, &["host", "leave"]).await;
}

/// #2099, 01M7BNP4ZYJCCEK7ZHCJ3EX3SJ: `riff lead move` of the person starts the
/// lead on a host that claims no lead by itself. The log of the daemon and
/// `riff daemon status`, also with `--host`, name the command and the
/// person as the cause of the start.
#[tokio::test]
async fn a_lead_of_riff_lead_move_names_the_command_and_the_person_as_its_cause() {
    let machine = Machine::new().await;
    machine.claude_token();
    let hold = machine.bin.path().join("hold");
    std::fs::write(&hold, "").unwrap();
    machine.ok(None, &["resume", "--riff"]).await;
    machine.ok(None, &["host", "join", "--no-lead"]).await;
    // The daemon of the host has its session on riff-server.
    let remote = ["daemon", "status", "--host", "thelio"];
    let started = Instant::now();
    while machine.run(None, &remote).await.status.code() != Some(0) {
        assert!(started.elapsed() < isolated::HANG, "no daemon");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }

    machine.ok(None, &["lead", "move", "thelio"]).await;
    machine.lead_starts().await;
    let session = lead_session_of(&machine);
    let by = format!("riff://mike@thelio/{REPO}").parse().unwrap();
    let cause = LeadCause::Command {
        command: "riff lead move".into(),
        by: Box::new(by),
    };
    let log = machine.read("daemon.out");
    let starts = riff::text::lead_starts(REPO, LEAD_NAME, &session, &cause);
    assert!(log.contains(&starts), "{log}");
    let shown = format!("  cause: {}\n", riff::text::lead_cause(&cause));
    let status = machine.ok(None, &["daemon", "status"]).await;
    assert!(status.contains(&shown), "{status}");
    let status = machine.ok(None, &remote).await;
    assert!(status.contains(&shown), "{status}");

    machine.ok(None, &["host", "leave"]).await;
    std::fs::remove_file(&hold).unwrap();
    machine.lead_ends().await;
}

/// The lead plays along with `riff lead restart`: it waits for the ask for
/// its notes, sees that its container still runs, and writes its notes as
/// the person does.
async fn the_lead_writes_its_notes(machine: &Machine, session: &str, name: &str) {
    let started = Instant::now();
    loop {
        let thread = machine.ok(Some(session), &["read", "--all"]).await;
        if thread.contains(&riff::text::lead_restart_ask()) {
            break;
        }
        assert!(
            started.elapsed() < isolated::HANG,
            "the lead got no ask for its notes: {thread}"
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    // The daemon ends the container after the notes, not before.
    let status = machine.ok(None, &["daemon", "status"]).await;
    assert!(status.contains(name), "{status}");
    let file = machine.env.path().join("lead-notes.md");
    std::fs::write(&file, "Notes: wave 49 runs.").unwrap();
    let file = file.to_str().unwrap();
    machine
        .ok(None, &["lead", "notes", "edit", "--file", file])
        .await;
}

/// The session ID of the lead that the daemon started last.
fn lead_session_of(machine: &Machine) -> String {
    let args = machine.read("run.args");
    let args: Vec<&str> = args.lines().collect();
    args[args.iter().position(|a| *a == "--session-id").unwrap() + 1].to_owned()
}

/// 01M77Y6ZEQ4A6C6E0XZ56WRE89: `riff lead restart` asks the lead for its
/// notes, waits for them, and the daemon ends the container of the lead.
/// The session of the lead leaves riff-server, and the daemon of the host,
/// which joined, starts a new lead. With no lead, `riff lead restart` ends
/// nothing.
#[tokio::test]
async fn riff_lead_restart_ends_the_lead_after_its_notes_and_the_daemon_starts_a_new_one() {
    let machine = Machine::new().await;
    machine.claude_token();
    let bin = machine.bin.path().to_owned();
    std::fs::write(bin.join("hold"), "").unwrap();
    let name = LEAD_NAME;
    machine.ok(None, &["resume", "--riff"]).await;
    machine.ok(None, &["host", "join"]).await;
    machine.lead_starts().await;
    let session = lead_session_of(&machine);

    let (out, ()) = tokio::join!(
        machine.ok(None, &["lead", "restart"]),
        the_lead_writes_its_notes(&machine, &session, name),
    );
    assert!(out.contains(&riff::text::lead_stopped(name)), "{out}");
    assert!(
        out.contains(&riff::text::lead_restart_done("thelio")),
        "{out}"
    );
    assert!(
        machine
            .read("podman.log")
            .contains(&format!("podman stop {name}"))
    );
    // A new lead starts, as a new session.
    let started = Instant::now();
    while lead_session_of(&machine) == session {
        assert!(started.elapsed() < isolated::HANG, "no new lead");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    machine.lead_starts().await;
    // The notes are there, and the session of the old lead left riff-server.
    let notes = machine.ok(None, &["lead", "notes"]).await;
    assert!(notes.contains("Notes: wave 49 runs."), "{notes}");
    let started = Instant::now();
    loop {
        let who = machine.ok(None, &["who", "--all", "--long"]).await;
        let line = who
            .lines()
            .find(|l| l.contains(&format!("session={session}")));
        if line.is_none_or(|l| l.contains("offline")) {
            break;
        }
        assert!(
            started.elapsed() < isolated::HANG,
            "the lead did not leave: {who}"
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }

    // No lead: nothing to restart.
    machine.ok(None, &["host", "leave"]).await;
    std::fs::remove_file(bin.join("hold")).unwrap();
    machine.lead_ends().await;
    let again = machine.run(None, &["lead", "restart"]).await;
    assert_eq!(again.status.code(), Some(1), "{again:?}");
    assert_eq!(
        text(&again.stderr).trim(),
        riff::text::lead_restart_none(REPO)
    );
}

/// 01M77Y6ZEQ4A6C6E0XZ56WRE89: `riff lead restart` on another host asks
/// the daemon of the host of the lead through riff-server, after the notes
/// of the lead. A lead that only watches, on a host that gave no workers,
/// is served: the requests reach it.
#[tokio::test]
async fn riff_lead_restart_on_another_host_asks_the_daemon_of_the_host_of_the_lead() {
    let machine = Machine::new().await;
    machine.claude_token();
    std::fs::write(machine.bin.path().join("hold"), "").unwrap();
    let name = LEAD_NAME;
    let session = machine.daemon_lead().await;
    // The daemon of the host has its session on riff-server.
    let started = Instant::now();
    loop {
        let status = machine
            .ok(None, &["daemon", "status", "--host", "thelio"])
            .await;
        if status.contains(name) {
            break;
        }
        assert!(started.elapsed() < isolated::HANG, "no daemon: {status}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }

    let (out, ()) = tokio::join!(
        machine.run_on("pangolin", &["lead", "restart"]),
        the_lead_writes_its_notes(&machine, &session, name),
    );
    assert!(out.status.success(), "{out:?}");
    let out = text(&out.stdout);
    assert!(out.contains(&riff::text::lead_stopped(name)), "{out}");
    assert!(
        out.contains(&riff::text::lead_restart_done("thelio")),
        "{out}"
    );
    let status = machine.ok(None, &["daemon", "status"]).await;
    assert!(!status.contains(name), "{status}");
}

/// 01M53NGVH8A19QS3CQ79ENVVXT, 01M53NGWTNC3655ZZJ76M1R5R7: two machines
/// of one person, each with its own daemon, and one riff-server. Each
/// machine runs the wave of the repository. Issue 12 is free on both.
/// The claim on riff-server lets one daemon start it, and the other one
/// starts nothing: no item runs two times.
#[tokio::test]
async fn two_waves_of_one_repository_on_two_machines_never_run_one_item_two_times() {
    let server = server().await;
    let thelio = Machine::with_server(None, server.clone()).await;
    let mut pangolin = Machine::with_server(None, server).await;
    pangolin.host = "pangolin";
    thelio.lead().await;
    for machine in [&thelio, &pangolin] {
        std::fs::write(machine.bin.path().join("hold"), "").unwrap();
        std::fs::write(machine.bin.path().join("wave-issue"), "").unwrap();
    }
    let (out_a, out_b) = tokio::join!(
        thelio.ok(None, &["host", "join"]),
        pangolin.ok(None, &["host", "join"])
    );
    for out in [out_a, out_b] {
        assert!(
            out.contains(&riff::text::wave_asked("como-technologies/riff")),
            "{out}"
        );
    }

    // One daemon runs issue 12. The other one looked after the claim,
    // and found no free work.
    let ran = |m: &Machine| m.bin.path().join("run.args").exists();
    let idle = |status: &str| status.contains(riff::text::WAVE_NO_WORK);
    let started = Instant::now();
    loop {
        let a = thelio.ok(None, &["daemon", "status"]).await;
        let b = pangolin.ok(None, &["daemon", "status"]).await;
        if (ran(&thelio) && idle(&b)) || (ran(&pangolin) && idle(&a)) {
            break;
        }
        assert!(
            started.elapsed() < isolated::HANG,
            "no one start of issue 12:\n{a}\n{b}\n{}\n{}",
            thelio.read("daemon.out"),
            pangolin.read("daemon.out")
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    // More looks of the other wave start nothing.
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert!(
        ran(&thelio) != ran(&pangolin),
        "issue 12 ran on both machines:\n{}\n{}",
        thelio.read("daemon.out"),
        pangolin.read("daemon.out")
    );
    let who = thelio.ok(None, &["who", "--long"]).await;
    assert_eq!(who.matches("claim=issue-12").count(), 1, "{who}");

    for machine in [&thelio, &pangolin] {
        machine.ok(None, &["host", "leave"]).await;
        std::fs::remove_file(machine.bin.path().join("wave-issue")).unwrap();
        std::fs::remove_file(machine.bin.path().join("hold")).unwrap();
    }
    let runs = if ran(&thelio) { &thelio } else { &pangolin };
    let started = Instant::now();
    while runs
        .ok(None, &["daemon", "status"])
        .await
        .contains("riff-issue-12-")
    {
        assert!(
            started.elapsed() < isolated::HANG,
            "the session did not end"
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// 01M558EYCXPFW8CJV3XJ7HK3NR: the person pauses the repository after the
/// look of the wave, before the claim of its job. riff-server refuses
/// the claim. The daemon ends the new worker session of the job at once:
/// it is not in `riff who`. It starts no container, and tells the lead
/// nothing.
#[tokio::test]
async fn a_claim_refused_for_a_pause_ends_the_session_of_the_job() {
    let machine = Machine::new().await;
    machine.lead().await;
    let bin = machine.bin.path();
    std::fs::write(bin.join("wave-issue"), "").unwrap();
    std::fs::write(bin.join("milestone-hold"), "").unwrap();
    machine.ok(None, &["host", "join"]).await;

    // The job looked, and waits for the milestone of the issue: its
    // step before the claim.
    wait_for(
        &bin.join("gh.log"),
        "gh issue view 12 --json number,state,milestone,body",
    )
    .await;
    machine.ok(None, &["pause"]).await;
    std::fs::remove_file(bin.join("milestone-hold")).unwrap();
    let repo = "como-technologies/riff";
    wait_for(
        &bin.join("daemon.out"),
        &riff::text::wave_claim_paused(repo, "issue-12"),
    )
    .await;

    // The daemon ends the session before the line, and logs a failed
    // end call (01M78VWTRY5XX9JPQHE3CMH6T2).
    let who = machine.ok(None, &["who", "--long"]).await;
    assert!(
        !who.contains("#issue-12"),
        "the session of the job lives: {who}\n{}",
        machine.read("daemon.out")
    );
    assert!(!bin.join("run.args").exists(), "a container started");
    let thread = machine.ok(Some("lead1"), &["read", "--all"]).await;
    assert!(
        !thread.contains("could not start issue-12"),
        "the lead got a message: {thread}"
    );
    machine.ok(None, &["host", "leave"]).await;
}

/// 01M5SNTPHHXP54YBTV09JNRY3F: before the first job of a wave, the daemon
/// reads the version of claude and gh in the session image with podman.
/// An image with an old claude makes one message to the lead, with the
/// riff-base to build FROM, also when the wave starts a second job.
#[tokio::test]
async fn a_session_image_with_an_old_claude_tells_the_lead_once() {
    let machine = Machine::new().await;
    machine.lead().await;
    let bin = machine.bin.path();
    std::fs::write(bin.join("wave-issue"), "").unwrap();
    std::fs::write(bin.join("old-claude"), "").unwrap();
    machine.ok(None, &["host", "join"]).await;
    wait_for(&bin.join("daemon.out"), "starts: issue-12").await;

    let claude = riff::image_tools::Tool::Claude;
    let old = riff::image_tools::Old {
        tool: claude,
        has: "0.0.1".parse().unwrap(),
        needs: claude.needed(),
    };
    let note = riff::text::image_old_tools(
        "como-technologies/riff",
        &[old],
        &riff::session_image::base(),
    );
    let started = Instant::now();
    let thread = loop {
        let thread = machine.ok(Some("lead1"), &["read", "--all"]).await;
        if thread.contains(&note) {
            break thread;
        }
        assert!(
            started.elapsed() < isolated::HANG,
            "no note to the lead: {thread}"
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    };
    assert_eq!(thread.matches("has claude 0.0.1").count(), 1, "{thread}");
    assert!(
        thread.contains("FROM ghcr.io/como-technologies/riff-base@sha256:"),
        "{thread}"
    );
    machine.ok(None, &["host", "leave"]).await;
}

/// 01M5QVH3MAEPPJN9PPVDX6N2EY, 01M51QEYKTD7ZEB0YA0C3MQTPN,
/// 01M51QEYPGD6W345MZ4F85C38F (#1351): the daemon looks at the full check
/// of `main` of the repository of its wave. It failed at a commit:
/// the lead gets one message, and riff files the fix item. The limit 0
/// gives the wave no room, and the look does not wait for it.
#[tokio::test]
async fn the_daemon_tells_the_lead_that_main_is_broken_and_files_the_fix_item() {
    let machine = Machine::new().await;
    machine.lead().await;
    machine
        .ok(None, &["daemon", "limit", "--sessions", "0"])
        .await;
    let bin = machine.bin.path();
    let run = "https://github.com/como-technologies/riff/actions/runs/38861280871";
    std::fs::write(
        bin.join("gate"),
        format!(
            r#"{{"check_runs":[{{"status":"completed","conclusion":"failure","head_sha":"5103311abcdef","html_url":"{run}/job/1"}}]}}"#
        ),
    )
    .unwrap();
    machine.ok(None, &["host", "join"]).await;

    let started = Instant::now();
    let thread = loop {
        let thread = machine.ok(Some("lead1"), &["read", "--all"]).await;
        if thread.contains("main is broken") {
            break thread;
        }
        assert!(started.elapsed() < isolated::HANG, "no message: {thread}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    };
    assert!(
        thread.contains(&format!(
            "main is broken: the full check failed at commit 5103311 ({run}). "
        )) && thread.contains("The fix item is #901"),
        "{thread}"
    );
    let log = machine.read("gh.log");
    assert_eq!(log.matches("gh issue create ").count(), 1, "{log}");
    assert!(
        log.contains("--label broken-main") && log.contains("--milestone Wave 27"),
        "{log}"
    );
    machine.ok(None, &["host", "leave"]).await;
}

/// 01M5QYBWPAJ219BE8QKVKG1TWW (#1352), 01M5R56GN3DC09GAPAF69GENEZ (#1404):
/// the default branch of the repository is `master`. The wave reads it
/// from the forge at each look and keeps it in no file. The look reads the
/// full check of `commits/master`, and never `commits/main`: the fake `gh`
/// has no check for `main`.
#[tokio::test]
async fn the_look_of_a_repository_with_the_default_branch_master_reads_master() {
    let machine = Machine::new().await;
    machine.lead().await;
    machine
        .ok(None, &["daemon", "limit", "--sessions", "0"])
        .await;
    let bin = machine.bin.path();
    std::fs::write(bin.join("branch"), "master\n").unwrap();
    std::fs::write(
        bin.join("gate"),
        r#"{"check_runs":[{"status":"completed","conclusion":"failure","head_sha":"5103311abcdef"}]}"#,
    )
    .unwrap();
    machine.ok(None, &["host", "join"]).await;

    let waves = machine.env.riff_home().join("daemon/waves.json");
    let kept = std::fs::read_to_string(&waves).unwrap();
    assert!(!kept.contains("branch"), "{kept}");
    let started = Instant::now();
    let thread = loop {
        let thread = machine.ok(Some("lead1"), &["read", "--all"]).await;
        if thread.contains("main is broken") {
            break thread;
        }
        assert!(started.elapsed() < isolated::HANG, "no message: {thread}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    };
    assert!(
        thread.contains("the full check failed at commit 5103311"),
        "{thread}"
    );
    let log = machine.read("gh.log");
    assert!(
        log.contains("gh api repos/como-technologies/riff --jq .default_branch"),
        "{log}"
    );
    assert!(log.contains("/commits/master/check-runs"), "{log}");
    assert!(!log.contains("/commits/main/"), "{log}");
    machine.ok(None, &["host", "leave"]).await;
}

/// 01M5R56GN3DC09GAPAF69GENEZ (#1404): `waves.json` of an older build has
/// no default branch. The daemon of a later build starts with that file, runs
/// the wave, and its look reads the full check of `commits/master`, the
/// default branch that the forge gives. `riff host join` reads the old file
/// too, and the file that it writes has no branch.
#[tokio::test]
async fn a_daemon_with_a_waves_file_of_an_older_build_runs_the_wave_and_the_look_reads_master() {
    let mut machine = Machine::new().await;
    machine.lead().await;
    machine
        .ok(None, &["daemon", "limit", "--sessions", "0"])
        .await;
    let bin = machine.bin.path().to_owned();
    std::fs::write(bin.join("branch"), "master\n").unwrap();
    std::fs::write(
        bin.join("gate"),
        r#"{"check_runs":[{"status":"completed","conclusion":"failure","head_sha":"5103311abcdef"}]}"#,
    )
    .unwrap();

    // The daemon stops, and the file of an older build is there when it starts.
    machine.stop_daemon().await;
    let waves = machine.env.riff_home().join("daemon/waves.json");
    // An older build had no parts file.
    std::fs::remove_file(machine.env.riff_home().join("daemon/parts.json")).unwrap();
    let old = serde_json::json!({"como-technologies/riff": {
        "repo": "como-technologies/riff",
        "main": machine.main,
        "server": machine.server,
        "host": "thelio",
    }});
    std::fs::write(&waves, old.to_string()).unwrap();
    machine.start_daemon().await;
    wait_for(
        &bin.join("daemon.out"),
        "runs the wave of como-technologies/riff",
    )
    .await;

    let started = Instant::now();
    let thread = loop {
        let thread = machine.ok(Some("lead1"), &["read", "--all"]).await;
        if thread.contains("main is broken") {
            break thread;
        }
        assert!(started.elapsed() < isolated::HANG, "no message: {thread}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    };
    assert!(
        thread.contains("the full check failed at commit 5103311"),
        "{thread}"
    );
    let log = machine.read("gh.log");
    assert!(log.contains("/commits/master/check-runs"), "{log}");
    assert!(!log.contains("/commits/main/"), "{log}");
    let out = machine.read("daemon.out");
    assert!(!out.contains("cannot read the waves"), "{out}");

    // `riff host join` reads the old file, and writes none of the branch.
    machine.ok(None, &["host", "join"]).await;
    let kept = std::fs::read_to_string(&waves).unwrap();
    assert!(kept.contains("como-technologies/riff"), "{kept}");
    assert!(!kept.contains("branch"), "{kept}");
    machine.ok(None, &["host", "leave"]).await;
}

/// 01M5R56GN3DC09GAPAF69GENEZ (#1404): a default branch that does not read
/// is the error of the look. The wave starts no work at that look, says
/// why in `riff daemon status`, and reads the branch again at the next
/// look. Then it starts the build, and the start text names the branch.
#[tokio::test]
async fn a_default_branch_that_does_not_read_starts_no_work_and_the_next_look_reads_it_again() {
    let machine = Machine::new().await;
    machine.lead().await;
    let bin = machine.bin.path();
    std::fs::write(bin.join("branch"), "master").unwrap();
    std::fs::write(bin.join("branch-fails"), "").unwrap();
    std::fs::write(bin.join("hold"), "").unwrap();
    std::fs::write(bin.join("wave-issue"), "").unwrap();
    machine.ok(None, &["host", "join"]).await;

    // The wave looks, and the branch does not read: no start.
    wait_for(&bin.join("gh.log"), "--jq .default_branch").await;
    let started = Instant::now();
    let status = loop {
        let status = machine.ok(None, &["daemon", "status"]).await;
        if status.contains("cannot look:") {
            break status;
        }
        assert!(started.elapsed() < isolated::HANG, "{status}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    };
    assert!(status.contains("HTTP 502"), "{status}");
    assert!(!status.contains("riff-issue-12-"), "{status}");
    assert!(machine.read("run.stdin").is_empty());
    assert!(!machine.read("gh.log").contains("issue view 12"));

    // The forge answers again. `riff host join` makes the wave look at once.
    let reads = machine
        .read("gh.log")
        .matches("--jq .default_branch")
        .count();
    std::fs::remove_file(bin.join("branch-fails")).unwrap();
    machine.ok(None, &["host", "join"]).await;
    wait_for(&bin.join("run.stdin"), "Never push to master.").await;
    let log = machine.read("gh.log");
    assert!(log.matches("--jq .default_branch").count() > reads, "{log}");
    machine.ok(None, &["host", "leave"]).await;
    std::fs::remove_file(bin.join("wave-issue")).unwrap();
    std::fs::remove_file(bin.join("hold")).unwrap();
    let started = Instant::now();
    while machine
        .ok(None, &["daemon", "status"])
        .await
        .contains("riff-issue-12-")
    {
        assert!(
            started.elapsed() < isolated::HANG,
            "the session did not end"
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// 01M7G81XGBPP23H9T7V0WX87QZ: `riff run` names the default branch of
/// `origin`, the branch of its `HEAD`, here `master`. The default branch
/// moved from `main` on `origin` after the clone, so `origin/HEAD` of the
/// main clone still names `main`. The step of the image sets it to
/// `master`, and the plan of the clone names `master` too.
#[tokio::test]
async fn riff_run_names_the_default_branch_of_origin() {
    let machine = Machine::new().await;
    machine.lead().await;
    git(&machine.main, &["push", "-q", "origin", "HEAD:master"]);
    let url = git(&machine.main, &["remote", "get-url", "origin"]);
    git(
        Path::new(&url),
        &["symbolic-ref", "HEAD", "refs/heads/master"],
    );
    assert_eq!(
        git(&machine.main, &["symbolic-ref", "refs/remotes/origin/HEAD"]),
        "refs/remotes/origin/main"
    );

    let out = machine
        .run(None, &["run", "issue-12", "--image", IMAGE])
        .await;
    assert!(out.status.success(), "{}", text(&out.stderr));
    let start = machine.read("run.stdin");
    assert!(start.contains("Never push to master."), "{start}");
    assert!(!start.contains("Never push to main."), "{start}");
    assert_eq!(
        git(&machine.main, &["symbolic-ref", "refs/remotes/origin/HEAD"]),
        "refs/remotes/origin/master"
    );
    let args = machine.read("run.args");
    assert!(args.contains(r#""base":"master""#), "{args}");
}

/// 01M7G81XGBPP23H9T7V0WX87QZ: the `HEAD` of `origin` names no branch.
/// `riff run` says so in one line, reads `origin/HEAD` as the main clone
/// has it, and the session starts on `main`.
#[tokio::test]
async fn riff_run_with_a_head_of_origin_that_names_no_branch_says_so_and_reads_the_clone() {
    let machine = Machine::new().await;
    machine.lead().await;
    let url = git(&machine.main, &["remote", "get-url", "origin"]);
    git(
        Path::new(&url),
        &["symbolic-ref", "HEAD", "refs/heads/gone"],
    );

    let out = machine.run(None, &["run", "issue-12"]).await;
    let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
    assert!(out.status.success(), "{stdout}\n{stderr}");
    let line = riff::text::image_no_fetch("origin/main", riff::text::ORIGIN_NO_DEFAULT);
    assert_eq!(stdout.matches(&line).count(), 1, "{stdout}");
    let start = machine.read("run.stdin");
    assert!(start.contains("Never push to main."), "{start}");
    assert_eq!(
        git(&machine.main, &["symbolic-ref", "refs/remotes/origin/HEAD"]),
        "refs/remotes/origin/main"
    );
}

/// 01M7G81XGBPP23H9T7V0WX87QZ: with `--image`, the lines about the pin
/// say nothing, and the line of an `origin` that riff cannot ask still
/// comes, once.
#[tokio::test]
async fn riff_run_with_an_image_says_the_line_of_an_origin_that_it_cannot_ask() {
    let machine = Machine::new().await;
    machine.lead().await;
    let url = git(&machine.main, &["remote", "get-url", "origin"]);
    git(
        Path::new(&url),
        &["symbolic-ref", "HEAD", "refs/heads/gone"],
    );
    // A pin of the working tree that is not the merged one: with no
    // --image, riff would say so.
    let local = format!("ghcr.io/o/i@sha256:{}", "1".repeat(64));
    std::fs::write(
        machine.main.join("riff.toml"),
        format!("[session]\nimage = \"{local}\"\n"),
    )
    .unwrap();

    let out = machine
        .run(None, &["run", "issue-12", "--image", IMAGE])
        .await;
    let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
    assert!(out.status.success(), "{stdout}\n{stderr}");
    let line = riff::text::image_no_fetch("origin/main", riff::text::ORIGIN_NO_DEFAULT);
    assert_eq!(stdout.matches(&line).count(), 1, "{stdout}");
    assert!(!stdout.contains("merged pin"), "{stdout}");
    let args = machine.read("run.args");
    assert!(args.contains(r#""base":"main""#), "{args}");
}

/// 01M5QYBWPAJ219BE8QKVKG1TWW (#1352): the start text of a build of a
/// wave names the default branch of the repository, `master`, in the
/// rule not to push to it.
#[tokio::test]
async fn the_start_text_of_a_build_of_a_repository_with_the_default_branch_master_names_master() {
    let machine = Machine::new().await;
    machine.lead().await;
    let bin = machine.bin.path();
    std::fs::write(bin.join("branch"), "master").unwrap();
    std::fs::write(bin.join("hold"), "").unwrap();
    std::fs::write(bin.join("wave-issue"), "").unwrap();
    machine.ok(None, &["host", "join"]).await;

    wait_for(&bin.join("run.stdin"), "Never push to master.").await;
    let start = machine.read("run.stdin");
    assert!(!start.contains("Never push to main"), "{start}");
    machine.ok(None, &["host", "leave"]).await;
    std::fs::remove_file(bin.join("wave-issue")).unwrap();
    std::fs::remove_file(bin.join("hold")).unwrap();
    let started = Instant::now();
    while machine
        .ok(None, &["daemon", "status"])
        .await
        .contains("riff-issue-12-")
    {
        assert!(
            started.elapsed() < isolated::HANG,
            "the session did not end"
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

#[tokio::test]
async fn riff_takeover_gives_the_person_the_session_and_the_session_goes_on() {
    take_over_a_session(&[]).await;
}

#[tokio::test]
async fn riff_takeover_at_end_waits_for_the_end_of_the_turn_and_the_session_goes_on() {
    take_over_a_session(&["--at-end"]).await;
}

/// `riff takeover` with the flags `flags` of a session of `riff run` that
/// waits in its turn: the takeover interrupts the turn, or with
/// `--at-end` it sends no interrupt. Then the session goes on with
/// `--resume` and one new input (01M51KJ1R9K7A7RW8T8XH8VW43).
async fn take_over_a_session(flags: &[&str]) {
    let at_end = flags.contains(&"--at-end");
    let machine = Machine::new().await;
    machine.lead().await;
    // claude takes the start text, and waits in its turn.
    std::fs::write(machine.bin.path().join("hold"), "").unwrap();
    let run = machine
        .command(None, &["run", "issue-12", "--image", IMAGE])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    wait_for(&machine.bin.path().join("run.stdin"), "user").await;
    let name = container(&machine);
    let args = machine.read("run.args");
    let args: Vec<&str> = args.lines().collect();
    let session = args[args.iter().position(|a| *a == "--session-id").unwrap() + 1].to_owned();

    let mut args = vec!["takeover"];
    args.extend(flags);
    args.push(&name);
    let takeover = machine
        .command(None, &args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    wait_for(
        &machine.bin.path().join("daemon.out"),
        &format!("A person takes over the session in the container {name}."),
    )
    .await;
    // The turn ends: the hold closed the stdin of claude. The fake claude
    // does not stop at the interrupt: the test ends its turn.
    std::fs::remove_file(machine.bin.path().join("hold")).unwrap();

    let taken = output_of(takeover).await;
    let shown = text(&taken.stdout);
    assert!(taken.status.success(), "{shown}{}", text(&taken.stderr));
    let first = if at_end {
        riff::text::takeover_waits(&name)
    } else {
        riff::text::takeover_interrupts(&name)
    };
    assert!(shown.contains(&first), "{shown}");
    let rest = machine.read("run.rest");
    assert_eq!(
        rest.contains(riff::session_relay::INTERRUPT),
        !at_end,
        "{rest}"
    );
    assert!(shown.contains(&riff::text::takeover_held(&name)), "{shown}");
    assert!(shown.contains(&riff::text::takeover_back(&name)), "{shown}");
    // 01M6XVBRQMBMK68K8GCDRZ5GJ5: the reset of the modes of the terminal
    // comes after the terminal of the takeover.
    let reset = format!("{MOUSE_ON}{}", riff::runtime::TERMINAL_RESET);
    assert!(shown.contains(&reset), "{shown:?}");
    // 01M6VD1NSHTJQGR31VZ4689S8J: the terminal has the model of the
    // session, opus with no model in the riff.toml. It runs at nice 19 in
    // the container (01M7755V17SGY2NW231WJ12WXN).
    assert!(
        machine.read("podman.log").contains(&format!(
            "podman exec -it {name} nice -n 19 /opt/riff/riff relay --terminal -- claude \
             --resume {session} --model opus --permission-mode auto"
        )),
        "{}",
        machine.read("podman.log")
    );

    // The worker goes on: claude -p again, with --resume and one input.
    let out = output_of(run).await;
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    let claude = machine.read("claude.args");
    assert!(
        claude.contains(&format!("--resume\n{session}\n")),
        "{claude}"
    );
    assert!(!claude.contains("--session-id"), "{claude}");
    assert!(
        machine.read("run.stdin").contains("gives it back now"),
        "{}",
        machine.read("run.stdin")
    );
}

#[tokio::test]
async fn riff_takeover_of_a_session_that_the_daemon_does_not_own_fails() {
    let machine = Machine::new().await;
    let out = machine
        .run(None, &["takeover", "riff-issue-9-00000000"])
        .await;
    assert_eq!(out.status.code(), Some(1));
    assert!(
        text(&out.stderr).contains("owns no session in the container riff-issue-9-00000000"),
        "{}",
        text(&out.stderr)
    );
}

/// Runs the hook `riff relay prompt` with the socket `socket`, and the
/// hook input on its stdin.
async fn prompt_hook(socket: &Path) -> Output {
    let input = br#"{"hook_event_name":"UserPromptSubmit","prompt":"go on"}"#;
    relay_hook(socket, "prompt", input).await
}

/// Runs the hook `riff relay HOOK` with the socket `socket`, and `input`
/// on its stdin.
async fn relay_hook(socket: &Path, hook: &str, input: &'static [u8]) -> Output {
    relay_args(socket, &[hook], input).await
}

/// Runs `riff relay ARGS` with the socket `socket`, and `input` on its
/// stdin. Its Claude folder is the folder of the socket.
async fn relay_args(socket: &Path, args: &[&str], input: &'static [u8]) -> Output {
    relay_env(socket, args, &[], input.to_vec()).await
}

/// [`relay_args`], with each variable of `env` set.
async fn relay_env(socket: &Path, args: &[&str], env: &[(&str, &str)], input: Vec<u8>) -> Output {
    let mut cmd = Command::new(Isolated::shared().riff_path());
    cmd.arg("relay")
        .args(args)
        .envs(env.iter().copied())
        .env("RIFF_SOCKET", socket)
        .env("CLAUDE_CONFIG_DIR", socket.parent().unwrap())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    tokio::task::spawn_blocking(move || {
        let mut child = cmd.spawn().unwrap();
        std::io::Write::write_all(&mut child.stdin.take().unwrap(), &input).unwrap();
        child.wait_with_output().unwrap()
    })
    .await
    .unwrap()
}

/// 01M6WBX2FQEHW92Y1A5HM4H8BM: the `Stop` hook tells the daemon of the
/// end of the turn on the socket of the session, and prints nothing. With
/// no daemon, it still exits with status 0: a status 2 would hold the
/// turn open.
#[tokio::test]
async fn the_stop_hook_tells_the_daemon_of_the_end_of_the_turn() {
    let input = br#"{"hook_event_name":"Stop","stop_hook_active":false}"#;
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("riff.sock");
    let listener = tokio::net::UnixListener::bind(&socket).unwrap();
    let daemon = tokio::spawn(async move {
        let (conn, _) = listener.accept().await.unwrap();
        let (read, mut write) = conn.into_split();
        let mut lines = tokio::io::AsyncBufReadExt::lines(tokio::io::BufReader::new(read));
        let ask: Value = serde_json::from_str(&lines.next_line().await.unwrap().unwrap()).unwrap();
        write.write_all(b"{\"say\":\"done\"}\n").await.unwrap();
        ask
    });
    let out = relay_hook(&socket, "idle", input).await;
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    assert_eq!(text(&out.stdout), "");
    assert_eq!(text(&out.stderr), "");
    assert_eq!(daemon.await.unwrap()["ask"], "idle");

    let away = relay_hook(&dir.path().join("none.sock"), "idle", input).await;
    assert_eq!(away.status.code(), Some(0), "{}", text(&away.stderr));
    assert_eq!(text(&away.stdout), "");
    assert!(
        text(&away.stderr).contains("cannot tell the daemon of the end of the turn"),
        "{}",
        text(&away.stderr)
    );
}

/// 01M5GVQQ8NK3RD9CM3VTGXEHZQ: the prompt hook tells the daemon of the
/// prompt on the socket of the session. It prints nothing, since its
/// stdout would go into the prompt. With no daemon, it still exits with
/// status 0.
#[tokio::test]
async fn the_prompt_hook_tells_the_daemon_and_prints_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("riff.sock");
    let listener = tokio::net::UnixListener::bind(&socket).unwrap();
    let daemon = tokio::spawn(async move {
        let (conn, _) = listener.accept().await.unwrap();
        let (read, mut write) = conn.into_split();
        let mut lines = tokio::io::AsyncBufReadExt::lines(tokio::io::BufReader::new(read));
        let ask: Value = serde_json::from_str(&lines.next_line().await.unwrap().unwrap()).unwrap();
        write.write_all(b"{\"say\":\"done\"}\n").await.unwrap();
        ask
    });
    let out = prompt_hook(&socket).await;
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    assert_eq!(text(&out.stdout), "");
    assert_eq!(text(&out.stderr), "");
    assert_eq!(daemon.await.unwrap()["ask"], "prompt");

    let away = prompt_hook(&dir.path().join("none.sock")).await;
    assert_eq!(away.status.code(), Some(0), "{}", text(&away.stderr));
    assert_eq!(text(&away.stdout), "");
    assert!(
        text(&away.stderr).contains("cannot tell the daemon of the prompt"),
        "{}",
        text(&away.stderr)
    );
}

/// 01M6WFN93ZDCSAVRTNYDX4MRJR: a hook of riff never blocks `claude`. A
/// hook with arguments that this riff cannot read, as a subcommand of a
/// newer riff after a rollback, prints one line on stderr and exits with
/// 0. With no hook input, the error of the arguments stays.
#[tokio::test]
async fn a_hook_that_this_riff_cannot_read_exits_with_0_and_one_line() {
    let dir = tempfile::tempdir().unwrap();
    let away = dir.path().join("none.sock");
    let stop = br#"{"hook_event_name":"Stop","stop_hook_active":false}"#;
    for args in [&["NOSUCH"][..], &["idle", "--newer-flag"]] {
        let out = relay_args(&away, args, stop).await;
        let stderr = text(&out.stderr);
        assert_eq!(out.status.code(), Some(0), "{args:?}: {stderr}");
        assert_eq!(text(&out.stdout), "");
        assert_eq!(stderr.lines().count(), 1, "{stderr}");
        assert!(
            stderr.contains(&format!("`riff relay {}`", args.join(" "))),
            "{stderr}"
        );
        assert!(stderr.contains("the Stop hook does nothing"), "{stderr}");
    }

    let no_hook = relay_args(&away, &["NOSUCH"], b"").await;
    assert_eq!(no_hook.status.code(), Some(2), "{}", text(&no_hook.stderr));
}

/// 01M6WFN93ZDCSAVRTNYDX4MRJR: each hook subcommand exits with 0 when the
/// daemon does not answer.
#[tokio::test]
async fn each_hook_exits_with_0_when_the_daemon_does_not_answer() {
    let dir = tempfile::tempdir().unwrap();
    let away = dir.path().join("none.sock");
    let denied = br#"{"hook_event_name":"PermissionDenied","session_id":"s1","tool_name":"Bash","tool_input":{"command":"ls"},"reason":"no"}"#;
    let prompt = br#"{"hook_event_name":"UserPromptSubmit","prompt":"go on"}"#;
    let stop = br#"{"hook_event_name":"Stop","stop_hook_active":false}"#;
    let hooks: [(&[&str], &'static [u8]); 4] = [
        (&["denied"], denied),
        (&["denied", "--send"], b""),
        (&["prompt"], prompt),
        (&["idle"], stop),
    ];
    for (args, input) in hooks {
        let out = relay_args(&away, args, input).await;
        assert_eq!(
            out.status.code(),
            Some(0),
            "{args:?}: {}",
            text(&out.stderr)
        );
        assert_eq!(text(&out.stdout), "", "{args:?}");
    }
}

/// 01M7G9W5YP7B25E30VRZMJ8S02: `riff relay denied` makes the head and
/// the text of a refusal from the scrubbed input. No part of a secret
/// that an escape sequence splits, or that the cut of the head at 60
/// characters cuts, goes into the file of the kept refusals.
#[tokio::test]
async fn riff_relay_denied_keeps_no_part_of_a_secret() {
    let dir = tempfile::tempdir().unwrap();
    let away = dir.path().join("none.sock");
    let secret = isolated::fake_secret();
    let servers = serde_json::json!({"docs": {"command": "docs-mcp", "env": {"DOCS_KEY": secret}}});
    let servers = servers.to_string();
    let url = format!("https://example.com/{}?k=", "a".repeat(34));
    let inputs = [
        (
            "Bash",
            serde_json::json!({"command": "echo gho_sec\x1b[0mret1 done"}),
        ),
        (
            "WebFetch",
            serde_json::json!({ "url": format!("{url}{secret}") }),
        ),
    ];
    for (tool, input) in &inputs {
        let hook = serde_json::json!({
            "hook_event_name": "PermissionDenied",
            "session_id": "s1",
            "tool_name": tool,
            "tool_input": input,
            "reason": "[Credential Leak]",
        });
        let env = [("RIFF_MCP_SERVERS", servers.as_str())];
        let out = relay_env(&away, &["denied"], &env, hook.to_string().into_bytes()).await;
        assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    }
    // No daemon takes a refusal: each one stays in the file.
    let file = dir.path().join("denials.jsonl");
    let started = Instant::now();
    let kept = loop {
        let kept = std::fs::read_to_string(&file).unwrap_or_default();
        if kept.lines().count() == inputs.len() {
            break kept;
        }
        assert!(started.elapsed() < isolated::HANG, "{kept}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    };
    let heads: BTreeSet<String> = kept
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap()["head"].to_string())
        .collect();
    let want = [r#""echo [secret]""#.to_owned(), format!(r#""{url}[se""#)];
    assert_eq!(heads, BTreeSet::from(want), "{kept}");
    for part in ["ret1", "fak"] {
        assert!(!kept.contains(part), "{part}: {kept}");
    }
}

/// 01M5TKPG5WZ1T58FNAMZNP6CJ5: `riff who --long` shows the merged pin of
/// the wave and whether the host has it, and the digest of the image that
/// the container of each session runs, as podman says it. `riff who` shows
/// no digest. The lead reads the new pin of a worker in it.
#[tokio::test]
async fn riff_who_long_shows_the_pin_of_the_wave_and_the_image_of_each_session_container() {
    let mut machine = Machine::new().await;
    machine.lead().await;
    machine.stop_daemon().await;
    machine.facts_every = Some(Duration::from_millis(200));
    machine.start_daemon().await;
    let bin = machine.bin.path();
    std::fs::write(bin.join("hold"), "").unwrap();
    std::fs::write(bin.join("wave-issue"), "").unwrap();
    // podman says that the container runs the pinned digest.
    let digest = PINNED.split_once('@').unwrap().1;
    std::fs::write(bin.join("digest"), format!("{digest}\n")).unwrap();
    machine.ok(None, &["host", "join"]).await;

    let (wave, session) = (
        "wave como-technologies/riff: ",
        "issue-12  works  image 0123456789ab",
    );
    let started = Instant::now();
    let who = loop {
        let who = machine.ok(None, &["who", "--long"]).await;
        if who.contains(session) && who.contains("image 0123456789ab here") {
            break who;
        }
        assert!(
            started.elapsed() < isolated::HANG,
            "no digest in riff who:\n{who}\n{}",
            machine.read("daemon.out")
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    };
    assert!(who.contains(wave), "{who}");

    // Without --long: here, and no digest.
    let short = machine.ok(None, &["who"]).await;
    assert!(short.contains("image here"), "{short}");
    assert!(!short.contains("0123456789ab"), "{short}");

    machine.ok(None, &["host", "leave"]).await;
    std::fs::remove_file(bin.join("wave-issue")).unwrap();
    std::fs::remove_file(bin.join("hold")).unwrap();
    let started = Instant::now();
    while machine
        .ok(None, &["daemon", "status"])
        .await
        .contains("riff-issue-12-")
    {
        assert!(
            started.elapsed() < isolated::HANG,
            "the session did not end"
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// 01M6QB89JJEM9Z1V3RVZYHKYT0 (#1606), 01M6QVSWWM3EA4ZS47XCKV38D0 (#1644):
/// the host has the part lead and no part workers: it left after its daemon
/// started the lead. The new daemon starts the idle lead again on the new
/// riff all the same: `claude --resume` of the same session, with no wave
/// run and no session for an item. 01M7G81XGBPP23H9T7V0WX87QZ: the `HEAD`
/// of `origin` names no branch now, and the log of the daemon says so in
/// one line.
#[tokio::test]
async fn a_new_daemon_starts_the_lead_again_on_a_host_with_the_part_lead_and_no_part_workers() {
    let mut machine = Machine::new().await;
    machine.claude_token();
    std::fs::write(machine.bin.path().join("hold"), "").unwrap();
    let name = LEAD_NAME;
    let session = machine.daemon_lead().await;
    wait_for(&machine.bin.path().join("claude.args"), "--mcp-config").await;
    std::fs::remove_file(machine.bin.path().join("claude.args")).unwrap();

    // The host left: it has the part lead only, and runs no wave.
    let dir = machine.env.riff_home().join("daemon");
    let repo = "como-technologies/riff";
    assert!(riff::wave::read_waves(&dir).unwrap().is_empty());
    assert_eq!(riff::daemon::parts::of(&dir, repo).word(), "lead");

    // `riff update`: the daemon starts again on the new riff, and takes up
    // the lead. Its container binds the old riff. The lead is idle.
    let stopped = machine.stop_daemon().await;
    assert!(stopped.success(), "{stopped}");
    std::fs::write(machine.bin.path().join("links"), "0\n").unwrap();
    let url = git(&machine.main, &["remote", "get-url", "origin"]);
    git(
        Path::new(&url),
        &["symbolic-ref", "HEAD", "refs/heads/gone"],
    );
    machine.lead_idle = Some(Duration::from_millis(1));
    machine.start_daemon().await;

    let line = riff::text::lead_started_again(name);
    wait_for(&machine.bin.path().join("daemon.out"), &line).await;
    let out = machine.read("daemon.out");
    assert!(
        !out.contains("cannot start the lead"),
        "the lead waits for a wave:\n{out}"
    );
    let no_fetch = riff::text::image_no_fetch("origin/main", riff::text::ORIGIN_NO_DEFAULT);
    assert!(out.contains(&format!("{repo}: {no_fetch}\n")), "{out}");
    let log = machine.read("podman.log");
    assert!(log.contains(&format!("podman stop {name}")), "{log}");
    let args = machine.read("run.args");
    let args: Vec<&str> = args.lines().collect();
    let at = args.iter().position(|a| *a == "--resume").unwrap();
    assert_eq!(args[at + 1], session, "the same conversation");
    assert!(!args.contains(&"--session-id"), "{args:?}");
    wait_for(&machine.bin.path().join("claude.args"), "--resume").await;
    let claude = machine.read("claude.args");
    assert!(
        claude.contains(&format!("--resume\n{session}\n")),
        "{claude}"
    );

    // The restart ran no wave, and the daemon holds the lead only: no
    // session for any item, and the host keeps the part lead and no part
    // workers.
    assert!(riff::wave::read_waves(&dir).unwrap().is_empty());
    assert_eq!(riff::daemon::parts::of(&dir, repo).word(), "lead");
    isolated::write_whole(machine.bin.path().join("links"), "1\n");
    let status = machine.ok(None, &["daemon", "status"]).await;
    assert!(status.contains(name), "{status}");
    assert!(!status.contains("riff-issue-"), "{status}");
    let out = machine.read("daemon.out");
    assert!(!out.contains(&riff::text::wave_runs(repo)), "{out}");

    // The person ends the lead: the daemon ends its session.
    std::fs::remove_file(machine.bin.path().join("hold")).unwrap();
    let started = Instant::now();
    while machine.ok(None, &["daemon", "status"]).await.contains(name) {
        assert!(started.elapsed() < isolated::HANG, "the lead did not end");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// 01M7EAZ9N9DY7JPXZP1V8JY01E (#2151): the lead names another folder in
/// the alternates of its clone, and the git config of that folder names
/// a program. The host runs no wave of the repository. The new daemon
/// starts the lead again from the main clone that it serves: the
/// container binds the objects of that main clone, not of the folder of
/// the lead, and the program never runs.
#[tokio::test]
async fn a_lead_starts_again_from_the_main_clone_of_the_daemon_not_from_its_alternates() {
    let mut machine = Machine::new().await;
    machine.claude_token();
    std::fs::write(machine.bin.path().join("hold"), "").unwrap();
    let name = LEAD_NAME;
    machine.daemon_lead().await;
    wait_for(&machine.bin.path().join("claude.args"), "--mcp-config").await;
    std::fs::remove_file(machine.bin.path().join("claude.args")).unwrap();
    let dir = machine.env.riff_home().join("daemon");
    assert!(riff::wave::read_waves(&dir).unwrap().is_empty());

    // The lead writes a repository of its own, and names it in the
    // alternates of a clone in its folder, as an older riff made it there.
    let other = machine.env.path().join("written-by-the-lead");
    std::fs::create_dir_all(&other).unwrap();
    git(&other, &["init", "-q", "-b", "main"]);
    let mark = machine.env.path().join("mark");
    hostile_config(&other, &mark);
    let clone = machine
        .env
        .riff_home()
        .join("leads/como-technologies-riff/clone");
    let alternates = clone.join(".git/objects/info/alternates");
    std::fs::create_dir_all(alternates.parent().unwrap()).unwrap();
    let objects = other.join(".git/objects");
    std::fs::write(&alternates, format!("{}\n", objects.display())).unwrap();

    // `riff update`: the new daemon starts the idle lead again.
    let stopped = machine.stop_daemon().await;
    assert!(stopped.success(), "{stopped}");
    std::fs::write(machine.bin.path().join("links"), "0\n").unwrap();
    machine.lead_idle = Some(Duration::from_millis(1));
    machine.start_daemon().await;
    let line = riff::text::lead_started_again(name);
    wait_for(&machine.bin.path().join("daemon.out"), &line).await;

    let main = PathBuf::from(git(
        &machine.main,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    ));
    let o = main.display().to_string();
    let args: Vec<String> = machine.read("run.args").lines().map(String::from).collect();
    // The objects of the main clone and the list of its branches of
    // `origin` (01M7FMJJB0TZM8875T7GQZAJEA).
    main_binds_only_objects(&args, &o);
    let shown = other.display().to_string();
    assert!(!args.iter().any(|a| a.contains(&shown)), "{args:?}");
    assert!(
        !mark.exists(),
        "the program of the folder of the lead ran: {}",
        std::fs::read_to_string(&mark).unwrap_or_default()
    );

    // The person ends the lead: the daemon ends its session.
    isolated::write_whole(machine.bin.path().join("links"), "1\n");
    std::fs::remove_file(machine.bin.path().join("hold")).unwrap();
    machine.lead_ends().await;
}
