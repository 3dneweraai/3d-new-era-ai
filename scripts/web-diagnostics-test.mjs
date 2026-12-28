import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import vm from 'node:vm';

const html = readFileSync(new URL('../web/editor/index.html', import.meta.url), 'utf8');
const source = [...html.matchAll(/<script>([\s\S]*?)<\/script>/g)]
  .map(m => m[1]).find(s => s.includes('const WORDS'));
function page(languages = ['pt-BR']) {
  const nodes = new Map();
  const node = id => {
    if (!nodes.has(id)) nodes.set(id, {textContent:'', style:{}, remove(){}, addEventListener(){}});
    return nodes.get(id);
  };
  const events = {};
  const context = {
    navigator:{languages}, localStorage:{getItem:()=> 'seen'},
    document:{documentElement:{}, getElementById:node,
      body:{getAttribute:key => key === 'data-render-build' ? 'test-build' : 'BrowserWebGpu'}},
    addEventListener:(name, fn) => {events[name] = fn;}, setTimeout(){},
  };
  context.window = context;
  vm.runInNewContext(source, context);
  return {context, node, events};
}
{
  const {context:c} = page();
  c.neweraFail('WASM startup failed');
  assert.equal(c.neweraDiagnostic.phase, 'startup');
}
{
  const {context:c, node, events} = page();
  c.neweraReady = true;
  c.neweraLog = ['error: panicked at no filesystem on this platform'];
  const render = c.neweraOperation('begin', null, 'render_plan', '42');
  const read = c.neweraOperation('begin', null, 'home', '42');
  c.neweraOperation('end', read);
  events.error({message:'Uncaught RuntimeError: unreachable https://relay/secret?token=secret authorization=secret Bearer secret {"tab_key":"secret"}'});
  const d = c.neweraDiagnostic;
  assert.equal(d.phase, 'runtime');
  assert.match(d.panic, /no filesystem/);
  assert.equal(d.build, 'test-build');
  assert.equal(d.backend, 'BrowserWebGpu');
  assert.equal(d.operations.length, 1);
  assert.equal(d.operations[0].tool, 'render_plan');
  assert.equal(d.operations[0].revision, '42');
  assert(!JSON.stringify(d).includes('secret'));
  assert.match(node('failed-text').textContent, /durante o uso/);
  c.neweraFail('secondary failure');
  assert.equal(c.neweraDiagnostic, d, 'first cause survives subsequent errors');
  c.neweraOperation('end', render);
  assert.equal(d.operations.length, 1, 'failure snapshot survives cleanup');
}
// A failure after start is told in the page's language, not left in Portuguese.
for (const [languages, said] of [
  [['en-US'], /while running/],
  [['es-ES'], /durante el uso/],
  [['fr-FR'], /en cours d’utilisation/],
  [['uk-UA'], /під час роботи/],
]) {
  const {context:c, node} = page(languages);
  c.neweraReady = true;
  c.neweraFail('RuntimeError: unreachable');
  assert.match(node('failed-text').textContent, said, languages[0]);
}
// WebGPU that fails while the editor starts: the page loads once more on
// WebGL, for this build, and shows the failure if that happens again.
{
  const {context:c, node, events} = page();
  const stored = {}, session = {};
  let reloads = 0;
  c.localStorage = {getItem:k => stored[k] ?? null, setItem:(k, v) => {stored[k] = v;}};
  c.sessionStorage = {getItem:k => session[k] ?? null, setItem:(k, v) => {session[k] = v;}};
  c.location = {reload:() => {reloads++;}};
  c.neweraStamp = 'build-7';
  assert.equal(c.neweraWebglOnly(), false);
  events.error({message:'RangeError: Length out of range of buffer'});
  assert.equal(reloads, 1);
  assert.equal(stored['newera-webgl-only'], 'build-7');
  assert.equal(c.neweraWebglOnly(), true);
  assert.equal(node('failed').style.display, undefined, 'no failure shown before the WebGL try');
  events.error({message:'RangeError: Length out of range of buffer'});
  assert.equal(reloads, 1, 'reloads once');
  assert.equal(c.neweraDiagnostic.phase, 'startup');
  c.neweraStamp = 'build-8';
  assert.equal(c.neweraWebglOnly(), false, 'a new build tries WebGPU again');
}
{
  const {context:c, events} = page();
  let reloads = 0;
  c.location = {reload:() => {reloads++;}};
  c.neweraStamp = 'build-7';
  c.neweraReady = true;
  events.error({message:'RangeError: Length out of range of buffer'});
  assert.equal(reloads, 0, 'a running editor is not reloaded');
  assert.equal(c.neweraDiagnostic, undefined);
}
// Chromium before 127 has WebGPU without GPUAdapter.info, which wgpu reads
// while the device is made: such a browser starts on WebGL, and the error it
// threw counts as a WebGPU start failure.
{
  const {context:c} = page();
  assert.equal(c.neweraOldWebgpu(), false, 'no WebGPU at all is not old WebGPU');
  c.GPUAdapter = function GPUAdapter() {};
  assert.equal(c.neweraOldWebgpu(), true, 'an adapter without info');
  Object.defineProperty(c.GPUAdapter.prototype, 'info', {get() { return {}; }});
  assert.equal(c.neweraOldWebgpu(), false, 'an adapter with info');
}
{
  const {context:c, events} = page();
  const stored = {}, session = {};
  let reloads = 0;
  c.localStorage = {getItem:k => stored[k] ?? null, setItem:(k, v) => {stored[k] = v;}};
  c.sessionStorage = {getItem:k => session[k] ?? null, setItem:(k, v) => {session[k] = v;}};
  c.location = {reload:() => {reloads++;}};
  c.neweraStamp = 'build-7';
  events.error({message:"Uncaught TypeError: Cannot read properties of undefined (reading 'description')"});
  assert.equal(reloads, 1);
  assert.equal(c.neweraWebglOnly(), true);
}
console.log('Editor diagnostics: startup, runtime, concurrent operations, redaction and languages passed');

{
  class Socket extends EventTarget {
    readyState=1;
    sent=[];
    send(data) {this.sent.push(JSON.parse(data));}
    call(id,name) {this.dispatchEvent(new MessageEvent('message',{data:JSON.stringify({type:'call',id,name,args:{secret:'never retained'}})}));}
  }
  const {context:c} = page();
  c.neweraReady=true;
  c.neweraRecovery={state:'saved',saved_revision:42,saved_at:123,secret:'never retained'};
  const socket=new Socket();
  c.neweraAttachSocket(socket);
  for (const data of ['null','not JSON','{"type":"client"}']) socket.dispatchEvent(new MessageEvent('message',{data}));
  let rustCalls=0;
  socket.addEventListener('message',()=>rustCalls++);
  socket.call(1,'home');
  socket.send(JSON.stringify({type:'result',id:1,ok:true,result:{content:[]}}));
  socket.call(2,'render_plan');
  socket.call(3,'measure');
  c.neweraFail('RuntimeError: unreachable token=secret');
  assert.equal(socket.sent.length,3);
  assert.deepEqual(socket.sent.slice(1).map(x=>x.id),[2,3]);
  const failure=JSON.parse(socket.sent[1].result.content[0].text);
  assert.equal(failure.kind,'editor_runtime_failure');
  assert.equal(failure.diagnostic.recovery.saved_revision,42);
  assert.deepEqual(failure.diagnostic.operations.map(o=>o.tool),['render_plan','measure']);
  assert(!JSON.stringify(failure).includes('secret'));
  socket.send(JSON.stringify({type:'result',id:2,ok:true,result:{}}));
  assert.equal(socket.sent.length,3,'late WASM replies must not answer twice');
  socket.call(4,'home');
  assert.equal(socket.sent.length,4);
  assert.equal(rustCalls,3,'future calls must not enter the failed WASM handler');
  socket.readyState=3;
  socket.dispatchEvent(new Event('close'));
}
console.log('Emergency MCP responder: pending calls, future calls, late replies and redaction passed');
