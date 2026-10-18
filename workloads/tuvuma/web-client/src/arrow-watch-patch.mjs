import { createHash } from 'node:crypto';
import { readFile } from 'node:fs/promises';

// ArrowJS 1.0.6 can run an already queued watcher after its template is destroyed.
export const arrowWatchPatch = {
  name: 'arrow-stopped-watcher',
  async setup(builder) {
    const metadata = JSON.parse(await readFile(new URL('../node_modules/@arrow-js/core/package.json', import.meta.url), 'utf8'));
    if (metadata.version !== '1.0.6') throw Error('Review the ArrowJS queued-watcher patch before changing its pinned version');
    let applied = false;
    builder.onLoad({ filter: /[/\\]@arrow-js[/\\]core[/\\]dist[/\\]chunks[/\\]internal-DchK7S7v\.mjs$/ }, async ({ path }) => {
      const source = await readFile(path, 'utf8');
      if (createHash('sha256').update(source).digest('hex') !== '8dc0e3aa57045d480e7eb7f173baffbfaf1cf4103224de58087e9bae32f69114') {
        throw Error('Unexpected ArrowJS 1.0.6 runtime; review the queued-watcher patch');
      }
      applied = true;
      return { loader: 'js', contents: source.replace('function runEffect() {\n        startTracking();', 'function runEffect() {\n        if (rerun === null) return;\n        startTracking();') };
    });
    builder.onEnd(result => {
      if (!result.errors.length && !applied) return { errors: [{ text: 'ArrowJS queued-watcher patch was not applied' }] };
    });
  },
};
