import test from 'node:test';
import assert from 'node:assert/strict';
import { createServer } from 'node:http';
import { build } from 'esbuild';
import { findBraveBrowser, renderBraveDOM } from './brave-browser-test-helper.mjs';

test('independent version checker refreshes a broken viewer without sending usage', {timeout:45000}, async () => {
  const browser = await findBraveBrowser(); assert.ok(browser);
  const entry = await build({entryPoints:[new URL('page-activity-source.js',import.meta.url).pathname],bundle:true,format:'iife',write:false});
  let requests=0, bodies=[];
  const server=createServer(async(req,res)=>{
    if(req.url==='/') {
      const config={authenticated:true,accountScopeId:'fixture',ticketId:'fixture',pageVersion:'v1'};
      res.setHeader('Content-Type','text/html');
      res.end(`<!doctype html><script>window.TICKET_REMOTE_CONFIG=${JSON.stringify(config)};</script><script src="/checker.js"></script><body><script>sessionStorage.setItem('visited',sessionStorage.getItem('visited') ? 'twice' : 'once');throw Error('broken viewer');</script>`);
    } else if(req.url==='/checker.js') {res.setHeader('Content-Type','text/javascript');res.end(entry.outputFiles[0].text);}
    else if(req.url==='/api/v1/activity') {
      let body='';for await(const chunk of req) body+=chunk; bodies.push(body);requests++;
      res.setHeader('Content-Type','application/json');res.end(JSON.stringify({serverVersion:requests===1?'v2':'v1'}));
    } else {res.writeHead(404);res.end();}
  });
  await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve));
  try {
    await renderBraveDOM(browser,`http://127.0.0.1:${server.address().port}/`,{timeoutMillis:20000,waitExpression:'document.readyState === "complete" && sessionStorage.getItem("visited") === "twice"'});
    assert.ok(requests>=2,'server version response caused a real reload');assert.ok(bodies.every(body=>body===''));
  } finally {await new Promise(resolve=>server.close(resolve));}
});
