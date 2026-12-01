import { startEarlyVideo } from './video-transport.mjs';

// Open before the app loads; transfer only configuration and the newest picture.
const config = window.TICKET_REMOTE_CONFIG;
startEarlyVideo(config);
if (config.authenticated && !config.trial && !document.hidden) {
  const host = config.spacetime?.host;
  if (host?.startsWith('https://')) {
    const link = document.createElement('link');
    link.rel = 'preconnect';
    link.href = new URL(host).origin;
    link.crossOrigin = 'anonymous';
    document.head.append(link);
  }
  const controller = new AbortController();
  const startedAt = performance.now();
  const cancel = () => controller.abort();
  const onVisibility = () => { if (document.hidden) cancel(); };
  document.addEventListener('visibilitychange', onVisibility);
  window.addEventListener('pagehide', cancel, { once: true });
  const response = fetch('/api/v1/auth/session?projection=viewer', { cache: 'no-store', signal: controller.signal });
  void response.catch(() => {});
  window.TICKET_EARLY_SESSION = { controller, response, cancel, startedAt, onVisibility };
}
