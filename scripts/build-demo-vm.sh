#!/usr/bin/env bash
set -euo pipefail

MODE="qemu"
ARCH="x86_64"
OUT_DIR="./dist/demo-vm"
RAM_MIB=4096
CPUS=4
DRY_RUN=0

usage() {
  cat <<'EOF'
Usage: scripts/build-demo-vm.sh [OPTIONS]

Build or preview a reproducible Aether Engine demo VM or NixOS Live ISO
without mutating the host operating system.

Options:
  --mode <qemu|nix-iso>   Target workflow (default: qemu)
  --arch <x86_64|aarch64> Target architecture (default: x86_64)
  --out <dir>             Isolated output directory (default: ./dist/demo-vm)
  --ram-mib <N>           Guest RAM in MiB, 1024..=32768 (default: 4096)
  --cpus <N>              Guest vCPU count, 1..=32 (default: 4)
  --dry-run               Validate host tools and print commands without writing or launching
  -h, --help              Show this help text
EOF
}

die() {
  printf 'error: %s\n' "$1" >&2
  exit 1
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --mode)
      [[ $# -ge 2 ]] || die "--mode requires a value"
      MODE="$2"
      shift 2
      ;;
    --arch)
      [[ $# -ge 2 ]] || die "--arch requires a value"
      ARCH="$2"
      shift 2
      ;;
    --out)
      [[ $# -ge 2 ]] || die "--out requires a value"
      OUT_DIR="$2"
      shift 2
      ;;
    --ram-mib)
      [[ $# -ge 2 ]] || die "--ram-mib requires a value"
      RAM_MIB="$2"
      shift 2
      ;;
    --cpus)
      [[ $# -ge 2 ]] || die "--cpus requires a value"
      CPUS="$2"
      shift 2
      ;;
    --dry-run)
      DRY_RUN=1
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      die "unknown argument: $1"
      ;;
  esac
done

case "$MODE" in
  qemu|nix-iso) ;;
  *) die "unsupported --mode '$MODE' (expected qemu or nix-iso)" ;;
esac

case "$ARCH" in
  x86_64|aarch64) ;;
  *) die "unsupported --arch '$ARCH' (expected x86_64 or aarch64)" ;;
esac

if [[ -z "$OUT_DIR" || "$OUT_DIR" == "/" || "$OUT_DIR" == *".."* ]]; then
  die "unsafe --out directory '$OUT_DIR'"
fi

if ! [[ "$RAM_MIB" =~ ^[0-9]+$ ]] || (( RAM_MIB < 1024 || RAM_MIB > 32768 )); then
  die "--ram-mib must be an integer in 1024..=32768"
fi

if ! [[ "$CPUS" =~ ^[0-9]+$ ]] || (( CPUS < 1 || CPUS > 32 )); then
  die "--cpus must be an integer in 1..=32"
fi

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "$SCRIPT_DIR/.." && pwd)"
QEMU_BIN="qemu-system-${ARCH}"
NIX_SYSTEM="${ARCH}-linux"

HAVE_QEMU=0
HAVE_QEMU_IMG=0
HAVE_NIX=0
HAVE_KVM=0

command -v "$QEMU_BIN" >/dev/null 2>&1 && HAVE_QEMU=1
command -v qemu-img >/dev/null 2>&1 && HAVE_QEMU_IMG=1
command -v nix >/dev/null 2>&1 && HAVE_NIX=1
[[ -r /dev/kvm && -w /dev/kvm ]] && HAVE_KVM=1

KVM_FLAGS=()
if [[ "$HAVE_KVM" -eq 1 && "$ARCH" == "$(uname -m)" ]]; then
  KVM_FLAGS=(-enable-kvm -cpu host)
fi

DISK_IMAGE="${OUT_DIR}/aether-demo-${ARCH}.qcow2"
ISO_LINK="${OUT_DIR}/aether-live-${ARCH}.iso"

printf 'mode=%s arch=%s system=%s out=%s ram_mib=%s cpus=%s dry_run=%s\n' \
  "$MODE" "$ARCH" "$NIX_SYSTEM" "$OUT_DIR" "$RAM_MIB" "$CPUS" "$DRY_RUN"
printf 'host_tools: %s=%s qemu-img=%s nix=%s kvm=%s\n' \
  "$QEMU_BIN" "$HAVE_QEMU" "$HAVE_QEMU_IMG" "$HAVE_NIX" "$HAVE_KVM"

print_cmd() {
  local label="$1"
  shift
  printf '%s:' "$label"
  printf ' %q' "$@"
  printf '\n'
}

if [[ "$MODE" == "nix-iso" ]]; then
  NIX_CMD=(
    nix build
    --extra-experimental-features "nix-command flakes"
    --system "$NIX_SYSTEM"
    --out-link "$ISO_LINK"
    "${REPO_ROOT}#packages.${NIX_SYSTEM}.aether-engine"
  )
  BOOT_CMD=(
    "$QEMU_BIN"
    "${KVM_FLAGS[@]}"
    -m "$RAM_MIB"
    -smp "$CPUS"
    -device virtio-vga-gl
    -display gtk,gl=on
    -cdrom "$ISO_LINK"
  )
  print_cmd "plan_build" "${NIX_CMD[@]}"
  print_cmd "plan_boot" "${BOOT_CMD[@]}"

  if [[ "$DRY_RUN" -eq 1 ]]; then
    exit 0
  fi

  [[ "$HAVE_NIX" -eq 1 ]] || die "nix is required for --mode nix-iso"
  mkdir -p "$OUT_DIR"
  "${NIX_CMD[@]}"
  exit 0
fi

IMG_CMD=(qemu-img create -f qcow2 "$DISK_IMAGE" 16G)
QEMU_CMD=(
  "$QEMU_BIN"
  "${KVM_FLAGS[@]}"
  -m "$RAM_MIB"
  -smp "$CPUS"
  -device virtio-vga-gl
  -display gtk,gl=on
  -drive "file=${DISK_IMAGE},if=virtio,format=qcow2"
  -netdev user,id=net0
  -device virtio-net-pci,netdev=net0
)

print_cmd "plan_disk" "${IMG_CMD[@]}"
print_cmd "plan_boot" "${QEMU_CMD[@]}"

if [[ "$DRY_RUN" -eq 1 ]]; then
  exit 0
fi

[[ "$HAVE_QEMU_IMG" -eq 1 ]] || die "qemu-img is required for --mode qemu"
[[ "$HAVE_QEMU" -eq 1 ]] || die "${QEMU_BIN} is required for --mode qemu"

mkdir -p "$OUT_DIR"
if [[ ! -f "$DISK_IMAGE" ]]; then
  "${IMG_CMD[@]}"
fi
printf 'demo VM disk ready at %s\n' "$DISK_IMAGE"
