// "Open editor" under a plan in a chat opens that project in the browser
// editor. The browser it lands in may never have signed in to the account —
// the desktop chat apps sign in in their own window — and the editor then
// opened an empty home without a word. It now goes to sign in and back.
//
//   node --test scripts/editor-open-project.test.mjs

import { test } from 'node:test';
import assert from 'node:assert/strict';

import { openProject, SIGNED } from '../web/editor/open-project.js';

const SERVICE = 'https://mcp.3dneweraai.com';
const FILE = `${SERVICE}/account/projects/0d1156763a204279216322845e904cc2`;
const LINK = `https://3dneweraai.com/app/?project=${encodeURIComponent(FILE)}&relay=${encodeURIComponent(SERVICE)}`;

/** A fetch that answers every request with `answer` and records the calls. */
function server(answer) {
  const calls = [];
  const get = async (url, init) => {
    calls.push({ url, init });
    return answer;
  };
  return { get, calls };
}

const project = (bytes) => ({
  ok: true,
  status: 200,
  type: 'cors',
  headers: new Map([
    ['content-disposition', 'attachment; filename="Quarto casal.newera"'],
    ['x-newera-updated', '1765200000000'],
  ]),
  arrayBuffer: async () => new Uint8Array(bytes).buffer,
});

// What fetch gives with redirect: "manual" when the service sends the
// signed-out browser to its sign-in page.
const toSignIn = { ok: false, status: 0, type: 'opaqueredirect', headers: new Map() };

test('a signed-in browser opens the project, with its name', async () => {
  const { get, calls } = server(project([1, 2, 3]));
  const opened = await openProject(LINK, get);
  assert.equal(opened.name, 'Quarto casal.newera');
  assert.deepEqual([...opened.bytes], [1, 2, 3]);
  // When the account's copy last changed: the editor keeps its own copy
  // over an older one.
  assert.equal(opened.updated, 1765200000000);
  assert.equal(calls[0].url, FILE);
  assert.equal(calls[0].init.credentials, 'include');
});

test('a signed-out browser is sent to sign in and back to the same link', async () => {
  const { get, calls } = server(toSignIn);
  const opened = await openProject(LINK, get);
  // Caught, not followed: followed, the redirect fails as a CORS error.
  assert.equal(calls[0].init.redirect, 'manual');
  assert.ok(opened.signIn, 'the editor must ask to sign in, not open an empty home');
  const signIn = new URL(opened.signIn);
  assert.equal(signIn.origin + signIn.pathname, `${SERVICE}/login`);
  const back = new URL(signIn.searchParams.get('return_to'));
  assert.equal(back.searchParams.get('project'), FILE);
  assert.equal(back.searchParams.get('relay'), SERVICE);
  assert.equal(back.searchParams.get(SIGNED), '1');
});

test('back from signing in and still refused, it opens empty instead of looping', async () => {
  const { get } = server(toSignIn);
  const opened = await openProject(`${LINK}&${SIGNED}=1`, get);
  assert.equal(opened.signIn, undefined);
  assert.equal(opened.bytes, null);
});

test('a project of another account is not found, and opens empty', async () => {
  const { get } = server({ ok: false, status: 404, type: 'cors', headers: new Map() });
  const opened = await openProject(LINK, get);
  assert.equal(opened.signIn, undefined);
  assert.equal(opened.bytes, null);
});

test('a plain file is fetched without the cookie and never asks to sign in', async () => {
  const { get, calls } = server(toSignIn);
  const opened = await openProject('https://3dneweraai.com/app/?project=https%3A%2F%2Fexample.com%2Fcasa.newera', get);
  assert.equal(calls[0].init.credentials, 'same-origin');
  assert.equal(opened.signIn, undefined);
});

test('a service that is not https is never sent to', async () => {
  const relay = 'http://evil.example';
  const link = `https://3dneweraai.com/app/?project=${encodeURIComponent(`${relay}/account/projects/x`)}&relay=${encodeURIComponent(relay)}`;
  const { get } = server(toSignIn);
  const opened = await openProject(link, get);
  assert.equal(opened.signIn, undefined);
});

test('without a project the demo home opens', async () => {
  const { get, calls } = server(project([9]));
  await openProject('https://3dneweraai.com/app/', get);
  assert.equal(calls[0].url, '../demo.newera');
});
