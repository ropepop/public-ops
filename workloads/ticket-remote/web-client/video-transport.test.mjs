import test from 'node:test';
import assert from 'node:assert/strict';
import vm from 'node:vm';
import {build} from 'esbuild';

const bundle = await build({stdin:{contents:"export * from './video-transport.mjs'; export {MediaSession} from './media-session.mjs';",resolveDir:new URL('.',import.meta.url).pathname},bundle:true,write:false,format:'iife',globalName:'transport'});
function fixture() {
  const sockets = [];
  let now = 100;
  class WebSocket {
    static OPEN = 1;
    constructor(url, protocols) { this.url=String(url);this.protocols=[...protocols];this.readyState=0;this.closed=0;this.sent=[];sockets.push(this); }
    send(raw) { this.sent.push(JSON.parse(raw)); }
    close() { this.closed++;this.readyState=3; }
  }
  class VideoDecoder {
    constructor({ output }) { this.output = output; }
    configure() { this.state = 'configured'; }
    close() { this.state = 'closed'; }
    decode({ timestamp }) { this.output({ timestamp, close() {} }); }
  }
  class EncodedVideoChunk {
    constructor({ timestamp }) { this.timestamp = timestamp; }
  }
  const context = vm.createContext({URL,ArrayBuffer,performance:{now:()=>now},WebSocket,VideoDecoder,EncodedVideoChunk,crypto,location:{href:'https://ticket.example.test/',protocol:'https:'},document:{visibilityState:'visible',hidden:false}});
  context.window=context;
  vm.runInContext(bundle.outputFiles[0].text,context);
  return {context,sockets,transport:context.transport,advance:ms=>{ now += ms; }};
}
const config={authenticated:true,pageVersion:'page',assetVersion:'asset',startupRunOrigin:`ticket.startup.${'a'.repeat(32)}`};

test('early transport retains the newest picture and transfers one socket; normal opening uses the same wire contract', () => {
  const {transport,sockets}=fixture();
  transport.startEarlyVideo(config);
  const socket=sockets[0];
  assert.equal(socket.binaryType,'arraybuffer');
  assert.equal(socket.url,'wss://ticket.example.test/api/v1/stream?page_version=page&asset_version=asset&visibility=visible');
  assert.deepEqual(socket.protocols,['ticket.video.v1',config.startupRunOrigin]);
  socket.onopen();
  const probe=socket.sent[0];
  assert.equal(probe.type,'clock_probe');assert.equal(probe.configGeneration,0);
  socket.onmessage({data:JSON.stringify({...probe,type:'clock_probe_result'})});
  const first=new ArrayBuffer(100),newest=new ArrayBuffer(101);
  socket.onmessage({data:first});socket.onmessage({data:newest});
  const early=transport.takeEarlyVideo();
  assert.equal(early.socket,socket);assert.equal(early.frame,newest);
  assert.equal(early.clockReply.message.probeId,probe.probeId);
  assert.equal(transport.takeEarlyVideo(),null);
  transport.closeEarlyVideo();assert.equal(socket.closed,0,'transferred socket remains with its new owner');
  transport.createVideoSocket(config);
  assert.equal(sockets[1].url,socket.url);assert.deepEqual(sockets[1].protocols,socket.protocols);
});

test('early startup respects authentication and trial visibility/takeover, while invalid text closes the socket', () => {
  const {transport,sockets,context}=fixture();
  transport.startEarlyVideo({...config,authenticated:false});
  transport.startEarlyVideo({...config,trial:{status:'trial_active',needsTakeover:true}});
  context.document.hidden=true;
  transport.startEarlyVideo({...config,trial:{status:'trial_active'}});
  assert.equal(sockets.length,0);
  context.document.hidden=false;
  transport.startEarlyVideo({...config,trial:{status:'result',resultDeliveryAllowed:true,pageId:'trial-page'}});
  assert.equal(new URL(sockets[0].url).searchParams.get('trial_page'),'trial-page');
  sockets[0].onmessage({data:'{'});assert.equal(sockets[0].closed,1);
});

const serverAt = 1_800_000_000_000_000;
const openingTimes = { serverReceiveUnixMicros: serverAt, serverSendUnixMicros: serverAt + 1000 };

function viewer(buffered = false, connectDelay = 0) {
  const {transport,sockets,advance}=fixture();
  const decoded = [], candidates = [], failures = [];
  const media = new transport.MediaSession(config, {
    onFrame: (_frame, picture) => decoded.push(picture.sequence),
    onCandidate: (_frame, picture) => candidates.push(picture.sequence),
    onFailure: reason => failures.push(reason)
  });
  const early = buffered ? transport.prepareVideo(config) : null;
  if (!early) media.open();
  const socket = sockets[0];
  advance(connectDelay);
  socket.readyState = 1;
  socket.onopen();
  const message = value => socket.onmessage({ data: JSON.stringify(value) });
  return {
    advance, decoded, candidates, failures, media, message,
    adopt: () => media.open(early),
    opening: samples => message({ type: 'opening', openingClass: 'warm', ...samples }),
    config: (streamEpoch, feedbackConfigGeneration) => message({ type: 'config', streamEpoch,
      feedbackConfigGeneration, frameEnvelope: 'tsf3', feedbackVersion: 2, controlCodeHandoffVersion: 1, frameDependencyMode: 'all_intra',
      fps: 1, sourceFps: 1, keyframeIntervalFrames: 1, width: 994, height: 2046 }),
    clockReply() {
      const request = socket.sent.findLast(item => item.type === 'clock_probe');
      assert.ok(request);
      message({ ...request, type: 'clock_probe_result', ...openingTimes });
    },
    picture(epoch, sequence, capturedAt = serverAt - 10000) {
      // Independent Annex B SPS, PPS and IDR headers. WebCodecs is the only decoded-frame stub.
      const nal = [0,0,1,0x67,0x42,0,0x1e,0,0,1,0x68,0x80,0,0,1,0x65,0x80];
      const raw = new ArrayBuffer(93 + nal.length);
      const view = new DataView(raw);
      view.setUint32(0, 0x54534633);
      view.setUint8(4, 1);
      [epoch, sequence, sequence, 1, capturedAt, capturedAt + 1000, capturedAt + 2000,
        capturedAt + 3000, capturedAt + 4000, 1, 1000]
        .forEach((value,i) => view.setBigUint64(5 + i * 8, BigInt(value)));
      new Uint8Array(raw, 93).set(nal);
      socket.onmessage({ data: raw });
    }
  };
}

test('a warm picture decodes before the regular clock reply, which is still required after an epoch change', () => {
  for (const buffered of [true, false]) {
    const stream = viewer(buffered);
    stream.advance(30);
    stream.opening(openingTimes);
    stream.config(7, 1);
    stream.picture(7, 1);
    if (buffered) {
      stream.advance(10);
      stream.adopt();
    }
    assert.deepEqual(stream.decoded, [1]);

    stream.config(8, 2);
    stream.opening(openingTimes);
    stream.picture(8, 2);
    assert.deepEqual(stream.decoded, [1]);
    stream.advance(10);
    stream.clockReply();
    assert.deepEqual(stream.decoded, [1, 2]);
    assert.deepEqual(stream.failures, []);
  }
});

test('missing, malformed or delayed opening times fall back to the regular clock without accepting a stale picture', () => {
  for (const [samples, delay] of [[{}, 30], [{ ...openingTimes, serverSendUnixMicros: serverAt - 1 }, 30], [openingTimes, 3000]]) {
    const stream = viewer();
    stream.advance(delay);
    stream.opening(samples);
    stream.config(7, 1);
    stream.picture(7, 1);
    assert.deepEqual(stream.decoded, []);
    stream.advance(10);
    stream.clockReply();
    assert.deepEqual(stream.decoded, [1]);
    stream.picture(7, 2, serverAt - 3_100_000);
    assert.deepEqual(stream.decoded, [1]);
    assert.deepEqual(stream.failures, []);
  }
});

test('a tighter regular probe can still validate a picture held by the opening age bound', () => {
  const stream = viewer(false, 900);
  stream.advance(10);
  stream.opening(openingTimes);
  stream.config(7, 1);
  stream.picture(7, 1, serverAt - 2_500_000);
  assert.deepEqual(stream.decoded, []);
  stream.advance(10);
  stream.clockReply();
  assert.deepEqual(stream.decoded, [1]);
  assert.deepEqual(stream.failures, []);
});

test('an exact private result waits for the regular clock even when ordinary pictures can already decode', async () => {
  const stream = viewer();
  stream.advance(15);
  stream.opening(openingTimes);
  stream.config(7, 1);
  stream.picture(7, 1);
  const request = { version: 1, requestId: 'private-fixture', configGeneration: 1 };
  const armed = stream.media.armResult(request.requestId);
  stream.message({ type: 'control_code_armed', ...request });
  await armed;
  stream.message({ type: 'control_code_candidate', ...request, streamEpoch: '7', frameSequence: '2',
    ackDeadlineUnixMillis: serverAt / 1000 + 20000 });
  stream.picture(7, 2);
  assert.deepEqual(stream.decoded, [1]);
  assert.deepEqual(stream.candidates, []);
  stream.clockReply();
  assert.deepEqual(stream.decoded, [1, 2]);
  assert.deepEqual(stream.candidates, [2]);
});
