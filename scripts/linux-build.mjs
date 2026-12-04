import { execFileSync } from "node:child_process";
import {
  copyFileSync,
  mkdtempSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { loadOAuthEnvironment } from "./oauth-env.mjs";

const platforms = {
  x64: { architecture: "amd64", target: "x86_64-unknown-linux-gnu" },
  arm64: { architecture: "arm64", target: "aarch64-unknown-linux-gnu" },
};
const platform = platforms[process.arch];
if (process.platform !== "linux" || !platform) {
  throw new Error("Build the Linux packages on an amd64 or arm64 Linux host.");
}

const { architecture, target } = platform;
const { version } = JSON.parse(readFileSync("package.json", "utf8"));
const env = await loadOAuthEnvironment(process.cwd());
const targetDir = resolve(env.CARGO_TARGET_DIR || "src-tauri/target");
const bundleDir = join(targetDir, target, "release/bundle/deb");
const outputDir = join(targetDir, "linux-artifacts");
execFileSync(
  process.execPath,
  [
    "node_modules/@tauri-apps/cli/tauri.js",
    "build",
    "--target",
    target,
    "--bundles",
    "deb",
  ],
  { env: { ...env, CARGO_TARGET_DIR: targetDir }, stdio: "inherit" },
);

const packageNames = readdirSync(bundleDir).filter((name) =>
  name.endsWith(`_${version}_${architecture}.deb`),
);
if (packageNames.length !== 1)
  throw new Error(
    `Expected one ${architecture} Debian package in ${bundleDir}.`,
  );
const [packageName] = packageNames;
const deb = join(bundleDir, packageName);
const archiveName = `anser-${version}-linux-${architecture}`;
const temporary = mkdtempSync(join(tmpdir(), "anser-linux-"));
try {
  const tree = join(temporary, archiveName);
  execFileSync("dpkg-deb", ["--extract", deb, tree], { stdio: "inherit" });
  writeFileSync(
    join(tree, "anser"),
    '#!/bin/sh\nset -eu\nroot=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)\nexec "$root/usr/bin/anser" "$@"\n',
    { mode: 0o755 },
  );
  mkdirSync(outputDir, { recursive: true });
  const archive = join(outputDir, `${archiveName}.tar.gz`);
  execFileSync("tar", ["-czf", archive, "-C", temporary, archiveName], {
    stdio: "inherit",
  });
  copyFileSync(deb, join(outputDir, packageName));
  console.log(archive);
  console.log(join(outputDir, packageName));
} finally {
  rmSync(temporary, { recursive: true, force: true });
}
