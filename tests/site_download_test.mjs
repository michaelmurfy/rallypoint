// The site's download button: which file each browser is offered. Run: node tests/site_download_test.mjs
import { existsSync, readFileSync } from "node:fs";
import assert from "node:assert/strict";
import { detect, FILES } from "../site/download.js";

const browsers = [
  ["Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36", 0, "windows"],
  ["Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15", 0, "mac"],
  ["Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15", 5, null], // iPad
  ["Mozilla/5.0 (X11; Linux x86_64; rv:145.0) Gecko/20100101 Firefox/145.0", 0, "deb"],
  ["Mozilla/5.0 (X11; Fedora; Linux x86_64; rv:145.0) Gecko/20100101 Firefox/145.0", 0, "rpm"],
  ["Mozilla/5.0 (X11; Linux aarch64; rv:145.0) Gecko/20100101 Firefox/145.0", 0, null],
  ["Mozilla/5.0 (X11; CrOS x86_64 14541.0.0) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36", 0, null],
  ["Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Mobile Safari/537.36", 5, null],
  ["Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Mobile/15E148", 5, null],
];
for (const [ua, touch, want] of browsers) assert.equal(detect(ua, touch), want, ua);

// the names of a real release: each pattern finds its own file and never the relay server's
const release = ["Rallypoint-1.4.1-1.x86_64.rpm", "rallypoint-1.4.1-linux-x86_64.tar.gz", "rallypoint-server-1.4.1-linux-aarch64.tar.gz",
  "rallypoint-server-1.4.1-linux-x86_64.tar.gz", "rallypoint-server-1.4.1-windows-x86_64.zip", "Rallypoint_1.4.1_aarch64.dmg",
  "Rallypoint_1.4.1_amd64.deb", "Rallypoint_1.4.1_x64-setup.exe", "SHA256SUMS", "SHA256SUMS.sig"];
assert.deepEqual(FILES.map((f) => release.filter((n) => f.file.test(n))), [["Rallypoint_1.4.1_aarch64.dmg"], ["Rallypoint_1.4.1_x64-setup.exe"],
  ["Rallypoint_1.4.1_amd64.deb"], ["Rallypoint-1.4.1-1.x86_64.rpm"], ["rallypoint-1.4.1-linux-x86_64.tar.gz"]]);
console.log("site download: ok");

// Every picture and clip the page asks for is there, the launcher tour's included.
const site = new URL("../site/", import.meta.url);
const html = readFileSync(new URL("index.html", site), "utf8");
const wanted = [...html.matchAll(/(?:src|href|poster)="(img\/[^"]+)"/g)].map((m) => m[1]);
for (const [, page] of html.matchAll(/data-page="(\w+)"/g)) {
  wanted.push(`img/launcher-zh-${page}.webp`);
  if (page !== "mods") wanted.push(`img/launcher-ra2-${page}.webp`);
}
assert.ok(wanted.length > 15);
for (const file of wanted) assert.ok(existsSync(new URL(file, site)), `${file} is missing`);

// What search engines and link previews read: the structured data parses, and the preview picture is in the site.
const home = "https://michaelmurfy.github.io/rallypoint/";
const data = JSON.parse(html.match(/<script type="application\/ld\+json">([\s\S]*?)<\/script>/)[1]);
const preview = html.match(/property="og:image" content="([^"]+)"/)[1];
for (const url of [data.image, data.screenshot, preview]) {
  assert.ok(url.startsWith(home) && existsSync(new URL(url.slice(home.length), site)), `${url} is missing`);
}
