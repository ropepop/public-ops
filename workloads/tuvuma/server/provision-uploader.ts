// Keep the documented operator entrypoint on the same application owner.
await import(new URL('./build.mjs',import.meta.url).href);
process.argv.splice(2,0,'provision-uploader');
await import(new URL('./dist/tuvuma-server',import.meta.url).href);
export {};
