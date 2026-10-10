import test from 'node:test';
import assert from 'node:assert/strict';
import vm from 'node:vm';
import { build } from 'esbuild';

test('client receives state without newer WebKit APIs and keeps heartbeat failures on their original connection', async () => {
  const bundle = await build({ entryPoints: [new URL('./src/index.ts', import.meta.url).pathname],
    bundle: true, write: false, format: 'iife', platform: 'browser', plugins: [{
      name: 'local-connection-fixture', setup(builder) {
        builder.onLoad({ filter: /src\/generated\/index.ts$/ }, () => ({
          contents: 'export const DbConnection = { builder: () => globalThis.fixtureBuilder() };', loader: 'js' }));
        builder.onLoad({ filter: /src\/csp-safe-codecs.ts$/ }, () => ({
          contents: 'export function installCspSafeSpacetimeCodecs() {}', loader: 'js' }));
      }
    }] });
  let openingProjectionPresent = true;
  const connections = [], statuses = [], states = [], calls = [];
  const ownLimits = { id: `fixture:${'a'.repeat(64)}:member-limits`, ticketId: 'fixture',
    ownerPublicId: '1xmu', registrationCount: 1, serverAt: new Date().toISOString() };
  const foreignLimits = { ...ownLimits, id: `fixture:${'b'.repeat(64)}:member-limits`,
    registrationCount: 2, serverAt: '2000-01-01T00:00:00Z' };
  const context = vm.createContext({ URL, setTimeout, clearTimeout, performance, console,
    DecompressionStream: undefined,
    fixtureBuilder() {
      const handlers = {}, subscription = {};
      const connection = { db: new Proxy({}, { has: () => true, get: (_target, name) => ({
        iter: () => ['ticketremoteMemberLimits', 'ticketremoteMemberLimitState'].includes(name)
          ? [foreignLimits, ownLimits] : name === 'ticketremoteMemberOpeningLimits' && openingProjectionPresent ? [{...foreignLimits, openingCount: 4}, {...ownLimits, openingCount: 1, openingAllowed: true}] : [] }) }),
        handlers, subscription, disconnect() {},
        reducers: {
          ticketremoteMemberRefreshLimitState: () => {
            calls.push(['limit_refresh']);
            const { promise, resolve } = vm.runInContext('Promise.withResolvers()', context);
            resolve();
            return promise;
          },
          ticketremoteMemberRefreshHdrState: () => Promise.resolve(),
          ticketremoteMemberRefreshHdrBoostState: () => Promise.resolve(),
          ticketremoteMemberSetStreamFocus: args => {
            calls.push(['heartbeat', connection, args]);
            return new Promise((_, reject) => { connection.rejectHeartbeat = reject; });
          }
        },
        subscriptionBuilder() {
          const builder = { onError(fn) { subscription.error=fn;return builder; },
            onApplied(fn) { subscription.applied=fn;return builder; },
            subscribe(queries) { subscription.queries=queries;return { unsubscribe() {} }; } };
          return builder;
        }
      };
      const builder = { withUri() { return builder; }, withDatabaseName() { return builder; }, withToken() { return builder; },
        withCompression(value) { calls.push(['compression', value]); return builder; },
        onConnect(fn) { handlers.connect=fn;return builder; }, onDisconnect(fn) { handlers.disconnect=fn;return builder; },
        onConnectError(fn) { handlers.error=fn;return builder; }, build() { connections.push(connection);return connection; } };
      return builder;
    }
  });
  context.window=context;
  vm.runInContext('Promise.withResolvers = undefined', context);
  vm.runInContext(bundle.outputFiles[0].text, context);
  const client=context.TicketSpacetime.create({ host:'https://fixture.invalid',database:'fixture',ticketId:'fixture',
    email:'user@example.invalid',sessionId:'fixture',accountScopeId:'a'.repeat(64),automaticReconnect:false },
    { onStatus: (...args) => statuses.push(args), onState: state => states.push(state) });
  client.connect();
  assert.deepEqual(calls.filter(([kind]) => kind === 'compression'), [['compression', 'none']]);
  const first=connections[0];first.handlers.connect(first);await Promise.resolve();
  first.subscription.applied();
  assert.equal(states.length, 1, 'subscription delivers state without DecompressionStream');
  assert.equal(states[0].memberLimits.registrationCount, 1, 'full account key excludes a colliding alias');
  assert.equal(states[0].memberLimits.openingCount, 1);
  assert(first.subscription.queries.includes('SELECT * FROM ticketremote_member_opening_limits'));
  assert(first.subscription.queries.includes('SELECT * FROM ticketremote_member_limits'));
  assert(!first.subscription.queries.some(query => query.includes('ticketremote_member_limit_state')));
  await new Promise(setImmediate);
  assert(states.at(-1).controlClock.serverUpperAtReceipt >= Date.parse(ownLimits.serverAt));
  assert(states.at(-1).controlClock.serverUpperAtReceipt < Date.parse(ownLimits.serverAt) + 2000);
  assert.equal(calls.filter(([kind]) => kind === 'limit_refresh').length, 1);
  assert.equal(statuses.some(([status]) => status === 'limit_refresh_failed'), false,
    'the SDK reducer path can create a promise without native Promise.withResolvers');
  openingProjectionPresent = false;
  await client.refreshLimitState();
  assert.equal(states.at(-1).memberLimits, null, 'partial upgrade projections wait instead of inventing exhausted quota');
  openingProjectionPresent = true;
  await client.refreshLimitState();
  client.heartbeat();
  client.connect();const second=connections[1];second.handlers.connect(second);await Promise.resolve();
  client.heartbeat();
  assert.equal(calls.filter(([kind])=>kind==='heartbeat').length,2,'new connection refreshes focus immediately');
  first.rejectHeartbeat(Error('old failure'));await Promise.resolve();await Promise.resolve();
  assert.equal(statuses.filter(([status])=>status==='heartbeat_failed').length,0);
  first.subscription.error({event:Error('obsolete query')});
  assert.equal(statuses.filter(([status])=>status==='subscription_failed').length,0);
  second.subscription.error({event:Error('invalid query')});
  assert.deepEqual(statuses.at(-1),['subscription_failed','Error: invalid query']);
  second.rejectHeartbeat(Error('current failure'));await Promise.resolve();await Promise.resolve();
  assert.equal(statuses.at(-1)[0],'heartbeat_failed');
  client.close();
});
