# Packaging, User-Space Setup & 2-Minute Demo VM (`#50`, `#98`)

## Native User-Space Installer
Install binaries, shell files, desktop handler, and systemd user units without modifying system directories:
```bash
./packaging/aether-setup.sh --dry-run
./packaging/aether-setup.sh --apply
```

## NixOS / Home Manager Flake
Evaluate or build directly from [flake.nix](../flake.nix):
```bash
nix build .#aether-engine
nix develop
```

## 2-Minute Isolated Demo VM / NixOS Live ISO (`#98`)
Use [scripts/build-demo-vm.sh](../scripts/build-demo-vm.sh) to inspect host virtualization capabilities and produce an isolated QEMU image or NixOS flake build without touching host configuration:

```bash
./scripts/build-demo-vm.sh --mode qemu --arch x86_64 --out /tmp/aether-demo --dry-run
./scripts/build-demo-vm.sh --mode nix-iso --arch x86_64 --out /tmp/aether-iso --dry-run
```
