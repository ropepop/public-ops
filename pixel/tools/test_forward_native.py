#!/usr/bin/env python3
"""Native loopback SSH regression; requires installed sshd/lsof, installs nothing.

Run: python3 pixel/tools/test_forward_native.py [path/to/transport.sh]
The optional path permits checking a saved pre-fix transport without changing it.
"""

import os
from pathlib import Path
import pwd
import shlex
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import threading
import time


def main():
    ssh = shutil.which("ssh", path="/usr/bin:/bin")
    sshd = shutil.which("sshd", path="/usr/sbin:/usr/local/sbin:/usr/bin:/bin")
    keygen = shutil.which("ssh-keygen", path="/usr/bin:/bin")
    lsof = shutil.which("lsof", path="/usr/sbin:/usr/bin:/usr/local/bin:/bin")
    if not all((ssh, sshd, keygen, lsof)):
        print("UNAVAILABLE: native SSH forwarding test needs installed OpenSSH client/server and lsof")
        return 77
    transport = Path(sys.argv[1] if len(sys.argv) > 1 else Path(__file__).with_name("transport.sh")).resolve()
    failures = []
    os.umask(0o077)
    with tempfile.TemporaryDirectory(prefix="pixel-forward-native-", dir="/tmp") as directory, \
            tempfile.TemporaryDirectory(prefix="pf-") as long_directory:
        root = Path(directory)
        forward = Path(long_directory) / "forward"
        user = pwd.getpwuid(os.getuid()).pw_name
        for name in ("host", "client"):
            subprocess.run([keygen, "-q", "-t", "ed25519", "-N", "", "-f", str(root / name)],
                           check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=5)
        (root / "authorized").write_bytes((root / "client.pub").read_bytes())
        with socket.socket() as reservation:
            reservation.bind(("127.0.0.1", 0))
            server_port = reservation.getsockname()[1]
        (root / "sshd_config").write_text(
            f"ListenAddress 127.0.0.1\nPort {server_port}\nHostKey {root}/host\n"
            f"AuthorizedKeysFile {root}/authorized\nPidFile {root}/sshd.pid\nAllowUsers {user}\n"
            "PasswordAuthentication no\nKbdInteractiveAuthentication no\nUsePAM no\n"
            "StrictModes no\nPermitRootLogin yes\nAllowTcpForwarding local\n")
        host_key = (root / "host.pub").read_text().split()
        (root / "known_hosts").write_text(f"[127.0.0.1]:{server_port} {host_key[0]} {host_key[1]}\n")
        (root / "client_config").write_text("Host *\n  GatewayPorts yes\n")
        (root / "bin").mkdir()
        wrapper = root / "bin" / "ssh"
        wrapper.write_text(f"#!/bin/sh\nexec {shlex.quote(ssh)} -F {shlex.quote(str(root / 'client_config'))} \"$@\"\n")
        wrapper.chmod(0o700)
        environment = {key: value for key, value in os.environ.items() if not key.startswith("PIXEL_")}
        for key in ("SSH_AUTH_SOCK", "SSH_AGENT_PID"):
            environment.pop(key, None)
        environment.update(
            PATH=f"{root}/bin:{os.environ['PATH']}", PIXEL_TRANSPORT="ssh",
            PIXEL_TRANSPORT_RESOLVED="ssh", PIXEL_SSH_HOST="127.0.0.1",
            PIXEL_SSH_PORT=str(server_port), PIXEL_SSH_USER=user,
            PIXEL_SSH_IDENTITY_FILE=str(root / "client"),
            PIXEL_SSH_KNOWN_HOSTS_FILE=str(root / "known_hosts"),
            PIXEL_TRANSPORT_FORWARD_DIR=str(forward),
            PIXEL_TRANSPORT_CONTROL_DIR=str(root / "control"),
            PIXEL_SSH_CONNECT_TIMEOUT_SEC="2", PIXEL_TRANSPORT_COMMAND_TIMEOUT_SEC="5")

        def owner(operation, *ports):
            return subprocess.run(
                ["bash", "-c", 'set -eu; source "$1"; pixel_transport_mark_ready; shift; "$@"',
                 "native-forward-test", str(transport), operation, *map(str, ports)],
                env=environment, capture_output=True, timeout=8)

        with (root / "server.log").open("wb") as log:
            server = subprocess.Popen([sshd, "-D", "-e", "-f", str(root / "sshd_config")],
                                      stdout=log, stderr=log, start_new_session=True)
            try:
                deadline = time.monotonic() + 3
                while time.monotonic() < deadline and server.poll() is None:
                    try:
                        with socket.create_connection(("127.0.0.1", server_port), timeout=0.1):
                            break
                    except OSError:
                        time.sleep(0.05)
                authenticated = subprocess.run(
                    [ssh, "-F", "/dev/null", "-o", "BatchMode=yes", "-o", "IdentitiesOnly=yes", "-o", "StrictHostKeyChecking=yes",
                     "-o", f"UserKnownHostsFile={root}/known_hosts", "-i", str(root / "client"),
                     "-p", str(server_port), f"{user}@127.0.0.1", "printf native-auth-ok"],
                    env=environment, capture_output=True, timeout=5)
                if authenticated.returncode or authenticated.stdout != b"native-auth-ok":
                    raise RuntimeError("native disposable SSH server did not authenticate; forwarding was not tested")

                with socket.socket() as occupied:
                    occupied.bind(("127.0.0.1", 0))
                    occupied.listen()
                    port = occupied.getsockname()[1]
                    if owner("pixel_transport_forward_start", port, server_port).returncode == 0:
                        failures.append("occupied local port reported success")
                    owner("pixel_transport_forward_stop", port)
                    with socket.create_connection(("127.0.0.1", port), timeout=1):
                        pass  # Stopping the failed forward must preserve the unrelated listener.

                with socket.socket() as target:
                    target.bind(("127.0.0.1", 0))
                    target.listen()
                    target.settimeout(3)
                    with socket.socket() as reservation:
                        reservation.bind(("127.0.0.1", 0))
                        port = reservation.getsockname()[1]
                    forwarded = owner("pixel_transport_forward_start", port, target.getsockname()[1])
                    if forwarded.returncode:
                        raise RuntimeError("native forward failed despite available port and authenticated server: " +
                                           forwarded.stderr.decode(errors="replace").strip())
                    payload = b"pixel-native-forward-regression"

                    def echo():
                        with target.accept()[0] as connection:
                            connection.sendall(connection.recv(128))

                    responder = threading.Thread(target=echo)
                    responder.start()
                    with socket.create_connection(("127.0.0.1", port), timeout=3) as connection:
                        connection.sendall(payload)
                        if connection.recv(128) != payload:
                            failures.append("forwarded bytes changed")
                    responder.join(timeout=3)
                    if responder.is_alive():
                        raise RuntimeError("native forwarding target did not complete")
                    listeners = subprocess.run(
                        [lsof, "-nP", "-a", f"-iTCP:{port}", "-sTCP:LISTEN", "-F", "n"],
                        capture_output=True, timeout=3, check=True)
                    addresses = [line for line in listeners.stdout.decode().splitlines() if line.startswith("n")]
                    if addresses != [f"n127.0.0.1:{port}"]:
                        failures.append("inherited GatewayPorts widened the listener")
                    owner("pixel_transport_forward_stop", port)
                    if any(forward.iterdir()):
                        failures.append("owned forward socket survived stop")
                    try:
                        with socket.create_connection(("127.0.0.1", port), timeout=0.2):
                            failures.append("owned listener survived stop")
                    except OSError:
                        pass
            finally:
                try:
                    owner("pixel_transport_forward_cleanup")
                finally:
                    if server.poll() is None:
                        os.killpg(server.pid, signal.SIGTERM)
                    server.wait(timeout=5)
    for failure in failures:
        print(f"FAIL: {failure}")
    if not failures:
        print("PASS: native SSH forwards exact bytes, fails on occupied ports, stays loopback-only and cleans up")
    return bool(failures)


if __name__ == "__main__":
    raise SystemExit(main())
