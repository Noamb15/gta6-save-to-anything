// The website job runs this before publishing: the converter has to start with convert.js. The build settings alone
// can make convert.wasm need a function that convert.js doesn't have, and then no file converts (fixed in #38).
// Usage: node .github/website/check.js <built site folder>
const fs = require("fs"), path = require("path");
globalThis.crypto ??= require("crypto").webcrypto;
const dir = path.resolve(process.argv[2] || "_site");
const { run } = require(path.join(dir, "convert.js"));
(async () => {
  const wasm = await WebAssembly.compile(fs.readFileSync(path.join(dir, "convert.wasm")));
  const r = await run(wasm, ["inspect", "/in/not-a-save.zip"], { "/in/not-a-save.zip": new Uint8Array([1, 2, 3]) }, { LOCALAPPDATA: "/data", TZ_MINUTES: 0 });
  const file = r.files["result.json"];
  if (!file || !JSON.parse(new TextDecoder().decode(file)).error) throw new Error("the converter gave no answer: " + r.err);
  console.log("The website's converter starts and answers.");
})().catch((e) => { console.error(String(e.message || e)); process.exit(1); });
