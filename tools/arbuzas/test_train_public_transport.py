#!/usr/bin/env python3
"""Exercise the generated Train probe against a real, connection-counting server.

Run with the host's Requests installation, or locally:
uv run --with requests==2.32.3 python tools/example.invalid/test_train_public_transport.py
"""
import ast
import argparse
from collections import Counter
import hashlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import socket
import ssl
import subprocess
import sys
import tempfile
import threading
import time


class NativeSession:
    """Run the production transport directly without a test-only CLI mode."""
    def __init__(self, binary, root, ca=None):
        self.child = subprocess.Popen([str(binary), root] + ([str(ca)] if ca else []), stdin=subprocess.PIPE,
                                      stdout=subprocess.PIPE, text=True)

    def fetch(self, path, method='GET', body=None, headers=None, follow_redirects=True):
        fields = [method, path, str(follow_redirects).lower(),
                  '-' if body is None else body.encode().hex()]
        for key, value in (headers or {}).items():
            fields += [key, value]
        self.child.stdin.write('\t'.join(fields) + '\n')
        self.child.stdin.flush()
        response_headers = {}
        status, content = None, None
        while True:
            line = self.child.stdout.readline().rstrip('\n')
            if line == 'END':
                break
            if line.startswith('ERROR '):
                error = line[6:]
                assert self.child.stdout.readline() == 'END\n'
                raise SystemExit(error)
            if line.startswith('STATUS '):
                status = int(line[7:])
            elif line.startswith('HEADER '):
                key, value = line[7:].split(' ', 1)
                response_headers[key] = bytes.fromhex(value).decode()
            elif line.startswith('BODY '):
                content = bytes.fromhex(line[5:])
            else:
                raise AssertionError(f'native transport exited: {line!r}')
        return status, response_headers, content

    def close(self):
        self.child.stdin.close()
        assert self.child.wait(timeout=5) == 0


def compile_native(root, source=None):
    source = source or Path(__file__).parent / 'go/cmd/arbuzas-public-validate/http.go'
    # The private driver changes only its CA; transport/deadlines/retries remain production code.
    (root / 'http.go').write_bytes(source.read_bytes())
    (root / 'go.mod').write_bytes((Path(__file__).parent / 'go/go.mod').read_bytes())
    (root / 'main.go').write_text(r'''package main

import (
	"bufio"
	"crypto/tls"
	"crypto/x509"
	"encoding/hex"
	"fmt"
	"os"
	"strings"
)

func main() {
	s := newSession(os.Args[1])
	defer s.close()
	if len(os.Args) > 2 {
		roots, _ := x509.SystemCertPool()
		if roots == nil {
			roots = x509.NewCertPool()
		}
		raw, err := os.ReadFile(os.Args[2])
		if err != nil {
			panic(err)
		}
		if !roots.AppendCertsFromPEM(raw) {
			panic("invalid fixture CA")
		}
		s.transport.TLSClientConfig = &tls.Config{RootCAs: roots}
	}
	scanner := bufio.NewScanner(os.Stdin)
	scanner.Buffer(make([]byte, 4096), 1<<24)
	for scanner.Scan() {
		parts := strings.Split(scanner.Text(), "\t")
		var data *string
		if parts[3] != "-" {
			raw, err := hex.DecodeString(parts[3])
			if err != nil {
				panic(err)
			}
			str := string(raw)
			data = &str
		}
		var headers [][2]string
		for i := 4; i < len(parts); i += 2 {
			headers = append(headers, [2]string{parts[i], parts[i+1]})
		}
		var r response
		var err error
		if parts[0] == "POST-PLAIN" {
			r, err = s.postPlain(parts[1], *data)
		} else {
			r, err = s.fetch(parts[1], parts[0], data, headers, parts[2] != "false")
		}
		if err != nil {
			fmt.Println("ERROR", err)
		} else {
			fmt.Println("STATUS", r.status)
			for k, v := range r.headers {
				fmt.Println("HEADER", k, hex.EncodeToString([]byte(v)))
			}
			fmt.Println("BODY", hex.EncodeToString(r.body))
		}
		fmt.Println("END")
	}
	if scanner.Err() != nil {
		panic(scanner.Err())
	}
}
''')
    binary = root / 'driver'
    import os
    env = os.environ | {'GOENV': 'off', 'GOFLAGS': '', 'GOWORK': 'off', 'CGO_ENABLED': '0',
                        'GOTOOLCHAIN': 'go1.26.10', 'GOOS': '', 'GOARCH': '', 'GOAMD64': 'v1'}
    subprocess.run(['go', 'build', '-buildvcs=false', '-trimpath', '-o', str(binary), '.'],
                   cwd=root, env=env, check=True)
    return binary


def check(script_path, workload, native=None):
    script = Path(script_path).read_text()
    helper = script.split('public_probe_transport_python() {', 1)[1].split('validate_remote_train_public_hardening() {', 1)[0]
    helper = 'public_probe_transport_python() {' + helper
    name = f'validate_remote_{workload}_public_hardening'
    function = script.split(name + '() {', 1)[1]
    function = helper + name + '() {' + function.split(
        f'validate_remote_{workload}_anonymous_data_denial() {{', 1)[0]
    generated = subprocess.check_output(['bash', '-c', function + '''
validate_remote_probe() { printf '%s' "$3"; }
ARBUZAS_TRAIN_BOT_HOSTNAME=example.test
ARBUZAS_SATIKSME_BOT_HOSTNAME=example.test
''' + name + ' /release\n'], text=True)
    source = generated.split("<<'PY'\n", 1)[1].split('\nPY\n', 1)[0]
    tree = ast.parse(source)
    tree.body = [node for node in tree.body if isinstance(node, (
        ast.Import, ast.ImportFrom, ast.FunctionDef)) or (
        isinstance(node, ast.Assign) and any(
            isinstance(target, ast.Name) and target.id == 'session'
            for target in node.targets))]
    probe = {}
    exec(compile(tree, '<generated-train-probe>', 'exec'), probe)
    connections = []
    calls = Counter()
    commits = []
    body = b'asset bytes\x00\xff'

    class Server(ThreadingHTTPServer):
        daemon_threads = True

        def get_request(self):
            connection, address = super().get_request()
            connections.append(connection)
            return connection, address

    class Handler(BaseHTTPRequestHandler):
        protocol_version = 'HTTP/1.1'

        def log_message(self, *args):
            pass

        def do_GET(self):
            calls[(self.command, self.path)] += 1
            count = calls[(self.command, self.path)]
            payload = self.rfile.read(int(self.headers.get('Content-Length', 0)))
            if self.path == '/post-commit-drop':
                commits.append(payload)
                self.connection.shutdown(socket.SHUT_RDWR)
                self.close_connection = True
                return
            if self.path.startswith('/fail') or (self.path in ('/drop', '/redirect-target') and count == 1):
                if self.path == '/redirect-target':
                    self.connection.sendall(b'HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\npartial')
                self.connection.shutdown(socket.SHUT_RDWR)
                self.close_connection = True
                return
            if self.path == '/pooled-delay': time.sleep(6)
            status = 302 if self.path in ('/redirect', '/redirect-drop') else 401 if self.path == '/denied' else 200
            self.send_response(status)
            self.send_header('Content-Length', str(len(body)))
            self.send_header('Location', '/redirect-target' if self.path == '/redirect-drop' else '/ok')
            self.send_header('Content-Security-Policy', 'frame-ancestors https://web.telegram.org')
            self.send_header('Content-Security-Policy', "frame-ancestors 'none'")
            self.send_header('Set-Cookie', 'probe=must-not-leak')
            self.send_header('Set-Cookie', 'second=also-private')
            self.send_header('X-Received-Cookie', self.headers.get('Cookie', ''))
            self.send_header('X-Received-Content-Type', self.headers.get('Content-Type', ''))
            self.end_headers()
            if self.command != 'HEAD':
                self.wfile.write(body)

        do_HEAD = do_POST = do_GET

    server = Server(('127.0.0.1', 0), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    probe['root'] = f'http://127.0.0.1:{server.server_port}'
    if native:
        probe['session'].close()
        probe['session'] = NativeSession(native, probe['root'])
        probe['fetch'] = probe['session'].fetch
    request = probe['request']
    try:
        for _ in range(3):
            status, headers, _ = request('/ok')
            assert status == 200
            assert headers['x-received-cookie'] == '', 'anonymous probe retained cookies'
            assert len(headers['set-cookie'].splitlines()) == 2
        assert probe['served_asset_hash']('test.bin') == hashlib.sha256(body).hexdigest()
        assert len(connections) == 1, 'page and asset probes did not reuse one connection'
        time.sleep(8)
        assert request('/pooled-delay')[0] == 200
        assert calls[('GET', '/pooled-delay')] == 1 and len(connections) == 1, 'idle pool time shortened the response deadline or closed a reusable connection'
        assert request('/redirect', follow_redirects=False)[0] == 302
        redirected = request('/redirect')
        assert redirected[0] == 200
        assert 'probe=must-not-leak' in redirected[1]['x-received-cookie'], 'redirect-local cookie was lost'
        assert request('/ok')[1]['x-received-cookie'] == '', 'redirect cookie leaked into next probe'
        assert request('/redirect-drop')[0] == 200, 'redirect target lost its read retry'
        assert calls[('GET', '/redirect-drop')] == 2, 'redirect journey retry count changed'
        assert calls[('GET', '/redirect-target')] == 2, 'redirect target retry count changed'
        assert request('/ok', method='HEAD')[2] == ''
        assert request('/denied')[0] == 401
        assert calls[('GET', '/denied')] == 1
        assert request('/drop')[0] == 200
        assert calls[('GET', '/drop')] == 2
        assert request('/ok', method='POST', body='{}', headers={'Content-Type': 'text/plain'})[1]['x-received-content-type'] == 'application/json'
        if native:
            assert probe['fetch']('/ok', method='POST-PLAIN', body='SELECT 1')[1]['x-received-content-type'] == 'text/plain'
        for method, attempts in [('GET', 2), ('HEAD', 2), ('POST', 1)]:
            try:
                request('/fail?private=redacted', method=method)
            except SystemExit as error:
                assert 'private' not in str(error) and 'redacted' not in str(error)
            else:
                raise AssertionError('transport failure was accepted')
            assert calls[(method, '/fail?private=redacted')] == attempts, (method, calls[(method, '/fail?private=redacted')], attempts)
        try:
            request('/post-commit-drop', method='POST', body='{"id":"one-owned-effect"}')
        except SystemExit:
            pass
        else:
            raise AssertionError('lost acknowledgement was accepted')
        assert commits == [b'{"id":"one-owned-effect"}'], 'ambiguous committed POST was replayed'
        for validator, args in [
            ('assert_no_store', ('/ok', headers)),
            ('assert_shell_framing', ('/ok', headers, True)),
        ]:
            before = calls.copy()
            try:
                probe[validator](*args)
            except SystemExit:
                pass
            else:
                raise AssertionError(f'{validator} accepted an unsafe response')
            assert calls == before, 'security assertion replayed a request'
        if not native:
            assert probe['session'].verify is True
    finally:
        if 'session' in probe:
            probe['session'].close()
        server.shutdown()
        server.server_close()
    print(f'PASS {workload} {"native" if native else "former"}: pooled page/assets, anonymous cookies, redirects, duplicate headers, bounded read retry, no POST replay')


def tls_denial(script, native, directory):
    """An actual untrusted TLS peer cannot be treated as an HTTP response."""
    key, cert = directory / 'key.pem', directory / 'cert.pem'
    subprocess.run(['openssl', 'req', '-x509', '-newkey', 'rsa:2048', '-nodes',
                    '-keyout', str(key), '-out', str(cert), '-days', '1',
                    '-subj', '/CN=localhost', '-addext', 'subjectAltName=DNS:localhost'],
                   check=True, capture_output=True)
    key.chmod(0o600)
    calls = []

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *_): pass
        def do_GET(self):
            calls.append(self.path)
            self.send_response(200)
            self.send_header('Content-Length', '0')
            self.end_headers()

    server = ThreadingHTTPServer(('127.0.0.1', 0), Handler)
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    context.load_cert_chain(cert, key)
    server.socket = context.wrap_socket(server.socket, server_side=True)
    worker = threading.Thread(target=server.serve_forever, daemon=True)
    worker.start()
    root = f'https://localhost:{server.server_port}'
    try:
        if native:
            session = NativeSession(native, root)
            try:
                session.fetch('/fail?private=redacted')
            except SystemExit as error:
                assert str(error).startswith('public transport: GET /fail TLS validation failed curl_code=')
                assert 'elapsed_millis=' in str(error) and 'private' not in str(error)
            else:
                raise AssertionError('untrusted TLS peer admitted')
            finally:
                session.close()
        else:
            source = Path(script).read_text().split("public_probe_transport_python() {", 1)[1].split('validate_remote_train_public_hardening() {', 1)[0]
            source = source.split("<<'PY'\n", 1)[1].split('\nPY\n', 1)[0]
            import urllib
            probe = {'root': root, 'urllib': urllib}
            exec(source, probe)
            try:
                probe['fetch']('/fail?private=redacted')
            except SystemExit as error:
                assert str(error) == 'public transport: GET /fail TLS validation failed'
            else:
                raise AssertionError('untrusted TLS peer admitted')
            finally:
                probe['session'].close()
        assert not calls, 'untrusted TLS request reached HTTP'
        print('PASS actual untrusted TLS denial and private-query redaction')
    finally:
        server.shutdown(); server.server_close(); worker.join()


def read_deadlines(script, native):
    """The real adapter bounds stalled reads; a committed POST is attempted once."""
    release, calls = threading.Event(), Counter()

    class Handler(BaseHTTPRequestHandler):
        protocol_version = 'HTTP/1.1'
        def log_message(self, *_): pass
        def do_GET(self):
            self.rfile.read(int(self.headers.get('Content-Length', 0)))
            calls[(self.command, self.path)] += 1
            if self.path == '/header-fragments':
                try:
                    self.connection.sendall(b'HTTP/1.1 200 OK\r\nX-Header: ')
                    release.wait(6); self.connection.sendall(b'one')
                    release.wait(6); self.connection.sendall(b'two\r\nContent-Length: 2\r\n\r\nok')
                except OSError:
                    pass
                self.close_connection = True
                return
            if self.path == '/partial-body':
                self.send_response(200)
                self.send_header('Content-Length', '100')
                self.end_headers()
                self.wfile.write(b'one byte received'); self.wfile.flush()
            release.wait(45)
            self.close_connection = True
        do_HEAD = do_POST = do_OPTIONS = do_GET

    server = ThreadingHTTPServer(('127.0.0.1', 0), Handler)
    server.daemon_threads = True
    worker = threading.Thread(target=server.serve_forever, daemon=True); worker.start()
    root = f'http://127.0.0.1:{server.server_port}'
    if native:
        session = NativeSession(native, root)
        fetch = session.fetch
    else:
        import urllib
        source = Path(script).read_text().split('public_probe_transport_python() {', 1)[1].split('validate_remote_train_public_hardening() {', 1)[0]
        source = source.split("<<'PY'\n", 1)[1].split('\nPY\n', 1)[0]
        probe = {'root': root, 'urllib': urllib}; exec(source, probe)
        session, fetch = probe['session'], probe['fetch']
    measured = []
    try:
        started = time.monotonic()
        status, _, data = fetch('/header-fragments', method='POST')
        assert status == 200 and data == b'ok', 'valid fragmented header was denied'
        assert 11 <= time.monotonic() - started <= 17
        assert calls[('POST', '/header-fragments')] == 1
        for method, path, attempts in [('GET', '/no-headers', 2), ('HEAD', '/no-headers', 2), ('POST', '/partial-body', 1), ('OPTIONS', '/no-headers', 1)]:
            started = time.monotonic()
            try:
                fetch(path, method=method, body='{}' if method == 'POST' else None)
            except SystemExit as error:
                assert 'failed' in str(error), error
            else:
                raise AssertionError('stalled response was accepted')
            elapsed = time.monotonic() - started
            assert 9 * attempts <= elapsed <= 14 * attempts, (method, elapsed)
            assert calls[(method, path)] == attempts, (method, calls)
            measured.append((method, round(elapsed, 2), attempts))
        print('PASS actual fragmented-header receipt, 10-second stalled-read deadline and wire attempts:', measured)
    finally:
        release.set(); session.close()
        server.shutdown(); server.server_close(); worker.join()


def setup_deadlines(native, directory, script=None):
    """A stalled TLS setup can reconnect only before any HTTP request was sent."""
    key, cert = directory / 'setup-key.pem', directory / 'setup-cert.pem'
    subprocess.run(['openssl', 'req', '-x509', '-newkey', 'rsa:2048', '-nodes',
                    '-keyout', str(key), '-out', str(cert), '-days', '1',
                    '-subj', '/CN=localhost', '-addext', 'subjectAltName=DNS:localhost'],
                   check=True, capture_output=True)
    key.chmod(0o600)
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    context.load_cert_chain(cert, key)
    release, calls = threading.Event(), []

    class Handler(BaseHTTPRequestHandler):
        protocol_version = 'HTTP/1.1'
        def log_message(self, *_): pass
        def do_OPTIONS(self):
            body = self.rfile.read(int(self.headers.get('Content-Length', 0)))
            calls.append((self.command, self.path, body))
            self.send_response(302 if self.path == '/redirect' else 200)
            self.send_header('Content-Length', '0')
            if self.path == '/redirect':
                self.send_header('Location', target)
            self.end_headers()
        do_POST = do_OPTIONS

    class Server(ThreadingHTTPServer):
        daemon_threads = True
        def __init__(self, stall):
            self.stall, self.accepted = stall, 0
            super().__init__(('127.0.0.1', 0), Handler)
        def process_request(self, connection, address):
            self.accepted += 1
            stalled = self.stall == 'all' or (self.stall == 'first' and self.accepted == 1)
            def serve():
                if stalled:
                    # Accept TCP but do not answer ClientHello. No HTTP reached
                    # this peer; a second real connection is independently counted.
                    release.wait(40)
                    self.shutdown_request(connection)
                    return
                try:
                    secured = context.wrap_socket(connection, server_side=True)
                except (ssl.SSLError, OSError):
                    self.shutdown_request(connection)
                    return
                super(Server, self).process_request_thread(secured, address)
            threading.Thread(target=serve, daemon=True).start()

    servers = []
    def session_for(root):
        if native:
            return NativeSession(native, root, cert), None
        import urllib
        source = Path(script).read_text().split('public_probe_transport_python() {', 1)[1].split('validate_remote_train_public_hardening() {', 1)[0]
        source = source.split("<<'PY'\n", 1)[1].split('\nPY\n', 1)[0]
        probe = {'root': root, 'urllib': urllib}; exec(source, probe)
        probe['session'].verify = str(cert)
        return probe['session'], probe['fetch']
    def start(stall):
        server = Server(stall)
        worker = threading.Thread(target=server.serve_forever, daemon=True)
        worker.start(); servers.append((server, worker))
        return server, f'https://localhost:{server.server_port}'
    measured = []
    try:
        for method in ('OPTIONS', 'POST'):
            calls.clear()
            server, root = start('first')
            session, former_fetch = session_for(root)
            fetch = session.fetch if native else former_fetch
            started = time.monotonic()
            try:
                response = fetch('/setup?private=redacted', method=method, body='{}')
                assert native and response[0] == 200
            except SystemExit as error:
                assert not native, error
                assert 'failed' in str(error) and 'private' not in str(error)
            finally:
                session.close()
            elapsed = time.monotonic() - started
            assert 9 <= elapsed <= 15, elapsed
            assert server.accepted == (2 if native else 1), server.accepted
            assert calls == ([(method, '/setup?private=redacted', b'{}')] if native else []), calls
            measured.append((method, round(elapsed, 2), server.accepted, len(calls)))
        calls.clear()
        stalled, target = start('all')
        origin, root = start('none')
        session, former_fetch = session_for(root)
        fetch = session.fetch if native else former_fetch
        started = time.monotonic()
        try:
            fetch('/redirect', method='OPTIONS')
        except SystemExit as error:
            assert 'failed' in str(error) and 'after 1 attempt(s)' in str(error), error
            if native:
                assert 'curl_code=28' in str(error), error
        else:
            raise AssertionError('redirect TLS stall was accepted')
        finally:
            session.close()
        elapsed = time.monotonic() - started
        assert 9 <= elapsed <= 15, elapsed
        assert origin.accepted == 1 and stalled.accepted == 1, (origin.accepted, stalled.accepted)
        assert calls == [('OPTIONS', '/redirect', b'')], calls
        measured.append(('redirect OPTIONS', round(elapsed, 2), origin.accepted + stalled.accepted, len(calls)))
        print(f'PASS {"native TLS setup retry, exactly one HTTP receipt" if native else "former TLS setup failure, zero HTTP receipts"}, redirect setup timeout without replay:', measured)
    finally:
        release.set()
        for server, worker in servers:
            server.shutdown(); server.server_close(); worker.join()


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('script', nargs='?', type=Path)
    parser.add_argument('--native', action='store_true', default=True)
    parser.add_argument('--former', dest='native', action='store_false')
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix='public-transport-') as raw:
        if args.script is None:
            args.script = Path(raw) / 'frozen-deploy.sh'
            args.script.write_bytes(subprocess.check_output(['git', 'show', 'e51fae56:tools/example.invalid/deploy.sh'], cwd=Path(__file__).resolve().parents[2]))
        native = compile_native(Path(raw)) if args.native else None
        for workload in ('train', 'satiksme'):
            check(args.script, workload, native)
        tls_denial(args.script, native, Path(raw))
        read_deadlines(args.script, native)
        setup_deadlines(native, Path(raw), args.script)
