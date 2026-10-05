import test from 'node:test';
import assert from 'node:assert/strict';
import { startStatisticsFixture } from './admin-statistics-fixture.mjs';
import { findBraveBrowser, renderBraveDOM } from './brave-browser-test-helper.mjs';

test('statistics remain readable and interactive across content and viewport sizes', { timeout: 120000 }, async () => {
  const browser = await findBraveBrowser();
  assert.ok(browser, 'Brave is required for statistics layout verification');
  const fixture = await startStatisticsFixture();
  try {
    for (const [width, scenario, zoom] of [[320,'mixed'],[390,'actions'],[780,'crowded'],[1440,'representative'],[320,'empty'],[320,'large'],[320,'missing'],[390,'viewing'],[320,'guests'],[390,'guests'],[780,'mixed',2]]) {
      const rendered = await renderBraveDOM(browser, `${fixture.url}/?probe=1&scenario=${scenario}&zoom=${zoom || 1}`, { windowSize: `${width},900` });
      const match = rendered.stdout.match(/<pre id="fixtureResult" hidden="">([^<]+)<\/pre>/);
      assert.ok(match, `missing browser report: ${width}/${scenario}`);
      const result = JSON.parse(match[1].replaceAll('&quot;', '"').replaceAll('&lt;', '<').replaceAll('&gt;', '>').replaceAll('&amp;', '&'));
      const label = `${width}/${scenario}/zoom=${zoom || 1}`;
      assert.deepEqual(result.errors, [], label);
      assert.equal(result.compactOverflow, false, label);
      assert.equal(result.chartOverflow, false, label);
      assert.equal(result.chartHoursValid, true, label);
      assert.equal(result.chartPeaksValid, true, label);
      assert.equal(result.chartCount, scenario === 'empty' ? 0 : scenario === 'representative' ? 8 : scenario === 'actions' ? 1 : 2, label);
      assert.equal(result.metricClips, 0, label);
      assert.equal(result.emailClips, 0, label);
      assert.equal(result.legendPresent, false, label);
      if (scenario !== 'empty') assert.ok(result.entryLabels.includes(scenario === 'large'
        ? 'user@example.invalid' : 'user@example.invalid'), label);
      if (scenario === 'missing') assert.ok(result.entryLabels.includes('Unknown account'), label);
      if (scenario === 'guests') {
        assert.ok(result.entryLabels.includes('Guest trial · Martins'), label);
        assert.ok(result.entryLabels.includes('Guest trial · <img data-guest-unsafe src=x onerror=alert(1)>'), label);
        assert.deepEqual(result.creationDates, ['Created 2026-09-09', 'Created 2026-09-09'], label);
        assert.equal(result.unsafeGuestElements, 0, label);
      }
      assert.ok(result.entryDurations.every(text => text && !text.startsWith('Streaming ') && !text.startsWith('Earlier page-visible ')), label);
      assert.ok(!result.entryLabels.includes('AB12'), label);
      assert.equal(result.dayWorks, true, label);
      assert.equal(result.tableWorks, true, label);
      assert.equal(result.initialMode, 'compact', label);
      assert.equal(result.resources.length, 3, 'only two existing stylesheets and the statistics script');
      if (!['viewing','empty'].includes(scenario)) {
        for (const view of ['compact', 'table']) {
          const descriptions = result.countDescriptions[view];
          assert.ok(Array.isArray(descriptions), `${label}/${view}: missing description report`);
          for (const action of ['Registration:', 'Control-code generation:']) {
            assert.ok(descriptions.some(text => text?.startsWith(action)), `${label}/${view}: missing ${action} description`);
          }
          assert.ok(descriptions.every(text => /successful, \d+ accepted requests/.test(text)), `${label}/${view}`);
        }
      }
      console.log(`${label}: render=${result.renderMs.toFixed(1)}ms, payload=${result.payloadBytes}B, entry heights=${[...new Set(result.entryHeights)].join(',')}`);
    }
  } finally { await fixture.close(); }
});


test('statistics refresh updates existing rows and survives outages without losing view state', { timeout: 30000 }, async () => {
  const browser = await findBraveBrowser();
  assert.ok(browser);
  const fixture = await startStatisticsFixture();
  try {
    const rendered = await renderBraveDOM(browser, `${fixture.url}/?live=1`, { windowSize: '390,900' });
    const match = rendered.stdout.match(/<pre id="fixtureResult" hidden="">([^<]+)<\/pre>/);
    assert.ok(match, rendered.stdout);
    const report = JSON.parse(match[1].replaceAll('&quot;', '"').replaceAll('&amp;', '&'));
    assert.deepEqual(report.errors, []);
    assert.equal(report.checks.length, 17);
  } finally { await fixture.close(); }
});

test('hour preview follows mouse, touch, and keyboard without opening the day', { timeout: 30000 }, async () => {
  const browser = await findBraveBrowser();
  assert.ok(browser);
  const fixture = await startStatisticsFixture();
  try {
    for (const [width, zoom] of [[320,1], [390,1], [780,2], [1440,1]]) {
      const rendered = await renderBraveDOM(browser, `${fixture.url}/?interactions=1&zoom=${zoom}`, { windowSize: `${width},900` });
      const match = rendered.stdout.match(/<pre id="fixtureResult" hidden="">([^<]+)<\/pre>/);
      assert.ok(match, rendered.stdout);
      const report = JSON.parse(match[1].replaceAll('&quot;', '"').replaceAll('&amp;', '&'));
      assert.deepEqual(report.errors, [], `${width}px, zoom ${zoom}`);
      assert.deepEqual(report.checks.filter(check => !check.ok), [], `${width}px, zoom ${zoom}`);
      assert.equal(report.checks.length, 20, `${width}px, zoom ${zoom}`);
    }
  } finally { await fixture.close(); }
});
