// The site's pages written twice, in Portuguese and English, open in the
// language the visitor reads: legal.js shows one section and hides the other.
// A page that has the English text but not the Portuguese section, or not the
// script, opens in Portuguese with the English stacked below — /connector/ did.
//
//   node --test scripts/bilingual-pages.test.mjs

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync, existsSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const site = join(dirname(fileURLToPath(import.meta.url)), '..', 'site');
const pages = readdirSync(site, { withFileTypes: true })
  .filter((entry) => entry.isDirectory() && existsSync(join(site, entry.name, 'index.html')))
  .map((entry) => `${entry.name}/index.html`);

for (const page of pages) {
  const html = readFileSync(join(site, page), 'utf8');
  if (!html.includes('id="en"')) continue;
  test(`/${dirname(page)}/ opens in the visitor's language`, () => {
    for (const code of ['pt', 'en']) {
      const section = html.match(new RegExp(`<section id="${code}"[^>]*>`));
      assert.ok(section, `${page}: no <section id="${code}">`);
      assert.match(section[0], /data-title="[^"]+"/, `${page}: #${code} has no data-title`);
      assert.match(section[0], /data-description="[^"]+"/, `${page}: #${code} has no data-description`);
    }
    assert.equal((html.match(/data-lang="en"/g) || []).length, 2, `${page}: the PT · EN switch is not in both sections`);
    assert.ok(html.includes('<script src="/legal.js" defer></script>'), `${page}: legal.js is not loaded`);
  });
}

// An address the site does not have is a 404, not the home page with a 200.
// Without a top-level 404.html Cloudflare Pages serves the site as a
// single-page app: robots that read "links" out of the program's strings
// (/ping/sentrytelemetry.off…) landed on the home page and were recorded as
// visitors there.
test('an unknown address gets a page of its own, kept out of search', () => {
  const path = join(site, '404.html');
  assert.ok(existsSync(path), 'site/404.html is missing: Pages would answer every address with the home page');
  const html = readFileSync(path, 'utf8');
  assert.match(html, /<meta name="robots" content="noindex">/);
  for (const code of ['pt', 'en']) {
    assert.match(html, new RegExp(`<section id="${code}"[^>]*data-title="[^"]+"`), `404.html: no #${code}`);
  }
  assert.ok(html.includes('<script src="/legal.js" defer></script>'));
});
