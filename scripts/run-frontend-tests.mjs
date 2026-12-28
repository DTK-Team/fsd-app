import { readdirSync } from "node:fs";
import { resolve } from "node:path";
import { spawnSync } from "node:child_process";
import { build } from "esbuild";

const testsDir = resolve(process.cwd(), "tests");
const files = readdirSync(testsDir)
  .filter((name) => name.endsWith(".test.ts"))
  .sort();

let failedCount = 0;

for (const name of files) {
  const entry = resolve(testsDir, name);
  const bundled = await build({
    entryPoints: [entry],
    bundle: true,
    write: false,
    platform: "node",
    format: "esm",
    logLevel: "silent",
  });

  const code = bundled.outputFiles[0]?.text ?? "";
  const result = spawnSync(process.execPath, ["--input-type=module"], {
    input: code,
    encoding: "utf8",
    stdio: ["pipe", "pipe", "pipe"],
  });

  if (result.status !== 0) {
    failedCount += 1;
    console.error(`\n[FAIL] tests/${name}`);
    if (result.stdout) console.error(result.stdout);
    if (result.stderr) console.error(result.stderr);
  } else {
    console.log(`[PASS] tests/${name}`);
  }
}

console.log(`\nFrontend unit tests: ${files.length - failedCount}/${files.length} files passed.`);
if (failedCount > 0) {
  process.exit(1);
}
