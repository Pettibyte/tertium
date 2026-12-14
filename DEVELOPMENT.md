# How to develop Tertium

## Run the iOS examples

See [iOS renderer checks](hosts/ios/README.md) for build and test commands on a Mac. The [iOS status log](docs/iOS-Status.md) records results, screenshots, and open checks.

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

