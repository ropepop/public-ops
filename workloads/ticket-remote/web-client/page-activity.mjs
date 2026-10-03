// This independent checker refreshes versions; it never measures viewing time.
export const ACTIVITY_INTERVAL_MS = 15000;
export class PageActivity {
  constructor({ config, fetch = globalThis.fetch.bind(globalThis),
    visible = () => !document.hidden, online = () => navigator.onLine !== false,
    diagnostic = () => {}, reload = () => location.reload(),
    setTimer = (callback, delay) => setTimeout(callback, delay), clearTimer = timer => clearTimeout(timer) }) {
    Object.assign(this, { config, fetch, visible, online, diagnostic, reload, setTimer, clearTimer });
    this.stopped = false;
    this.pendingVersion = '';
  }
  async version(version) {
    if (typeof version !== 'string' || !version || version === this.config.pageVersion) return;
    this.pendingVersion = version;
    if (!this.stopped && this.visible() && this.online()) {
      this.stop();
      this.reload();
    }
  }
  wake() { return this.tick(); }
  tick() {
    if (this.pendingVersion) { void this.version(this.pendingVersion); }
    if (this.stopped || !this.visible() || !this.online()) return Promise.resolve();
    if (this.flight) return this.flight;
    this.flight = this.check().catch(() => {
      if (!this.stopped) this.diagnostic('activity_delivery_failed');
    }).finally(() => { this.flight = null; });
    return this.flight;
  }
  async check() {
    const abort = new AbortController();
    this.requestAbort = abort;
    let timer;
    try {
      const timeout = new Promise((_, reject) => {
        timer = this.setTimer(() => { abort.abort(); reject(Error('version_timeout')); }, 10000);
      });
      const payload = await Promise.race([timeout, (async () => {
        const response = await this.fetch('/api/v1/activity', {
          method: 'POST', credentials: 'same-origin', cache: 'no-store', signal: abort.signal
        });
        if (!response.ok) throw Error('version_unavailable');
        return response.json();
      })()]);
      if (!this.stopped) await this.version(payload.serverVersion);
    } finally { this.clearTimer(timer); this.requestAbort = null; }
  }
  stop() { this.stopped = true; this.requestAbort?.abort(); }
}
