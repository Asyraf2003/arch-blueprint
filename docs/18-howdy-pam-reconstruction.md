# Howdy / PAM Reconstruction

Status: GREEN/CLOSED for reconstruction ownership.

## Scope

The accepted workstation baseline includes Howdy face authentication through PAM.

Package/provider state:
- `/usr/bin/howdy` is owned by `howdy-git`;
- `/usr/lib/security/pam_howdy.so` is owned by `howdy-git`;
- package version observed during classification: `howdy-git r592.d3ab993-1`.

Operator-owned reconstruction state:
- host-specific Howdy configuration;
- custom `browser-auth` PAM service;
- semantic Howdy activation in package-owned PAM services `sudo` and `login`.

Sensitive/generated state:
- enrolled face models.

## Canonical Payloads

Exact host config:
- `desired/host/zenbook/howdy/config.ini`
  → `/etc/howdy/config.ini`
  → root:root, mode 0644.

Exact custom PAM service:
- `desired/host/zenbook/pam/browser-auth`
  → `/etc/pam.d/browser-auth`
  → root:root, mode 0644.

The reviewed live Howdy config identity was:
- sha256 `1c517314bd7ab09351b01f93ebca26bc8c6390af04a343bdface014e49ca5c08`.

The config intentionally includes the Zenbook camera path:
- `device_path = /dev/video2`;
- certainty `3.5`;
- timeout `4`;
- dark threshold `100`;
- snapshots disabled;
- Howdy enabled.

The reconstruction installer now resolves the onboard IR function by its proven
udev route/index and verifies its native `/dev/v4l/by-path/...-video-index0` link.
It renders only `device_path` to that link instead of assuming another boot will
assign `/dev/video2` to IR. All other config settings remain canonical. Camera
ownership verification precedes this stage. The three public dlib model files
are supplied by the native `howdy-git` package; its AUR recipe owns their download
and checksums. Reconstruction validates them with dlib before enrollment.

## PAM Activation Contract

Do not freeze the complete package-owned PAM files into Git.

Instead, after installing the owning packages, ensure these semantic insertions:

### /etc/pam.d/sudo

Required Howdy rule:

```text
auth        sufficient      pam_howdy.so
```

It must occur before the existing `auth include system-auth` rule.

### /etc/pam.d/login

Required Howdy rule:

```text
auth       sufficient   pam_howdy.so
```

It must occur before the existing `auth include system-local-login` rule and after the native `pam_nologin.so` gate.

### /etc/pam.d/browser-auth

This service is operator-authored rather than package-owned and is stored exactly as canonical payload.

Any reconstruction implementation must fail closed if the expected package-owned PAM anchors are absent or ambiguous. It must not blindly overwrite entire `sudo` or `login` PAM files.

## Protected IR and application launcher

The camera AI policy makes onboard IR root-only. A nonroot `pamtester` caller does not become root merely by loading `pam_howdy.so`; the installed upstream module spawns its comparison process with caller privileges. This exposed a regression in the previous `secure-launch` face-first path.

`secure-launch` now runs only the face-auth subprocess as `/usr/bin/sudo -n /usr/bin/pamtester browser-auth "$USER" authenticate`, with closed stdin. This uses the existing canonical `sudoers/10-asyraf-nopasswd` permission; it does not add a new privilege grant. After success the original user process launches the app. Failure preserves the original rofi password/system-auth fallback. Never run the browser itself as root or reopen private RGB/IR device access to work around this boundary.

Fresh reconstruction requires the existing sudo policy, Howdy/PAM inputs, protected IR path and a newly enrolled face. Check face success and password fallback as the actual desktop user; package/config ownership or root device access alone does not satisfy that proof. Five isolated auth-control-flow tests cover face success, fallback, rejection, cancel and unknown app without camera or credentials. Native operator authentication remains pending until reported.

Reference: [installed Howdy source revision, identify/posix_spawnp](https://github.com/boltgolt/howdy/blob/d3ab99382f88f043d15f15c1450ab69433892a1c/howdy/src/pam/main.cc).

## Face Enrollment

Face models are sensitive generated biometric state.

They are not copied into Git and are not required as preserved binary state.

Fresh reconstruction must re-enroll the operator using the provider workflow, e.g. `sudo howdy add`, after camera/config/PAM setup is proven.

The connected installer uses explicit `howdy --user <selected-user>` arguments.
It validates every PAM anchor before configuration writes, installs config and
the custom browser service, checks native provider models, enrolls locally when
no model exists, then activates sudo/login PAM. Enrollment failure leaves their
native password stack unchanged and blocks only dependent authentication work.
Per-target root-only file journals support interrupted retry and guarded rollback
through the private guide's `./start auth` / `./start auth-rollback`. Enrollment
models remain native generated state and are retained by file rollback. A journal
or provider/model-list success is not proof of real face/password acceptance.

Password authentication remains available; Howdy is not the sole authentication path.

## Local test.py Modification

`pacman -Qkk howdy-git` reported one altered package code file:
- `/usr/lib/howdy/cli/test.py`;
- live sha256 `40ff53fd064cdfde909979425558d9a784790651702cbf580162102d1b9efccb`;
- live size 7698 bytes.

The package version maps to upstream commit:
- `d3ab99382f88f043d15f15c1450ab69433892a1c`.

At that commit, upstream `howdy/src/cli/test.py` is 7695 bytes, proving the live file differs from provider source.

This difference is already causally classified from the September 16 troubleshooting session:
- it is a NumPy/OpenCV compatibility fix for the diagnostic `howdy test` path;
- the applied change uses flattened histogram handling (`.ravel()`), `hist.sum()`, and scalar `float(value)`;
- it restored `howdy test` operation;
- it is not required by the core PAM authentication path.

Upstream issue #1127 documents the same `howdy test` failure at `int(sum(hist)[0])` and was closed by #1128.

Therefore `/usr/lib/howdy/cli/test.py` is **not** a mandatory canonical payload.

Reconstruction policy:
1. install the provider package normally;
2. test core authentication independently;
3. only if `howdy test` still exhibits that known compatibility failure, apply the bounded compatibility fix;
4. if the installed provider version already contains the upstream fix, do nothing.

Do not carry a stale package-code patch forward merely because the current installation once needed it.

## Proof Contract

Howdy/PAM reconstruction is GREEN when:
- `howdy-git` provides `howdy` and `pam_howdy.so`;
- canonical `config.ini` is materialized with expected mode/ownership;
- canonical `browser-auth` is materialized with expected mode/ownership;
- `sudo` and `login` contain exactly one intended `pam_howdy.so` activation at the documented semantic location;
- PAM files remain syntactically/loadable according to the native stack;
- camera path/config works on the Zenbook;
- the operator re-enrolls a face model;
- a real authentication attempt proves face auth succeeds while password fallback remains usable.

`howdy test` compatibility is useful diagnostic proof but is not itself the authentication contract.

## Closure

Howdy/PAM ownership is GREEN/CLOSED.

Reopen only for:
- package/provider changes that invalidate the PAM/config assumptions;
- camera-device identity changes;
- an explicit authentication-policy change;
- or contradictory live evidence.
