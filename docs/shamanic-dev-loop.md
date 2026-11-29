# Shamanic fork: dev loop

`shamanic/main` on ShamanicArts/Serein is the fork's integration branch. Feature work goes
on `grok/<topic>` or `shamanic/<topic>` branches and is merged into it with `--no-ff`
(`git merge --no-ff origin/grok/<topic>`). Merged so far: `grok/media-playback` and
`grok/active-now`. Keep upstream in with `git fetch upstream && git merge upstream/main`.

Worktree on wubulon: `~/Projects/serein-shamanic` (the original clone `~/Projects/Serein`
stays on `main`). Build output lives only in `~/Projects/serein-shamanic/target`.

## Commands (`scripts/shamanic/`, linked into `~/.local/bin`)

| Command | What it does |
| --- | --- |
| `serein-dev` | Builds the dev profile and runs it, then rebuilds and relaunches on every save. It runs beside your installed Serein because dev builds have their own data dir (`~/.local/share/serein-development`) and single-instance socket. Sign in once in the dev window. |
| `serein-dev --demo` | The same, with the built-in demo data: no Discord login. |
| `serein-dev --relax` | Experimental: runs under Relax (makepad/relax) for live function patching. See the warning below. |
| `serein-ship` | Builds a thin-LTO AppImage (`[profile.shamanic]`) and points `~/Applications/Serein.AppImage`, which the desktop launcher runs, at it. Keeps the three newest fork images. `--release` uses upstream's fat-LTO profile. `--no-install` only builds. |
| `serein-rollback [file]` | Points the launcher back at the previous image, the upstream nightly by default. |

Every build runs at nice 19 on CPUs 16-23 inside a `systemd-run --scope` with a memory cap
(`SEREIN_DEV_MEM`, default 10G) and no swap, so a runaway build is killed on its own and
cannot push systemd-oomd onto other apps.

## Updates

The fork's in-app updater and the AppImage's embedded zsync info point at
ShamanicArts/Serein releases, so the upstream nightly can no longer replace a fork build.
Publish a GitHub release on the fork if you ever want in-app updates.

## Timings (wubulon, CPUs 16-23, nice 19, 29 Nov 2026)

| Step | Time |
| --- | --- |
| Cold `serein-ship` (thin LTO AppImage) | 8 min 19 s |
| Cold dev build | 3 min 14 s |
| Edit a UI string in `crates/ui`, rebuild | about 45 s (22 s `ui`, the rest the `serein` bin crate) |
| Relaunch until the window maps | 1.3 s |

This is rebuild and relaunch, not in-place patching: app state resets, but the dev profile's
session and login persist.

## Relax status

Relax loads and type-checks the whole app (663 crates, about 5.1M lines) in about 105 s once
one fork-only change avoids `Option::map_or_default`, which Relax's std lacks. The first cold
run then spent more than 5 minutes JIT-compiling before it showed a window, and its memory
grew until systemd-oomd stepped in on 29 Nov. That is why it is capped and opt-in.
