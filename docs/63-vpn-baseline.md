# VPN baseline — native NetworkManager WireGuard

The canonical `vpn on|off|status|toggle` controls exactly one NetworkManager
WireGuard profile named `proton-wg`. Copilot + V uses the same helper. NetworkManager
owns connection state, routing and private profile storage; the helper serializes
mutations and verifies final readback. It does not call the Proton CLI or a
GNOME Keyring provider. Tailscale remains an independent owner.

On a fresh target, install the manifest's NetworkManager/WireGuard packages.
Generate a fresh Linux WireGuard configuration in the operator's Proton account,
keep it private (0600), then import it locally:

```sh
nmcli connection import type wireguard file <private-config-path>
nmcli connection modify <imported-name> connection.id proton-wg connection.autoconnect no
vpn status
```

Never commit the provider configuration or private keys. Keep the existing
profile until its replacement is proven. Current state/proof belongs in
[CURRENT_STATE.md](../CURRENT_STATE.md), not an old public IP or profile UUID.

Acceptance: on/off/status and physical Copilot + V must change the exact profile
both ways without keyring prompts, with the original desired state restored and
accepted Tailscale access preserved. Fixtures establish refusal/idempotency;
actual network and physical shortcut observations are separate proof.

The historical direct `wg-quick`/custom nft helper is superseded and must not be
installed over this owner. No real VPN keys or provider downloads belong in Git.
