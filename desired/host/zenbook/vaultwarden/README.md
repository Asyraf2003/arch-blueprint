# Vaultwarden integration

The [Compose configuration](compose.yaml) runs Vaultwarden with a loopback listener and disables signups and invitations by default. The [management script](manage.sh) expects a private runtime configuration. The files here are a reference for adapting the service to another machine.

## Before using this configuration

- Supply your own service address, access policy and persistent storage. Keep credentials, keys, device identities and runtime files outside Git.
- Keep backup locations, archive identifiers and restore instructions in a private recovery guide. Follow the [upstream backup guide](https://github.com/dani-garcia/vaultwarden/wiki/Backing-up-your-vault) for the data required to restore a complete installation.
- Test recovery in an isolated environment. A healthy service can still be empty. Verify access to the restored data before switching clients.

To check the Compose file without starting the service, run this from the repository root with Docker Compose installed.

```sh
docker compose -f desired/host/zenbook/vaultwarden/compose.yaml config --quiet
```
