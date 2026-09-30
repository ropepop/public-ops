#!/usr/bin/env python3
"""Real qBittorrent/container acceptance on a Docker host, using only owned data.

Requires existing image names as arguments. Never reads production configuration,
uses production mounts, exposes a public listener, or connects to torrent peers.
"""
import argparse
import hashlib
import ipaddress
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time
import urllib.parse
import urllib.request
import uuid


def docker(*args, check=True):
    result = subprocess.run(["docker", *args], check=check, capture_output=True, text=True)
    return result.stdout.strip()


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


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--housekeeper-image", required=True)
    parser.add_argument("--qbit-image", required=True)
    args = parser.parse_args()
    identifier = "housekeeper-e2e-" + uuid.uuid4().hex[:12]
    network, qbit, keeper = identifier, identifier + "-qbit", identifier + "-keeper"
    for image in (args.housekeeper_image, args.qbit_image):
        docker("image", "inspect", image)
    with tempfile.TemporaryDirectory(prefix=identifier + "-") as root:
        root = Path(root)
        config, downloads = root / "config", root / "downloads"
        (config / "qBittorrent").mkdir(parents=True)
        downloads.mkdir()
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
        info = {b"name": payload.name.encode(), b"length": len(data), b"piece length": 16384,
                b"pieces": hashlib.sha1(data).digest(), b"private": 1}
        torrent = bencode({b"info": info})
        torrent_hash = hashlib.sha1(bencode(info)).hexdigest()
        created = []
        network_created = False
        try:
            docker("network", "create", "--internal", network)
            network_created = True
            created.append(qbit)
            docker("run", "-d", "--name", qbit, "--network", network,
                   "--network-alias", "test-qbit", "--cpus", "0.5", "--memory", "256m",
                   "--memory-swap", "256m",
                   "-e", f"PUID={os.getuid()}", "-e", f"PGID={os.getgid()}", "-e", "WEBUI_PORT=8080",
                   "-v", f"{config}:/config", "-v", f"{downloads}:/downloads", args.qbit_image)
            api = base_url(qbit, 8080)
            version = eventually("disposable qBittorrent responds", lambda: request(api, "/api/v2/app/version"))
            assert json.loads(request(api, "/api/v2/torrents/info")) == []
            boundary = "housekeeper-e2e-upload"
            fields = {"savepath":"/downloads", "stopped":"true", "paused":"true", "skip_checking":"false",
                      "contentLayout":"NoSubfolder", "autoTMM":"false"}
            body = b"".join(f'--{boundary}\r\nContent-Disposition: form-data; name="{key}"\r\n\r\n{value}\r\n'.encode()
                            for key, value in fields.items())
            body += (f'--{boundary}\r\nContent-Disposition: form-data; name="torrents"; filename="proof.torrent"\r\n'
                     'Content-Type: application/x-bittorrent\r\n\r\n').encode() + torrent + f"\r\n--{boundary}--\r\n".encode()
            request(api, "/api/v2/torrents/add", body=body, content_type="multipart/form-data; boundary=" + boundary)

            def current():
                torrents = json.loads(request(api, "/api/v2/torrents/info"))
                assert all(t["hash"] == torrent_hash for t in torrents)
                return torrents[0] if torrents else None

            eventually("private test torrent added", current)
            request(api, "/api/v2/torrents/recheck", {"hashes":torrent_hash})
            eventually("tiny payload checked and stopped", lambda: (t := current()) and t["completed"] == len(data) and t["state"].startswith("stopped"))

            def start_keeper(delete=False):
                if keeper not in created:
                    created.append(keeper)
                docker("run", "-d", "--name", keeper, "--network", network,
                       "--cpus", "0.2", "--memory", "128m", "--memory-swap", "128m", "--pids-limit", "64",
                       "--read-only", "--cap-drop", "ALL", "--security-opt", "no-new-privileges:true",
                       "--user", f"{os.getuid()}:{os.getgid()}",
                       "-v", f"{downloads}:/downloads:ro", "-e", "QBITTORRENT_URL=http://test-qbit:8080",
                       "-e", "SOFT_CAP_BYTES=1000000000000000", "-e", "POLL_INTERVAL=200ms",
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
            for container in reversed(created):
                docker("rm", "-f", "-v", container, check=False)
                assert not docker("ps", "-aq", "--filter", "name=^/" + container + "$")
            if network_created:
                docker("network", "rm", network)
        print("PASS only disposable containers/network removed; unrelated payload preserved", flush=True)


if __name__ == "__main__":
    main()
