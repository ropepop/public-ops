export function createVideoSocket(config) {
  const url = new URL('/api/v1/stream', location.href);
  url.protocol = location.protocol === 'https:' ? 'wss:' : 'ws:';
  url.searchParams.set('page_version', config.pageVersion);
  url.searchParams.set('asset_version', config.assetVersion);
  url.searchParams.set('visibility', document.visibilityState);
  if (config.trial?.pageId) url.searchParams.set('trial_page', config.trial.pageId);
  const protocols = ['ticket.video.v1'];
  if (/^ticket\.startup\.[0-9a-f]{32}$/.test(config.startupRunOrigin || '')) protocols.push(config.startupRunOrigin);
  const socket = new WebSocket(url, protocols);
  socket.binaryType = 'arraybuffer';
  return socket;
}

export function prepareVideo(config) {
  const startedAt = performance.now();
  const socket = createVideoSocket(config);
  const early = { socket, startedAt, config: null, frame: null, frameReceivedAt: null, opening: null, openingReceivedAt: null,
    sliderNotice: null, frameSliderNotice: null, probe: null, clockReply: null };
  socket.onopen = () => {
    const id = crypto.randomUUID(), wall = Date.now() * 1000, at = performance.now();
    try {
      socket.send(JSON.stringify({ type: 'clock_probe', version: 1, probeId: id,
        configGeneration: 0, clientSendUnixMicros: wall }));
      early.probe = { id, wall, at, configGeneration: 0 };
    } catch { /* The viewer can calibrate after adopting the socket. */ }
  };
  socket.onmessage = ({ data }) => {
    const receivedAt = performance.now();
    if (typeof data === 'string' && data.length <= 65536) {
      try {
        const message = JSON.parse(data);
        const { type } = message;
        if (type === 'config') {
          early.config = data;
          early.frame = early.frameReceivedAt = early.sliderNotice = early.frameSliderNotice = null;
        }
        if (type === 'opening' && !early.opening) {
          early.opening = data;
          early.openingReceivedAt = receivedAt;
        }
        if (type === 'ticket_slider_frame') early.sliderNotice = data;
        if (type === 'clock_probe_result' && message.probeId === early.probe?.id) {
          early.clockReply = { message, at: receivedAt };
        }
      } catch { socket.close(); }
    } else if (data instanceof ArrayBuffer && data.byteLength <= 2 * 1024 * 1024 + 93) {
      early.frame = data;
      early.frameReceivedAt = receivedAt;
      early.frameSliderNotice = early.sliderNotice;
      early.sliderNotice = null;
    }
  };
  return early;
}

export function startEarlyVideo(config) {
  if (!config.authenticated || !window.WebSocket || (config.trial && (document.hidden || config.trial.needsTakeover || (config.trial.status !== 'trial_active' && !config.trial.resultDeliveryAllowed)))) return;
  window.TICKET_EARLY_VIDEO = prepareVideo(config);
}

export function takeEarlyVideo() {
  const early = window.TICKET_EARLY_VIDEO;
  window.TICKET_EARLY_VIDEO = null;
  return early;
}

export function closeEarlyVideo() {
  takeEarlyVideo()?.socket?.close();
}
