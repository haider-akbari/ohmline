#!/usr/bin/env node
/*
  Builds the password-protected web app for GitHub Pages: site/index.html + site/app.bin, plus
  the app manifest and icons (unencrypted: they let browsers install the page as an app).

  The whole web app built in dist/ (ohmline.js, ohmline_bg.wasm and the fsa.js snippet) is packed
  into one payload and encrypted with AES-256-GCM under a key derived from the password with
  PBKDF2-SHA-256 (600 000 iterations, random 16-byte salt, random 12-byte IV) - the same scheme as
  the Secondary Design Suite's locked site. The published page shows a black screen that asks for
  the password, derives the key with the browser's Web Crypto API, decrypts app.bin and starts
  Ohmline from memory. Without the password neither the code nor the wasm is readable.

  The password is never stored in the repository. It comes from the SITE_PASSWORD environment
  variable (a GitHub Actions secret in .github/workflows/web.yml).

      SITE_PASSWORD='...' node tools/build_locked_web.js [dist_dir] [site_dir]

  Payload layout (before encryption): 4-byte big-endian header length, a JSON header
  {"files":[{"name":..., "size":...}, ...]}, then the files' bytes in that order.
*/
'use strict';
const fs = require('fs');
const path = require('path');
const { webcrypto: wc } = require('crypto');

const ROOT = path.join(__dirname, '..');
const DIST = path.resolve(process.argv[2] || path.join(ROOT, 'dist'));
const SITE = path.resolve(process.argv[3] || path.join(ROOT, 'site'));
const ITER = 600000;

const pw = process.env.SITE_PASSWORD || '';
if (pw.length < 8) {
  console.error('SITE_PASSWORD is not set (or shorter than 8 characters): refusing to build an unprotected site.');
  process.exit(1);
}

const b64 = u8 => Buffer.from(u8).toString('base64');

(async () => {
  const js = fs.readFileSync(path.join(DIST, 'ohmline.js'), 'utf8');
  // the JS glue imports the browser glue from ./snippets/<crate-hash>/web/fsa.js
  const snip = [...new Set([...js.matchAll(/["'](\.\/snippets\/[^"']+\.js)["']/g)].map(m => m[1]))];
  if (snip.length !== 1) {
    console.error(`expected one snippet import in ohmline.js, found ${snip.length}: ${snip.join(', ')}`);
    process.exit(1);
  }
  const files = [
    { name: 'ohmline.js', data: Buffer.from(js, 'utf8') },
    { name: snip[0], data: fs.readFileSync(path.join(DIST, snip[0])) },
    { name: 'ohmline_bg.wasm', data: fs.readFileSync(path.join(DIST, 'ohmline_bg.wasm')) },
  ];
  const header = Buffer.from(JSON.stringify({ files: files.map(f => ({ name: f.name, size: f.data.length })) }), 'utf8');
  const len = Buffer.alloc(4);
  len.writeUInt32BE(header.length);
  const payload = Buffer.concat([len, header, ...files.map(f => f.data)]);

  const salt = wc.getRandomValues(new Uint8Array(16)), iv = wc.getRandomValues(new Uint8Array(12));
  const base = await wc.subtle.importKey('raw', new TextEncoder().encode(pw), 'PBKDF2', false, ['deriveKey']);
  const key = await wc.subtle.deriveKey({ name: 'PBKDF2', hash: 'SHA-256', salt, iterations: ITER }, base,
    { name: 'AES-GCM', length: 256 }, false, ['encrypt']);
  const ct = new Uint8Array(await wc.subtle.encrypt({ name: 'AES-GCM', iv }, key, payload));

  const tpl = fs.readFileSync(path.join(__dirname, 'locked_web_template.html'), 'utf8');
  const page = tpl.replace('__SALT__', b64(salt)).replace('__IV__', b64(iv)).replace('__ITER__', String(ITER))
    .replace('__SIZE__', String(ct.length));
  fs.rmSync(SITE, { recursive: true, force: true });
  fs.mkdirSync(SITE, { recursive: true });
  fs.writeFileSync(path.join(SITE, 'index.html'), page);
  fs.writeFileSync(path.join(SITE, 'app.bin'), ct);
  // the manifest and icons make the page installable as an app; they hold no code, so they are
  // published as they are (the browser reads them before the password is asked)
  fs.copyFileSync(path.join(DIST, 'manifest.webmanifest'), path.join(SITE, 'manifest.webmanifest'));
  fs.cpSync(path.join(DIST, 'icons'), path.join(SITE, 'icons'), { recursive: true });
  console.log(`locked web app written: ${path.relative(ROOT, SITE)}/index.html + app.bin (${(ct.length / 1048576).toFixed(2)} MiB)`);
})().catch(e => { console.error(e); process.exit(1); });
