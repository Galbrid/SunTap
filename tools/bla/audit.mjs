import { createHash } from "node:crypto";
import { createReadStream } from "node:fs";
import { realpath, stat, writeFile } from "node:fs/promises";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const cli = fileURLToPath(new URL("./node_modules/bla-agents/dist/cli.js", import.meta.url));
const output = new URL("./report.json", import.meta.url);
async function hash(path) {
  const digest = createHash("sha256");
  for await (const bytes of createReadStream(path)) digest.update(bytes);
  return digest.digest("hex");
}

if (process.argv.length !== 3) throw Error("Provide one Windows executable");
const file = await realpath(process.argv[2]);
if (!/\.exe$/i.test(file) || !(await stat(file)).isFile()) throw Error("Expected an .exe file");
const before = await hash(file);
let report;
try {
  report = JSON.parse(execFileSync(process.execPath, [cli, "audit", file, "--json"], {
    encoding: "utf8", maxBuffer: 32 * 1024 * 1024, timeout: 120000, windowsHide: true
  }));
} finally {
  if (before !== await hash(file)) throw Error("Release file changed during audit");
}
if (report.detectedFormat !== "native-pe" || report.sha256 !== before ||
    report.byteSize !== (await stat(file)).size) {
  throw Error("BLA report does not match the Windows release");
}
await writeFile(output, JSON.stringify(report, null, 2), {flag:"wx"});
console.log("Windows PE verified. Unchanged SHA-256", before, "Bytes", report.byteSize);
