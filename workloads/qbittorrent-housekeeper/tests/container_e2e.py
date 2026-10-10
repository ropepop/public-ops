#!/usr/bin/env python3
"""Real qBittorrent/container acceptance on a Docker host, using only owned data.

Requires existing image names as arguments. Never reads production configuration,
uses production mounts, exposes a public listener, or connects to torrent peers.
"""
import argparse
from contextlib import contextmanager
import hashlib
import ipaddress
import json
import os
from pathlib import Path
import signal
import subprocess
import tempfile
import time
import urllib.parse
import urllib.request
import uuid


def docker(*args, check=True):
    result = subprocess.run(["docker", *args], check=check, capture_output=True, text=True, timeout=60)
    return result.stdout.strip()


@contextmanager
def temporary_downloads(path):
    path.mkdir()
    try:
        subprocess.run(["mount", "-t", "tmpfs", "-o", "size=64m,mode=0755", "tmpfs", str(path)], check=True)
        yield path
    finally:
        if os.path.ismount(path):
            subprocess.run(["umount", "--", str(path)], check=True)


def bencode(value):
    if isinstance(value, int):
        return f"i{value}e".encode()
    if isinstance(value, bytes):
        return str(len(value)).encode() + b":" + value
    return b"d" + b"".join(bencode(k) + bencode(v) for k, v in sorted(value.items())) + b"e"


def request(base, path, form=None, body=None, content_type=None):
    if form is not None:
        body = urllib.parse.urlencode(form).encode()
        content_type = "application/x-www-form-urlencoded"
    headers = {"Referer": base, "Origin": base}
    if content_type:
        headers["Content-Type"] = content_type
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    with opener.open(urllib.request.Request(base + path, data=body, headers=headers), timeout=3) as response:
        return response.read()


def eventually(label, check, seconds=30):
    deadline = time.monotonic() + seconds
    last = None
    while time.monotonic() < deadline:
        try:
            last = check()
            if last:
                print(f"PASS {label}", flush=True)
                return last
        except (OSError, ValueError) as error:
            last = str(error)
        time.sleep(0.1)
    raise AssertionError(f"{label}: {last}")


def base_url(container, port):
    address = docker("inspect", "--format", "{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}", container)
    assert ipaddress.ip_address(address).is_private, address
    return f"http://{address}:{port}"


def add_torrent(api, name, data):
    piece_length = 16384
    info = {b"name": name.encode(), b"length": len(data), b"piece length": piece_length,
            b"pieces": b"".join(hashlib.sha1(data[i:i + piece_length]).digest()
                                for i in range(0, len(data), piece_length)), b"private": 1}
    boundary = "housekeeper-e2e-upload"
    fields = {"savepath":"/downloads", "stopped":"true", "paused":"true", "skip_checking":"false",
              "contentLayout":"NoSubfolder", "autoTMM":"false"}
    body = b"".join(f'--{boundary}\r\nContent-Disposition: form-data; name="{key}"\r\n\r\n{value}\r\n'.encode()
                    for key, value in fields.items())
    body += (f'--{boundary}\r\nContent-Disposition: form-data; name="torrents"; filename="proof.torrent"\r\n'
             'Content-Type: application/x-bittorrent\r\n\r\n').encode() + bencode({b"info": info}) + f"\r\n--{boundary}--\r\n".encode()
    request(api, "/api/v2/torrents/add", body=body, content_type="multipart/form-data; boundary=" + boundary)
    return hashlib.sha1(bencode(info)).hexdigest()


def pressure_reclamation(api, downloads, start_keeper, keeper):
    unit = 1024 * 1024
    oldest, remaining = downloads / "oldest.bin", downloads / "remaining.bin"
    oldest.write_bytes(b"a" * (8 * unit))
    remaining.write_bytes(b"b" * (12 * unit))
    rows = lambda: {row["hash"]: row for row in json.loads(request(api, "/api/v2/torrents/info"))}
    oldest_hash = add_torrent(api, oldest.name, oldest.read_bytes())
    eventually("oldest pressure torrent added", lambda: oldest_hash in rows())
    request(api, "/api/v2/torrents/recheck", {"hashes": oldest_hash})
    first = eventually("oldest pressure torrent checked", lambda: (row := rows().get(oldest_hash))
                       and row["completed"] == 8 * unit and row)
    eventually("distinct torrent add times", lambda: int(time.time()) > first["added_on"])
    remaining_hash = add_torrent(api, remaining.name, remaining.read_bytes())
    eventually("remaining pressure torrent added", lambda: remaining_hash in rows())
    request(api, "/api/v2/torrents/recheck", {"hashes": remaining_hash})
    eventually("remaining pressure torrent checked", lambda: (row := rows().get(remaining_hash))
               and row["completed"] == 12 * unit)
    health = start_keeper(cap=21 * unit)
    eventually("both original torrents admitted", lambda: all(
        "retention-admitted" in rows().get(h, {}).get("tags", "") for h in (oldest_hash, remaining_hash)))

    with oldest.open("rb") as held:
        waiting_hash = add_torrent(api, "waiting.bin", b"c" * (6 * unit))
        eventually("oldest torrent removed while its file remains open",
                   lambda: oldest_hash not in rows() and not oldest.exists())
        assert os.fstat(held.fileno()).st_nlink == 0, "fixture did not hold an unlinked file"
        assert os.fstat(held.fileno()).st_blocks * 512 == 8 * unit

        def observe_waiting_polls():
            previous = json.loads(request(health, "/status"))["last_success"]
            for _ in range(3):
                def next_poll():
                    status = json.loads(request(health, "/status"))
                    if status["last_success"] == previous:
                        return None
                    current = rows()
                    assert remaining_hash in current, "extra pressure eviction while deleted file is still open"
                    assert current[waiting_hash]["state"].startswith("stopped"), "admitted before physical reclamation"
                    assert "retention-waiting" in current[waiting_hash]["tags"]
                    assert status["healthy"]
                    return status["last_success"]
                previous = eventually("fresh poll preserves remaining torrent and waits", next_poll)

        observe_waiting_polls()
        docker("restart", keeper)
        eventually("health after restart with unreclaimed blocks",
                   lambda: json.loads(request(health, "/healthz"))["healthy"])
        observe_waiting_polls()

    eventually("waiting torrent admitted after held file closes", lambda: (row := rows().get(waiting_hash))
               and "retention-admitted" in row["tags"] and "retention-waiting" not in row["tags"]
               and not row["state"].startswith("stopped"))
    assert remaining.read_bytes() == b"b" * (12 * unit)
    assert set(rows()) == {remaining_hash, waiting_hash}
    print("PASS open-file reclamation waits safely across polls and restart", flush=True)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--housekeeper-image", required=True)
    parser.add_argument("--qbit-image", required=True)
    args = parser.parse_args()
    assert os.uname().sysname == "Linux" and os.geteuid() == 0, "run on a Linux Docker host as root for an isolated tmpfs"
    def interrupted(signum, _frame):
        signal.signal(signal.SIGTERM, signal.SIG_IGN)
        signal.signal(signal.SIGHUP, signal.SIG_IGN)
        raise SystemExit(128 + signum)
    signal.signal(signal.SIGTERM, interrupted)
    signal.signal(signal.SIGHUP, interrupted)
    identifier = "housekeeper-e2e-" + uuid.uuid4().hex[:12]
    network, qbit, keeper = identifier, identifier + "-qbit", identifier + "-keeper"
    for image in (args.housekeeper_image, args.qbit_image):
        docker("image", "inspect", image)
    with tempfile.TemporaryDirectory(prefix=identifier + "-") as root, temporary_downloads(Path(root) / "downloads") as downloads:
        root = Path(root)
        config = root / "config"
        (config / "qBittorrent").mkdir(parents=True)
        (downloads / ".arbuzas-qbittorrent-volume").write_text("disposable integration test\n")
        payload = downloads / "rust-migration-test.bin"
        data = b"housekeeper-disposable-end-to-end-proof\n" * 100
        payload.write_bytes(data)
        sentinel = downloads / "unrelated-must-remain.bin"
        sentinel.write_bytes(b"untouched")
        (config / "qBittorrent" / "qBittorrent.conf").write_text(r"""[LegalNotice]
Accepted=true

[BitTorrent]
Session\DHTEnabled=false
Session\PeXEnabled=false
Session\LSDEnabled=false
Session\DefaultSavePath=/downloads
Session\TorrentContentRemoveOption=Delete

[Preferences]
WebUI\Address=*
WebUI\Port=8080
WebUI\LocalHostAuth=false
WebUI\AuthSubnetWhitelist=0.0.0.0/0
WebUI\AuthSubnetWhitelistEnabled=true
WebUI\HostHeaderValidation=false
WebUI\CSRFProtection=false
WebUI\AlternativeUIEnabled=false
Connection\UPnP=false
""")
        created = []
        network_created = False
        try:
            network_created = True
            docker("network", "create", "--internal", network)
            created.append(qbit)
            docker("run", "-d", "--name", qbit, "--network", network,
                   "--network-alias", "test-qbit", "--cpus", "0.5", "--memory", "256m",
                   "--memory-swap", "256m",
                   "-e", f"PUID={os.getuid()}", "-e", f"PGID={os.getgid()}", "-e", "WEBUI_PORT=8080",
                   "-v", f"{config}:/config", "-v", f"{downloads}:/downloads", args.qbit_image)
            api = base_url(qbit, 8080)
            version = eventually("disposable qBittorrent responds", lambda: request(api, "/api/v2/app/version"))
            assert json.loads(request(api, "/api/v2/torrents/info")) == []
            torrent_hash = add_torrent(api, payload.name, data)

            def current():
                torrents = json.loads(request(api, "/api/v2/torrents/info"))
                assert all(t["hash"] == torrent_hash for t in torrents)
                return torrents[0] if torrents else None

            eventually("private test torrent added", current)
            request(api, "/api/v2/torrents/recheck", {"hashes":torrent_hash})
            eventually("tiny payload checked and stopped", lambda: (t := current()) and t["completed"] == len(data) and t["state"].startswith("stopped"))

            def start_keeper(delete=False, cap=1000000000000000):
                if keeper not in created:
                    created.append(keeper)
                docker("run", "-d", "--name", keeper, "--network", network,
                       "--cpus", "0.2", "--memory", "128m", "--memory-swap", "128m", "--pids-limit", "64",
                       "--read-only", "--cap-drop", "ALL", "--security-opt", "no-new-privileges:true",
                       "--user", f"{os.getuid()}:{os.getgid()}",
                       "-v", f"{downloads}:/downloads:ro", "-e", "QBITTORRENT_URL=http://test-qbit:8080",
                       "-e", f"SOFT_CAP_BYTES={cap}", "-e", "POLL_INTERVAL=200ms",
                       "-e", "MIN_COMPLETED_AGE=" + ("0" if delete else "168h"),
                       "-e", "MIN_RATIO=" + ("0" if delete else "1"), args.housekeeper_image)
                health = base_url(keeper, 9091)
                eventually("housekeeper healthy", lambda: json.loads(request(health, "/healthz"))["healthy"])
                return health

            health = start_keeper()
            eventually("real torrent admitted and started", lambda: (t := current()) and "retention-admitted" in t["tags"]
                       and "retention-waiting" not in t["tags"] and not t["state"].startswith("stopped"))
            assert payload.read_bytes() == data
            request(api, "/api/v2/torrents/stop", {"hashes":torrent_hash})
            eventually("manual stop applied", lambda: current()["state"].startswith("stopped"))
            time.sleep(0.7)
            assert current()["state"].startswith("stopped"), "manual stop was overridden"
            docker("restart", keeper)
            eventually("health after restart", lambda: json.loads(request(health, "/healthz"))["healthy"])
            time.sleep(0.5)
            assert current()["state"].startswith("stopped"), "restart replayed admission"
            print("PASS manual stop survives later polls and restart", flush=True)
            resources = docker("stats", "--no-stream", "--format", "{{json .}}", keeper)
            docker("rm", "-f", keeper)
            start_keeper(delete=True)
            eventually("whole torrent and actual payload deleted", lambda: current() is None and not payload.exists())
            docker("rm", "-f", keeper)
            pressure_reclamation(api, downloads, start_keeper, keeper)
            assert sentinel.read_bytes() == b"untouched"
            assert (downloads / ".arbuzas-qbittorrent-volume").is_file()
            print(json.dumps({"qbit_version":version.decode(), "housekeeper_image":args.housekeeper_image,
                              "qbit_image":args.qbit_image,"resources":json.loads(resources)}), flush=True)
        except Exception:
            for container in created:
                if container == keeper:
                    print(docker("logs", "--tail", "30", container, check=False), flush=True)
                else:
                    print(docker("inspect", "--format", "{{json .State}}", container, check=False), flush=True)
            raise
        finally:
            cleanup_errors = []
            for container in reversed(created):
                try:
                    docker("rm", "-f", "-v", container, check=False)
                    assert not docker("ps", "-aq", "--filter", "name=^/" + container + "$")
                except Exception as error:
                    cleanup_errors.append(error)
            if network_created:
                try:
                    if docker("network", "ls", "--filter", f"name=^{network}$", "--format", "{{.Name}}"):
                        docker("network", "rm", network)
                except Exception as error:
                    cleanup_errors.append(error)
            if cleanup_errors:
                raise RuntimeError(f"fixture cleanup failed for {identifier}") from cleanup_errors[0]
        print("PASS only disposable containers/network removed; unrelated payload preserved", flush=True)


if __name__ == "__main__":
    main()
