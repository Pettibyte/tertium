# How to develop Tertium

## Run the iOS examples

See [Apple renderer checks](hosts/apple/README.md) for build and test commands on a Mac. The [iOS status log](specs/iOS-Status.md) records results, screenshots, and open checks. The [macOS status log](specs/macos-status.md) records the macOS target checks and open console-session items.

## Connect to the macOS test VM

The Docker host runs a macOS Tahoe VM with QEMU/KVM (OSX-KVM). The [devcontainer](.devcontainer/README.md) reaches the VM over SSH. QEMU user-net forwards host port 2222 to guest port 22.

Connect with:

```sh
ssh macvm
```

The `macvm` alias lives in [.devcontainer/ssh_config](.devcontainer/ssh_config). A post-create command links this file to `~/.ssh/config` on every container creation, so the alias survives rebuilds. The alias authenticates with the key `.mac/id_ed25519_macvm`. This key is gitignored. Keep the key in place, and do not copy it.

The image includes the OpenSSH client. Containers created before this change do not. If `ssh` is missing, rebuild the image or run this Dev Containers command on the Docker host:

```sh
devcontainer build --workspace-folder .
```

If the connection is refused or times out, the VM on the Docker host is not running. Start the VM on the host in tmux:

```sh
cd /workspaces/OSX-KVM && ./OpenCore-Boot.sh
```

At the OpenCore picker, select "Macintosh HD".

To check the connection, run:

```sh
ssh -o BatchMode=yes macvm 'sw_vers; hostname'
```

The guest reports `macOS 26.7.3` on `builds-iMac.local`.

## Update the pinned A2UI schemas

The compiler embeds the A2UI schemas and the Basic Catalog at build time. The files live in `crates/tertium-compiler/a2ui/`. `COMMIT` records the pinned upstream commit. `SHA256SUMS` records the hash and path of each file. `.gitattributes` preserves the upstream bytes, so do not edit or reformat these files.

To check the current pin, run:

```sh
python3 scripts/check-a2ui.py
```

The checker validates the checksums, the Basic Catalog, and the session fixtures. It works offline. Python needs the `jsonschema` package. If the local files match the recorded hashes, you can restore them with:

```sh
bash scripts/fetch-a2ui.sh
```

The fetch command downloads the files at the recorded commit. It replaces the local copies only after all hashes match.

To refresh the pin to a new upstream commit:

1. Write the new full commit SHA to `crates/tertium-compiler/a2ui/COMMIT`.
2. Download each file at that commit from `https://raw.githubusercontent.com/a2ui-project/a2ui/<commit>/<path>`. The paths are listed in `SHA256SUMS`.
3. Regenerate `SHA256SUMS` with `sha256sum`.
4. Update the source link in `crates/tertium-compiler/a2ui/README.md`.
5. Run `python3 scripts/check-a2ui.py` and `cargo test -p tertium-compiler`.

