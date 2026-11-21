# Workstation maintenance and home layout

Operator decision, 14 November 2026: `update pc` explicitly captures current
operator source/configuration before updating native packages, and captures the
new package versions afterwards. This supersedes the old rule excluding an
explicit live-to-canonical maintenance capture. There is no background reconciler.

## Commands

- `update pc`: discover/capture live operator configuration and scripts, including
  new non-executable files and nested/hidden configuration directories; record every installed package/version; commit and push one
  file at a time to main as Asyraf with Liya's Enliani co-author trailer; update
  official packages and AUR/devel non-interactively; preflight upcoming
  native SONAME changes against installed AUR dependencies. A supported,
  previously reviewed AUR recipe is rebuilt CPU-only in an isolated native Arch
  root, and the package joins the complete native upgrade in ONE pacman transaction
  through a temporary local repo. Unreviewed/unsupported AUR rebuilds fail
  closed before package installation, rather than bypassing or removing
  dependencies. Then verify native owners and recapture package state.
  After a successful upgrade, retain at least the two latest cache versions per
  package, PLUS all installed/CURRENT/PREVIOUS-GREEN archives.
- `update pc --check`: read-only branch and managed-link check.
- `update pc --git-only`: capture/publish configuration without a package update.
- `update pc --features-only`: refresh active owned Mic AI/Audio AI and reload Openbox keys, without package/Git writes. OFF effects remain OFF.
- `update pc --journal-days N`: also retain only the last N days of journal logs; optional, never the default.
- `info pc`: current hardware, storage, memory, packages, services, links and recovery.
  An Indonesian summary comes first: battery percentage, power/charge limit,
  capacity health, RAM, storage, processor and services. Raw technical data follows
  below. Remaining battery time is estimated only while discharging with a
  measurable load; a charge limit is explained rather than reported as a fault.
  `--full` includes all package names and native feature status; `--json` exports
  the report to stdout. Update availability uses the existing pacman database;
  unavailable probes are reported explicitly, never treated as healthy.
- `clean pc`: preview the fixed cleanup policy and ask before deleting.
  `--preview` never deletes; `--yes` applies without prompting.
  After successful deletion, the final Indonesian summary reports allocated cache
  size before/after, reduction, free space and the effect of rebuilding caches.
  Protected cache content is included in those totals; concurrent applications
  can recreate cache or consume space during the operation.
- `helpme`: navigation to actual Openbox shortcuts and each command's help.
  `helpme shortcuts` lists only the active shortcut map; `helpme commands` lists
  help entry points. Detailed explanations live in each command help and the
  [command reference](76-command-reference.md).
  Labels use Super and physical keyboard names. Copilot's firmware modifiers are
  hidden: the list shows Copilot + letter, Copilot alone and Super + Copilot.
  Laptop key legends follow the [ASUS UM3406GA E26502 manual, p40](https://dlcdnets.asus.com/pub/ASUS/nb/UM3406GA/0409_E26502_UM3406GA_A.pdf),
  with the operator's explicit F9 mute / F10 unmute override.
  Generic external-keyboard next/previous/play-pause bindings are omitted because
  the built-in UM3406 keyboard has no dedicated buttons for them. PrtSc is a
  separate printed key on the manual's keyboard diagram (p15).

Git failure does not silently disable package maintenance: it is reported as
PARTIAL, while the recovery capture must succeed before package changes. No
force-push, reset, implicit stash, orphan removal, automatic GREEN attestation,
Drive initialization/resync, boot-layout changes or key rotation occurs in update.
Native kernel package hooks still regenerate their owned boot images.
A GitHub co-author trailer records attribution; a badge is not guaranteed.

## Home ownership

| Path | Contents and owner |
| --- | --- |
| `documents`, `downloads`, `media` | Personal files, existing MYPC/Drive ownership and history |
| `projects/arch-blueprint` | Single active canonical Blueprint main checkout |
| `projects/ai/ai-thinking` | AI development repository |
| `projects/development/go` | Go workspace/module cache/tools; GOPATH/GOBIN/GOMODCACHE agree |
| `projects/development/nvm` | Node versions and nvm installation; `.nvm` is compatibility only |
| `projects/infrastructure/vaultwarden/data` | Private live database/attachments; never committed to Blueprint |
| `projects/vault`, `projects/arch-credentials` | Existing separate private recovery repositories; retain their ownership |
| `projects/maintenance/legacy` | Existing local diagnostic/deployment helpers kept outside home root |
| `bin` | Stable command entry points linked individually to canonical source; hidden runtime assets are excluded from Git capture |
| `.config` | Configuration discovered automatically; authentication, browser profiles and generated runtime remain private |
| `.local/share`, `.local/state` | Native app installations, durable application/runtime/recovery state |
| `projects/.tools` | Private native Codex/Claude/Gemini-Antigravity/agents/Android state; HOME names are compatibility aliases, not copied into Git |
| `.ssh`, `.aws`, `.Xauthority` | Native security identities; retain native paths and privacy |
| `.cache` | Disposable caches plus explicitly classified installed runtimes/model source artifacts |
| `.npm` | Compatibility link to `.cache/npm`; cache roots are recreated after cleaning |

Hidden vendor folders contain application state, not just repositories. The
reviewed developer-state relocation keeps the same files and native HOME aliases
for compatibility. These aliases still appear when hidden files are shown.
Native configuration, caches and security directories retain their established
owners. Never import authentication, sessions or whole application profiles into Git.

## Capturing and rebuilding

Explicit `update pc` treats operator-applied live configuration as the latest
intent. Discovery is centralized in the maintenance owner, by native directory
boundaries: `~/bin`, `~/.config`, `~/.local/bin`, `~/.local/libexec`, desktop/audio/
theme/icon configuration under XDG data, shell/X11 dotfiles, `/etc` and
`/usr/local`. New files and directories do **not** require source edits or per-file
registration; non-executable shell companions such as `bash-init.bash` are captured
with their existing mode. Hidden native helper/settings directories retain ordinary
files; discovery does not turn those provider-owned assets into symlinks. Installed pacman mtree hashes distinguish unchanged
package defaults from operator changes. New unowned system configuration is
captured too; fixed read-only sudo discovery handles root-owned directories.

Existing destination aliases retain component-owned paths. New user configuration
uses `desired/host/zenbook/home/` with its original relative path; system files
use `etc/` and `usr-local/`. Existing bin links stay compatible. A private local
capture receipt distinguishes a later live deletion from a not-yet-deployed file;
removed captured files are deleted from desired state while Git retains history.
Live copies win without repeated approval. A real foreign-link collision, Git
conflict or invalid source is reported with its cause; working live files remain.

Credential stores, private keys, biometric enrollment, browser/Electron profiles,
cache/history/databases, native package defaults and generated runtime are outside
publication. Mixed JSON/INI-style settings keep their non-secret configuration while literal
authentication fields are omitted from the Git snapshot. The live file stays
byte-identical. Primary authentication stores and source containing actual keys
remain private; references to external credentials remain configuration. Ordinary file discovery
never uploads personal documents or broad application-data directories. This is
an explicit command, not continuous live-to-Git reconciliation. Git history is
the rollback source; no per-run configuration backup tree is created.

One file is committed/pushed at a time as Asyraf with Enliani co-author. A normal
configuration file's meaningful whitespace is not a Git-style approval gate.
`--git-only` performs this real capture/publication without package upgrades,
service refresh, boot writes or reboots. It prints `UPDATE_PC_GIT_ONLY=PASS` only
when capture and publication completed. Existing `capture-map.json` is a legacy
owner-alias map, not an enrollment list for future files.

`packages/installed.json` records all 1,150 installed packages at initial capture,
including dependency/explicit/native/foreign classifications and exact versions.
It is refreshed by update. Existing native/AUR manifests and repository PKGBUILDs
remain the installer/provider recipes. The provider registry additionally classifies the observed Antigravity/Claude AUR
recipes and split debug packages. The retired Frankenstein packages are excluded
from current intent; Arch/pacman and Blueprint's existing component owners supply
the workstation. Historical recovery generations retain their original archives.
Missing package
archives and unavailable native-manager captures remain real reconstruction gaps.
The existing clean reconstruction runbook is `docs/21-clean-reconstruction-runbook.md`;
run `scripts/bootstrap-main-maintenance.sh` after its canonical user files are
materialized to establish the links. `scripts/audit-workstation-capture.py` reports
provider/version/archive/manager gaps without changing the machine.

The native package manifest includes Avahi and kernel-modules-hook. The finishing
helper enables package-owned Avahi discovery and old-module cleanup at boot.
Avahi restored native ADB mDNS discovery on this host. The module hook retains the
running kernel's modules across future upgrades; the new kernel activates on a
voluntary reboot. Normal update captures native enablement and preserves feature
choices rather than silently changing OFF selections.

MYPC keeps its seven remote IDs with music/pictures/videos under media and
templates under documents. Parent pairs exclude these independent child pairs;
the original accepted listings and histories remain available. See
`docs/16-drive-sync-reconstruction.md`. Both native dry-run and real sync passed7/7.

The goal is reconstruction of current accepted behavior from Blueprint plus its
private recovery inputs. Exact reproduction is not certified by an update: test
a fresh environment, restore private inputs through the existing encrypted
recovery path, and adapt hardware-specific drivers before claiming parity.

## Cleanup and recovery

The initial `.cache` inventory was about 12 GiB: Spotify 4 GiB, Brave 1.9 GiB,
Codex runtimes 1.7 GiB, yay 1.6 GiB, Blueprint model/build inputs 988 MiB, Go build
717 MiB, Codex UI cache 257 MiB and Chromium 177 MiB. These are point-in-time sizes.

Cleanup removes allowlisted ordinary app/build caches, recognized package src/pkg build trees (including legacy bootstrap and local Blueprint builds), and declared Git-ignored downloaded AUR source files. uv owns clearing its cache through `uv cache clean`, with native locks and no force flag. Browser/Electron cleanup selects HTTP/code/GPU cache leaves; cookie databases, site storage, sessions and authentication remain intact. Git-tracked recipes, symlinks, unknown inputs and every .pkg.tar archive stay under their separate retention rules.
It preserves Codex runtimes and durable UI state, Blueprint models/source artifacts, app
profiles, sessions, documents and all recovery state. Unknown cache entries are
retained. Never run `rm -rf ~/.cache` or `paccache -k0` as the workstation policy.
The final size report includes retained assets living in cache locations, lists
the largest remaining directories and explains their ownership. Use it manually
when space is needed; the policy does not add a scheduled cleanup or clear RAM.
See [uv cache safety](https://docs.astral.sh/uv/concepts/cache/) and
[Chromium user data/cache locations](https://chromium.googlesource.com/chromium/src/+/refs/heads/main/docs/user_data_dir.md).

Package archives are parsed with `pacman -Qp`, never guessed from filenames.
Keep at least the latest TWO versions of each package, and every archive
matching an installed version, CURRENT, or PREVIOUS-GREEN, including signatures.
Invalid/unrecognized/symlink/partial archives are retained. Only other exact
parsed versions are candidates; version ordering uses native `vercmp`.
Unlike `clean pc`, automatic post-update pruning touches package archives only
and never clears browser/user data. A successful upgrade does not attest GREEN. A missing/malformed recovery
manifest refuses cleanup before deleting user caches. The shared maintenance lock
and pacman lock check prevent ordinary overlapping maintenance.

For the reviewed `python-dlib` transition, run the isolated `aur_bridge.py prepare`
entry once before changing installed packages. It validates the rebuilt archive
against current repository SONAMEs, records its SHA-256 and inspected AUR commit
in local maintenance state, and reuses the exact verified archive in a later
`update pc`. The Blueprint-local rebuilt release is `20.0.1-2.1`, distinct from
the previous `20.0.1-2` archive; recovery never conflates different ABI binaries
with the same version identity. Failed builds retain their isolated scratch for
repair; successful builds clean their isolated scratch, without changing host
packages during `prepare`. Before live upgrade, the `aur_bridge.py plan` gate builds an ephemeral local
pacman repository and resolves the full `-Syu --print` transaction; this
refreshes pacman's sync databases but does not install, upgrade or remove any
host packages. Only after plan verification may the normal `update pc` flow
perform the integrated native transaction.

## Native deployment and repair

Copilot mapping belongs to `blueprint-copilot.service`, started by the Openbox
session and refreshed by `update pc`. The UM3406 firmware sends Shift+Super with
keycode201. Its upstream XKB type selects a second level under those modifiers;
mapping only the first level left letter chords inactive. The owner maps both
levels to a genuine modifier, preserves ordinary Super bindings and repairs
XKB layout resets after held modifiers are released. A single owner
handles standalone Copilot and Super+Copilot, avoiding duplicate mode toggles.
Serialized feature actions wait for the preceding action instead of discarding
a shortcut while its lock is busy. The private-display native regression uses
real X11/Openbox key events for all configured Copilot letters, two layout resets,
ordinary Super, launcher tap and the PC-mode chord; it does not toggle live features.

The live host has completed the Vaultwarden data migration and developer-state
relocation. Both preserve private data outside Blueprint. Mount and service
health checks passed; the successful migration's temporary backup was removed.

For an interrupted deployment on this host, the finishing helper remains available
as the owner from a terminal:

```bash
bash ~/projects/arch-blueprint/scripts/finish-pc-maintenance.sh
```

The host step verifies user systemd and GitHub HTTPS, runs the isolated native
audio proof and refreshes active effects/keys, then obtains sudo before changing
root services. It stops Vaultwarden writers, moves data, updates private env paths and
system units, recreates the same Compose project, verifies mount and health, and
restores the previous backup activation policy. Failure attempts rollback and
retains its private backup; success deletes that temporary migration backup.
It then runs update, cleanup and current reporting. Independent audio/migration
failures are collected and reported PARTIAL; task backups remain until every
stage succeeds. No Drive resync or key changes.

Deployment includes77 canonical links (including EasyEffects presets and audio
intent). The first cleanup reclaimed8,153,509,888 bytes and retained six matching
yay package archives. Later update and cleanup results are recorded by the native
maintenance log and current info report. Historical recovery GREEN is reported
with current source/package matching; it never certifies this changed generation.

## Audio and one manual check batch

The reviewed [w11 audio reference](https://github.com/Asyraf2003/w11/blob/main/docs/05-dolby-audio.md)
distinguishes Dolby playback and ASUS capture/receive noise cancellation.
`audio on` selects OEM-derived speaker tuning, or optional KEMAR true-stereo HRTF
on recognized stereo headsets; `audio flat` removes tuning/spatial. Native EasyEffects
owns playback and device/route autoload; operator choices are in audio/audio-settings.json.
`ai audio on/off` independently controls soft conversation ANC for the outgoing
microphone and received audio. F9 always mutes, F10 always unmutes. Details and
provenance are in `desired/host/zenbook/audio/README.md` and script `--help`.

After delivery, check all items together:

1. `update pc --check`, `info pc --features`, and `clean pc --preview`.
2. Copilot + H/G and F9/F10 behavior; broader helpme explanations are deferred at
   the operator's request. H needs reachable LAN and Wireless debugging permitted
   on the phone; native mDNS follows the bound phone's changed IP/connection port.
3. Speaker/headset `audio ai` versus `audio flat` at the same comfortable volume;
   connect the jack or AZ15 and run `audio refresh` for its first registration.
4. `mic ai on` during a call: own and received voice with mild background noise;
   F9 twice stays muted, F10 twice stays unmuted. `mic ai off` restores native input.
5. Vaultwarden health and the simplified home after the data migration.

Only failed items need to be reported. Native source/DSP tests do not certify
subjective audio quality, licensed Atmos rendering or fresh-machine parity.

Developer state relocation uses `scripts/relocate-development-home.py` and atomic
same-filesystem exchange, retaining inode identity. A Codex CLI launched from HOME
defaults to projects while retaining HOME access; launching inside a project
preserves that working directory. Native security/config/cache folders keep their
established locations.
