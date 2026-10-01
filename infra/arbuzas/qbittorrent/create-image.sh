#!/usr/bin/env bash
# Retained former owner for new-image creation. Remove after independent
# successful fully allocated 25 GiB creation proof; host free space is the gate.
set -euo pipefail
[[ $EUID == 0 && $# == 2 ]] || { echo 'creation requires native storage owner and inherited lock' >&2; exit 1; }
NATIVE_TOOL=$1
LOCK_FD=$2
[[ $LOCK_FD =~ ^[0-9]+$ && $(readlink "/proc/self/fd/${LOCK_FD}") == /run/lock/arbuzas-qbittorrent-storage.lock ]] || { echo 'missing inherited storage lock' >&2; exit 1; }
flock -n "$LOCK_FD" || { echo 'storage lock is not held' >&2; exit 1; }
BASE_DIR="/srv/example.invalid/qbittorrent"
MOUNT_DIR="${BASE_DIR}/storage"
PAYLOAD_DIR="${MOUNT_DIR}/payload"
IMAGE_FILE="${BASE_DIR}/downloads.ext4"
MARKER_FORMAT="arbuzas-qbittorrent-volume-v1"
IMAGE_SIZE_BYTES=26843545600
FILESYSTEM_LABEL="ARBUZAS_QBT"

TEMP_IMAGE=""
TRANSACTION_DIR="${BASE_DIR}/.storage-creation"
TRANSACTION_OWNER="${TRANSACTION_DIR}/owner"
TRANSACTION_STATE="${TRANSACTION_DIR}/state"
TRANSACTION_FORMAT="arbuzas-qbittorrent-storage-creation-v1"

fail() {
  printf 'qBittorrent storage: %s\n' "$*" >&2
  exit 1
}

cleanup() {
  if [[ -d "${TRANSACTION_DIR}" && ! -L "${TRANSACTION_DIR}" && -f "${TRANSACTION_OWNER}" && ! -L "${TRANSACTION_OWNER}" ]] \
    && grep -Fx "${TRANSACTION_FORMAT}" "${TRANSACTION_OWNER}" >/dev/null 2>&1; then
    rm -rf -- "${TRANSACTION_DIR}"
  fi
}
trap cleanup EXIT

directory_has_entries() {
  [[ -d "$1" ]] && [[ -n "$(find "$1" -mindepth 1 -maxdepth 1 -print -quit)" ]]
}

verify_image_path() { "$NATIVE_TOOL" verify-image --image-file "$1"; }

create_image() {
  [[ ! -e "${IMAGE_FILE}" ]] || fail "image appeared while preparing storage; refusing to overwrite it"
  if findmnt -rn -M "${MOUNT_DIR}" >/dev/null 2>&1; then
    fail "${MOUNT_DIR} is already a mount while ${IMAGE_FILE} is absent"
  fi
  if directory_has_entries "${MOUNT_DIR}"; then
    fail "${MOUNT_DIR} is nonempty; refusing to hide or adopt existing data"
  fi

  if [[ -e "${TRANSACTION_DIR}" || -L "${TRANSACTION_DIR}" ]]; then
    [[ -d "${TRANSACTION_DIR}" && ! -L "${TRANSACTION_DIR}" ]] || fail "unsafe interrupted storage transaction: ${TRANSACTION_DIR}"
    [[ -f "${TRANSACTION_OWNER}" && ! -L "${TRANSACTION_OWNER}" ]] || fail "unowned interrupted storage transaction: ${TRANSACTION_DIR}"
    grep -Fx "${TRANSACTION_FORMAT}" "${TRANSACTION_OWNER}" >/dev/null || fail "unknown interrupted storage transaction: ${TRANSACTION_DIR}"
    if [[ -f "${TRANSACTION_STATE}" ]] && grep -Fx 'complete' "${TRANSACTION_STATE}" >/dev/null; then
      TEMP_IMAGE="${TRANSACTION_DIR}/downloads.ext4"
      verify_image_path "${TEMP_IMAGE}"
    else
      rm -rf -- "${TRANSACTION_DIR}"
    fi
  fi

  if [[ -z "${TEMP_IMAGE}" ]]; then
    (umask 0077; mkdir "${TRANSACTION_DIR}")
    printf '%s\n' "${TRANSACTION_FORMAT}" > "${TRANSACTION_OWNER}"
    install -d -m 0750 "${TRANSACTION_DIR}/seed/payload/.incomplete"
    {
      printf 'format=%s\n' "${MARKER_FORMAT}"
      printf 'size_bytes=%s\n' "${IMAGE_SIZE_BYTES}"
    } > "${TRANSACTION_DIR}/seed/payload/.arbuzas-qbittorrent-volume"
    chmod 0444 "${TRANSACTION_DIR}/seed/payload/.arbuzas-qbittorrent-volume"
    : > "${TRANSACTION_DIR}/seed/payload/.incomplete/.ignore"
    chmod 0640 "${TRANSACTION_DIR}/seed/payload/.incomplete/.ignore"

    TEMP_IMAGE="${TRANSACTION_DIR}/downloads.ext4"
    (umask 0077; : > "${TEMP_IMAGE}")
    fallocate -l "${IMAGE_SIZE_BYTES}" "${TEMP_IMAGE}"
    mkfs.ext4 -q -F -m 0 -L "${FILESYSTEM_LABEL}" -d "${TRANSACTION_DIR}/seed" "${TEMP_IMAGE}"
    # Re-allocate any ranges the formatter may have discarded from the regular file.
    fallocate -l "${IMAGE_SIZE_BYTES}" "${TEMP_IMAGE}"
    verify_image_path "${TEMP_IMAGE}"
    printf 'complete\n' > "${TRANSACTION_STATE}"
  fi

  if ! ln "${TEMP_IMAGE}" "${IMAGE_FILE}"; then
    fail "could not install the new image without overwriting an existing path"
  fi
  rm -rf -- "${TRANSACTION_DIR}"
  TEMP_IMAGE=""
}


create_image
