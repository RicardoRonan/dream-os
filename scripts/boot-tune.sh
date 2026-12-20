#!/usr/bin/env bash
# Dream OS - safe, reversible boot-time tuning.
#
# Usage:
#   sudo scripts/boot-tune.sh status
#   sudo scripts/boot-tune.sh apply
#   sudo scripts/boot-tune.sh revert
#
# Apply:
#   - shortens the systemd-boot menu timeout to 1 second
#   - adds drm_kms_helper.poll=0 for the i915 LSPCON/HPD polling stalls
#   - disables NetworkManager-wait-online
#   - switches Docker to socket activation
#
# Revert restores the previous loader timeout and service states.
set -euo pipefail

SELF="$(readlink -f "${BASH_SOURCE[0]}")"
REPO="$(cd "$(dirname "$SELF")/.." && pwd)"
STATE_DIR="/var/lib/dream-os/boot-tune"
STATE="$STATE_DIR/state"
LOADER_CONF="/boot/efi/loader/loader.conf"
LSPCON_OPT="drm_kms_helper.poll=0"
NM_WAIT="NetworkManager-wait-online.service"
DOCKER="docker.service"
DOCKER_SOCKET="docker.socket"

say() { printf '%s\n' "$*"; }
need_root() { [ "$(id -u)" -eq 0 ] || { echo "boot-tune: run with sudo" >&2; exit 1; }; }

loader_timeout() {
  local value="3"
  if [ -r "$LOADER_CONF" ]; then
    value="$(awk '$1 == "timeout" { print $2; exit }' "$LOADER_CONF")"
    [ -n "$value" ] || value="3"
  fi
  printf '%s' "$value"
}

# is-enabled/is-active print a state *and* exit non-zero for disabled or
# inactive units, so only fall back to "unknown" when nothing was printed.
unit_state() {
  local value
  value="$(systemctl "$1" "$2" 2>/dev/null || true)"
  value="${value%%$'\n'*}"
  printf '%s' "${value:-unknown}"
}
enabled_state() { unit_state is-enabled "$1"; }
active_state() { unit_state is-active "$1"; }
# Read one key instead of sourcing the file: states saved by older versions can
# hold a stray "unknown" line that would run as a command.
state_value() { sed -n "s/^$1=//p" "$STATE" | head -n 1; }
service_state() { printf 'enabled=%s active=%s' "$(enabled_state "$1")" "$(active_state "$1")"; }

status() {
  say "Boot timing:"
  systemd-analyze || true
  say ""
  say "Slowest units:"
  systemd-analyze blame --no-pager 2>/dev/null | head -15 || true
  say ""
  say "Critical chain:"
  systemd-analyze critical-chain --no-pager 2>/dev/null | head -25 || true
  say ""
  say "Loader timeout: $(loader_timeout)s"
  say "LSPCON option active this boot: $(grep -qF "$LSPCON_OPT" /proc/cmdline 2>/dev/null && echo yes || echo no)"
  say "NetworkManager-wait-online: $(service_state "$NM_WAIT")"
  say "Docker service: $(service_state "$DOCKER")"
  say "Docker socket: $(service_state "$DOCKER_SOCKET")"
  say "LSPCON errors this boot: $(journalctl -b -k --no-pager 2>/dev/null | grep -c 'LSPCON init failed' || true)"
}

apply() {
  local ts timeout containers
  need_root
  ts="$(date +%Y%m%d-%H%M%S)"
  mkdir -p "$STATE_DIR"
  if [ -e "$STATE" ]; then
    say "boot-tune: state already exists at $STATE"
    say "boot-tune: run revert first if you want to reapply"
    exit 1
  fi
  if [ -r "$LOADER_CONF" ]; then
    cp -a "$LOADER_CONF" "$STATE_DIR/loader.conf.$ts"
  fi
  if [ -r /etc/kernelstub/configuration ]; then
    cp -a /etc/kernelstub/configuration "$STATE_DIR/kernelstub-configuration.$ts"
  fi
  timeout="$(loader_timeout)"
  containers="$(docker ps -q 2>/dev/null | wc -l || true)"
  if [ "${containers:-0}" -gt 0 ]; then
    say "boot-tune: Docker has running containers; stop them before switching to socket activation"
    exit 1
  fi
  {
    printf 'BOOT_TIMEOUT=%s\n' "$timeout"
    printf 'NM_WAIT_ENABLED=%s\n' "$(enabled_state "$NM_WAIT")"
    printf 'NM_WAIT_ACTIVE=%s\n' "$(active_state "$NM_WAIT")"
    printf 'DOCKER_ENABLED=%s\n' "$(enabled_state "$DOCKER")"
    printf 'DOCKER_ACTIVE=%s\n' "$(active_state "$DOCKER")"
    printf 'DOCKER_SOCKET_ENABLED=%s\n' "$(enabled_state "$DOCKER_SOCKET")"
    printf 'DOCKER_SOCKET_ACTIVE=%s\n' "$(active_state "$DOCKER_SOCKET")"
    printf 'TIMESTAMP=%s\n' "$ts"
  } > "$STATE"

  say "boot-tune: adding $LSPCON_OPT"
  kernelstub -a "$LSPCON_OPT"

  say "boot-tune: systemd-boot timeout $timeout -> 1"
  bootctl set-timeout 1

  say "boot-tune: disabling $NM_WAIT"
  systemctl disable --now "$NM_WAIT" >/dev/null 2>&1 || true

  say "boot-tune: enabling Docker socket activation"
  systemctl enable "$DOCKER_SOCKET" >/dev/null 2>&1 || true
  systemctl start "$DOCKER_SOCKET" >/dev/null 2>&1 || true
  systemctl disable --now "$DOCKER" >/dev/null 2>&1 || true

  say "boot-tune: applied. Reboot when convenient and compare:"
  say "  systemd-analyze"
  say "  systemd-analyze blame | head"
  say "  journalctl -b -k | grep -c 'LSPCON init failed'"
  say "Revert with: sudo $SELF revert"
}

revert() {
  local BOOT_TIMEOUT NM_WAIT_ENABLED DOCKER_ENABLED DOCKER_SOCKET_ENABLED TIMESTAMP
  need_root
  [ -f "$STATE" ] || { echo "boot-tune: no state file; nothing to revert" >&2; exit 1; }
  BOOT_TIMEOUT="$(state_value BOOT_TIMEOUT)"
  NM_WAIT_ENABLED="$(state_value NM_WAIT_ENABLED)"
  DOCKER_ENABLED="$(state_value DOCKER_ENABLED)"
  DOCKER_SOCKET_ENABLED="$(state_value DOCKER_SOCKET_ENABLED)"
  TIMESTAMP="$(state_value TIMESTAMP)"

  say "boot-tune: removing $LSPCON_OPT"
  kernelstub -d "$LSPCON_OPT" >/dev/null 2>&1 || true

  if [ -f "$STATE_DIR/loader.conf.$TIMESTAMP" ]; then
    say "boot-tune: restoring loader.conf"
    cp -a "$STATE_DIR/loader.conf.$TIMESTAMP" "$LOADER_CONF"
    # apply stored the timeout in an EFI variable that overrides loader.conf.
    # Clear it, or set the old value where bootctl cannot clear it.
    bootctl set-timeout "" >/dev/null 2>&1 \
      || bootctl set-timeout "${BOOT_TIMEOUT:-3}" \
      || say "boot-tune: WARN could not reset the boot menu timeout"
  else
    say "boot-tune: restoring systemd-boot timeout ${BOOT_TIMEOUT:-3}"
    bootctl set-timeout "${BOOT_TIMEOUT:-3}" \
      || say "boot-tune: WARN could not reset the boot menu timeout"
  fi

  if [ "${NM_WAIT_ENABLED:-unknown}" = enabled ]; then
    say "boot-tune: re-enabling $NM_WAIT"
    systemctl enable --now "$NM_WAIT" >/dev/null 2>&1 || true
  fi
  if [ "${DOCKER_ENABLED:-unknown}" = enabled ]; then
    say "boot-tune: re-enabling $DOCKER"
    systemctl enable --now "$DOCKER" >/dev/null 2>&1 || true
  fi
  if [ "${DOCKER_SOCKET_ENABLED:-unknown}" != enabled ]; then
    systemctl disable --now "$DOCKER_SOCKET" >/dev/null 2>&1 || true
  fi

  if [ -f "$STATE_DIR/kernelstub-configuration.$TIMESTAMP" ]; then
    cp -a "$STATE_DIR/kernelstub-configuration.$TIMESTAMP" /etc/kernelstub/configuration
  fi
  rm -f "$STATE"
  say "boot-tune: reverted. Reboot to restore the previous boot behaviour."
}

case "${1:-status}" in
  status) status ;;
  apply) apply ;;
  revert) revert ;;
  *) echo "usage: boot-tune.sh [status|apply|revert]" >&2; exit 2 ;;
esac
