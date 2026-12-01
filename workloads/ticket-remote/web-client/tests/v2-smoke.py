r"""Manual Ticket viewer check using a synthetic phone and real H.264 decoding.

Run python3 web-client/tests/v2-smoke.py, then
open http://127.0.0.1:4176/ in Brave. Request and dismiss a synthetic control
code. On an HDR display, repeat with HDR enabled at 6×. Ctrl-C stops the fixture.

To regenerate the test frame from this directory, run

    ffmpeg -loglevel error -f lavfi -i smptebars=size=540x1080:rate=1 \
      -frames:v 1 -c:v libx264 -profile:v baseline -pix_fmt yuv420p \
      -f h264 pipe:1 > smpte-bars.h264
"""
import base64
import json
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
STATIC = ROOT / 'internal/web/static'
PICTURE = base64.b64encode(Path(__file__).with_name('smpte-bars.h264').read_bytes()).decode()
CONFIG = dict(authenticated=True, pageVersion='ticket-v2-smoke', assetVersion='ticket-v2-smoke',
              ticketId='test-ticket', sessionId='test-session', email='user@example.invalid',
              accountScopeId='a' * 64, backendId='pixel', spacetime=dict(host='ws://127.0.0.1:4176', database='test'),
              experimentalMediaBootstrap=dict(preferenceKnown=True, enabled=False, capability=dict(selectedDisplayBoost=4)))
SCRIPT = r'''
window.testErrors = [];
window.addEventListener('error', e => window.testErrors.push(e.message));
window.addEventListener('unhandledrejection', e => window.testErrors.push(String(e.reason)));
const bytes = Uint8Array.from(atob('__PICTURE__'), c => c.charCodeAt(0));
let seq = 0, feedback = null, handlers = null, code = null, actions = [], generated = false, armedRequest = '', ackDeadline = 0;
let ready = true, hdr = false, boost = 4;
function state() {
  const now = Date.now(), mono = performance.now();
  return { controlClock: { serverUpperAtReceipt: now, receivedWall: now, receivedMonotonic: mono },
    phoneControlState: { ready, reason: '', busy: !ready, view: 'unactivated_detail', sessionId: 'pc-smoke', sessionGeneration: 1,
      contextRevision: 'pc-smoke:1', observedAt: new Date(now - 20).toISOString(), expiresAt: new Date(now + 2980).toISOString(),
      leftBasisPoints: 1000, topBasisPoints: 7000, rightBasisPoints: 9000, bottomBasisPoints: 7800 },
    memberLimits: { effectiveLimited: false, registrationAllowed: true, registrationCount: 0, registrationLimit: 5, registrationIntervalSeconds: 15,
      openingAllowed: true, openingCount: 0, openingLimit: 5, openingWindowSeconds: 1800,
      controlCodeAllowed: true, controlCodeCount: 0, controlCodeLimit: 5, controlCodeWindowSeconds: 2700 },
    memberHDR: { enabled: hdr }, memberHDRBoost: { accountProjectionAvailable: true, selectedDisplayBoost: boost },
    viewerPresence: [{ publicId: 'test' }], viewerCount: 1, ticketActions: actions, controlCodeRequests: code ? [code] : [] };
}
function publish() { handlers?.onState?.(state()); }
class TestSocket {
  static OPEN = 1;
  constructor() {
    this.readyState = 0;
    setTimeout(() => {
      this.readyState = 1;
      this.onopen?.();
      this.message({ type: 'config', serverVersion: 'ticket-v2-smoke', width: 540, height: 1080,
        streamEpoch: 7, frameEnvelope: 'tsf3', feedbackVersion: 2, feedbackConfigGeneration: 9,
        controlCodeHandoffVersion: 1, frameDependencyMode: 'all_intra', fps: 1, sourceFps: 1, keyframeIntervalFrames: 1 });
      this.picture();
      this.timer = setInterval(() => this.picture(), 1000);
    }, 30);
  }
  message(value) { this.onmessage?.({ data: JSON.stringify(value) }); }
  picture() {
    if (this.readyState !== 1) return;
    const raw = new ArrayBuffer(93 + bytes.length), view = new DataView(raw), now = Date.now() * 1000;
    view.setUint32(0, 0x54534633); view.setUint8(4, 1); seq++;
    [7, seq, seq, 1, now - 40000, now - 30000, now - 20000, now - 10000, now, 1, 1000]
      .forEach((v, i) => view.setBigUint64(5 + i * 8, BigInt(v)));
    new Uint8Array(raw, 93).set(bytes);
    if (generated && code && !code.captureAcknowledged && armedRequest === code.requestId) {
      this.message({ type: 'control_code_candidate', version: 1, requestId: code.requestId, streamEpoch: '7',
        frameSequence: String(seq), configGeneration: 9, ackDeadlineUnixMillis: ackDeadline ||= Date.now() + 20000 });
    }
    this.onmessage?.({ data: raw });
    if (generated && code && !code.captureAcknowledged) {
      code = { ...code, status: 'succeeded', captureRequired: true, resultFrameEpoch: '7', resultMinFrameSequence: String(seq),
        resultMarkerRevision: `7:${seq}`, resultExpiresAt: new Date(Date.now() + 60000).toISOString() };
      publish();
    }
  }
  send(value) {
    const message = JSON.parse(value);
    if (message.type === 'control_code_arm') {
      armedRequest = message.requestId;
      queueMicrotask(() => this.message({ ...message, type: 'control_code_armed' }));
    }
    if (message.type === 'control_code_disarm' && armedRequest === message.requestId) armedRequest = '';
    if (message.type === 'clock_probe') {
      const received = Date.now() * 1000;
      setTimeout(() => this.message({ ...message, type: 'clock_probe_result', serverReceiveUnixMicros: received,
        serverSendUnixMicros: received }), 2);
    }
    if (message.type === 'stream_feedback') feedback = message;
  }
  close() { this.readyState = 3; clearInterval(this.timer); }
}
window.WebSocket = TestSocket;
const realFetch = window.fetch.bind(window);
window.fetch = (input, options) => typeof input === 'string' && input.startsWith('/api/v1/auth/session?projection=') ?
  Promise.resolve(new Response(JSON.stringify({ ok: true,
    ...(input.endsWith('viewer') ? { spacetime: { token: 'test' } } : {}) }))) : realFetch(input, options);
window.TicketSpacetime = { create: (_, callbacks) => {
  handlers = callbacks;
  return {
    connect() { callbacks.onSnapshotApplied(); callbacks.onStatus('live'); publish(); },
    close() {}, heartbeat() {}, recordActivityTick: async () => {}, refreshLimitState: async () => publish(),
    async requestTicketActionV3(args, beforeSubmit) {
      beforeSubmit?.();
      ready = false; actions = [{ ...args, status: 'running' }]; publish();
      setTimeout(() => {
        ready = true;
        const registering = ['open_latest_and_register', 'register_current'].includes(args.target);
        const currentView = registering ? 'activated_current' :
          args.target === 'show_recent_activated' ? 'recent_activated' : 'latest_unactivated';
        actions = [{ ...args, status: 'succeeded', phase: registering ? 'activation_proven' : 'complete', currentView }];
        publish();
      }, 500);
    },
    async requestControlCode(_, __, beforeSubmit, id) {
      beforeSubmit?.(); ackDeadline = 0;
      ready = false; code = { requestId: id, status: 'running', captureRequired: false, cleanupPending: true }; publish();
      setTimeout(() => { generated = true; }, 300);
    },
    async confirmControlCodeBrowserCapture(id, epoch, sequence, revision) {
      if (code?.requestId !== id || code.resultMarkerRevision !== revision || `${epoch}:${sequence}` !== revision) throw new Error('result_marker_mismatch');
      code = { ...code, captureRequired: false, captureAcknowledged: true, cleanupPending: false };
      ready = true; publish();
    },
    async closeControlCode() { code = { ...code, status: 'closed', captureRequired: false, cleanupPending: false }; ready = true; publish(); },
    async setHDRPreference(value) { hdr = value; publish(); },
    async setHDRDisplayBoost(value) { boost = value; publish(); }
  };
} };
setInterval(publish, 1000);
// Visible fixture status, separate from production UI and safe to inspect through DOM.
setInterval(() => {
  let status = document.getElementById('fixtureStatus');
  if (!status) { status = document.createElement('pre'); status.id = 'fixtureStatus'; document.body.append(status); }
  status.textContent = JSON.stringify({ errors: window.testErrors, feedback, code });
}, 250);
'''.replace('__PICTURE__', PICTURE)

class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        route = self.path.split('?')[0]
        if route == '/':
            page = (STATIC / 'index.html.tmpl').read_text()
            if page.count('{{earlyMediaScript}}') != 1:
                raise RuntimeError('Expected one early-media hook in the Ticket viewer')
            early_media = (STATIC / 'early-media.js').read_text()
            page = page.replace('{{earlyMediaScript}}', SCRIPT + '\n' + early_media)
            page = page.replace('{{.ConfigJSON}}', json.dumps(CONFIG)).replace('{{.Nonce}}', '').replace('{{.AssetVersion}}', 'smoke')
            page = page.replace('{{if .IsAdmin}}', '').replace('{{end}}', '')
            data, mime = page.encode(), 'text/html; charset=utf-8'
        elif route == '/static/spacetime-client.js':
            # The inline fixture installed its synthetic SDK before early media started.
            data, mime = b'', 'text/javascript'
        elif route.startswith('/static/'):
            path = (STATIC / route.removeprefix('/static/')).resolve()
            if not path.is_relative_to(STATIC) or not path.is_file():
                self.send_error(404)
                return
            data = path.read_bytes()
            mime = {'.js': 'text/javascript', '.css': 'text/css', '.svg': 'image/svg+xml'}.get(path.suffix, 'application/octet-stream')
        else:
            self.send_error(404); return
        self.send_response(200)
        self.send_header('Content-Type', mime)
        self.send_header('Cache-Control', 'no-store')
        self.end_headers()
        self.wfile.write(data)
    def log_message(self, *args): pass

HTTPServer(('127.0.0.1', 4176), Handler).serve_forever()
