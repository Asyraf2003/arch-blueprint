# Package reconstruction

Pacman owns installed packages; AUR/makepkg and the existing Blueprint recipes
supply their respective sources. Git records the operator's current desired
workstation. Explicit `update pc` refreshes this intent from accepted live state.

The current manifests and provider metadata are authoritative:

- `desired/host/zenbook/packages/native.txt`: explicit packages from configured
  pacman repositories, including the separately signed OpenAI vendor repository;
- `desired/host/zenbook/packages/foreign.txt`: current foreign package intent;
- `desired/host/zenbook/packages/providers.json`: captured source/build/trust owners;
- `desired/host/zenbook/packages/toolchains.json`: native language/tool inventory;
- `desired/host/zenbook/packages/installed.json`: complete observed package state.

`core/packages/` and older Git revisions are historical evidence. They do not
supersede these current inputs. Old package counts and the October ChatGPT
retirement decision must not override the14November operator's live-state capture.
Package-intent closure is separate from fresh reconstruction proof; see
[CURRENT_STATE.md](../CURRENT_STATE.md).

## Ordered native installation

1. Establish the fresh Arch account, unrestricted sudo policy, network and time
   using [the reconstruction runbook](21-clean-reconstruction-runbook.md).
2. Bootstrap the configured signed vendor before resolving `chatgpt-bin`.
3. Install the native manifest through pacman and normal full-system upgrades.
4. Bootstrap `yay` from its reviewed AUR PKGBUILD as the ordinary operator using
   Git/makepkg/pacman. Use it as a convenience adapter for the current foreign
   manifest; inspect changed AUR build inputs. Do not run makepkg as root.
5. Run `bash desired/host/zenbook/reconcile.sh packages`, then `verify-packages`,
   for the repository-owned recipes. These names are not AUR targets.
6. Restore the accepted toolchain providers from their recorded inventory and
   canonical owners. Re-authenticate credentials separately; never copy caches
   or personal provider sessions into Git as an installation mechanism.

If an existing package/provider is newer or belongs to another owner, preserve
it and resolve that actual conflict. Do not silently downgrade, install excluded
historical residue, or infer removal permission from orphan status.

On this AMD/CPU baseline, the `python-dlib` AUR recipe's native switches need
`_build_cpu=1` and `_build_cuda=0` before makepkg. The reviewed recipe otherwise
builds both CPU and NVIDIA CUDA split packages and pulls the CUDA toolchain.
Use its existing CPU-only switch; this baseline does not request `python-dlib-cuda`.
Record the reviewed AUR revision and this local build setting with reconstruction
evidence. The20November2026 operator inspected `python-dlib` AUR commit
`84910843274aa2989f0ebb3cba3347ba7c78f6b8` directly. The maintenance
bridge pins that inspected source and builds it with `_build_cpu=1` and
`_build_cuda=0` in a disposable current-Arch root when a native SONAME
transition invalidates its installed binary. The rebuilt package is staged
through a temporary local repository and reinstalled as part of the SAME
full pacman system-upgrade transaction. If a different AUR package requires
an unreviewed ABI rebuild, the bridge stops before upgrading rather than
removing an accepted package or bypassing ALPM dependency checks.

For the recorded `howdy-git r592.d3ab993-1`, use AUR revision
`d907484f3f4c73f2d6924ada0884d6cafb923d3a` and the native makepkg Git source fragment
`howdy::git+https://github.com/boltgolt/howdy.git#commit=d3ab99382f88f043d15f15c1450ab69433892a1c`.
That source revision has the root Meson project expected by this recipe. Fresh
reconstruction proved that an unqualified upstream HEAD now has a different
layout and fails in `prepare()`. Build the pinned source with
`makepkg --syncdeps --noconfirm --holdver`, then install its main package through
pacman. This reconstructs the recorded working provider; it does not activate
Howdy/PAM or enroll a face. Follow the separate authentication owner for that.

A fresh resolver's virtual dependency such as `org.freedesktop.secrets`
does not establish a requested credential-store feature. Report that concrete
dependency choice before selecting an apparently unused feature. Preserve other
accepted applications until the operator decides an actual removal conflict.
The15November decision preserves KDE Connect/KMag/CopyQ with KWallet only as a
non-active package dependency. Keep `desired/host/zenbook/home/.config/kwalletrc`
materialized before first use. Where needed, native `pacman --asdeps` supplies the
required library package without promoting it to an explicit feature or enabling
the wallet/secret-service subsystem.

## Signed OpenAI package

The current operator retains vendor `chatgpt-bin`. Its canonical configuration is
`desired/host/zenbook/etc/pacman.d/openai-chatgpt.conf`, including
`SigLevel = Required DatabaseRequired TrustedOnly`.

Use the official trust/bootstrap URL recorded in `providers.json`. Inspect the
installer before execution. It verifies the reviewed signing-key fingerprint,
package and repository signatures before importing trust/configuration; the
initial transaction consumes that verified snapshot. Keep native pacman as the
package lifecycle owner and preserve required signatures. Never copy an old
machine's private signing keys or weaken SigLevel to bypass a bootstrap failure.

The retired AUR `chatgpt-desktop`, old installation commands and old Openbox
hotkeys remain historical. Their retirement is not an instruction to remove the
currently accepted vendor application. The earlier incident remains documented
in [the historical record](29-chatgpt-official-arch.md).

## Blueprint recipes and workstation scope

The existing host owner builds the camera MediaPipe runtime, libfvad dictation
support, qrcp fix, Network Displays fix and AMD VTD validation archive from their
reviewed PKGBUILDs. It uses ordinary user build directories and pacman install;
`verify-packages` checks recipe versions. Models, credentials and private runtime
state are separate inputs. Diagnostic VTD/GEMM proof does not establish NPU speech
or camera acceleration.

The selected baseline is the operator's working workstation: boot/storage,
network, Openbox/session, audio, accepted applications, development tools and
local workflow scripts. Package presence alone cannot prove behavior, physical
compatibility, operator acceptance or successful recovery. Restore the canonical
configuration and private inputs through their existing owners, then verify the
actual workflows. Do not introduce another package/configuration manager.

Steam and Waydroid were excluded from the initial baseline. Retired
`frankenstein-core`/`frankenstein-openbox`, GNOME Keyring/Seahorse and Proton CLI
owners are not reconstruction dependencies. Preserve native dependencies still
required by current applications; avoid recursive removals and automatic orphan
purges. Current NetworkManager WireGuard, GCR and Howdy/PAM retain their own
owners. A structural library dependency is not operator acceptance of its wallet
feature. Current operator decisions take precedence over historical lists.

## Closure evidence

Fresh reconstruction must prove that current native targets resolve from their
configured signed repositories, foreign targets follow their recorded source
owner, Blueprint recipes build/verify, and required toolchain capabilities work.
Then prove the reconstructed session and operator workflows. A passing inventory,
package installation or source recipe test alone does not make the whole baseline
GREEN. Private inputs and live-machine proof remain governed by
[recovery ownership](19-private-recovery.md) and the active checkpoint.
