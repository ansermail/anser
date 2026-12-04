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
  x64: {
    architecture: "amd64",
    appImageArchitecture: "amd64",
    target: "x86_64-unknown-linux-gnu",
  },
  arm64: {
    architecture: "arm64",
    appImageArchitecture: "aarch64",
    target: "aarch64-unknown-linux-gnu",
  },
};
const platform = platforms[process.arch];
if (process.platform !== "linux" || !platform) {
  throw new Error("Build the Linux packages on an amd64 or arm64 Linux host.");
}

const { architecture, appImageArchitecture, target } = platform;
const { version } = JSON.parse(readFileSync("package.json", "utf8"));
const env = await loadOAuthEnvironment(process.cwd());
const targetDir = resolve(env.CARGO_TARGET_DIR || "src-tauri/target");
const bundleRoot = join(targetDir, target, "release/bundle");
const debDir = join(bundleRoot, "deb");
const appImageDir = join(bundleRoot, "appimage");
const outputDir = join(targetDir, "linux-artifacts");
const signed = Boolean(env.TAURI_SIGNING_PRIVATE_KEY);
execFileSync(
  process.execPath,
  [
    "node_modules/@tauri-apps/cli/tauri.js",
    "build",
    "--target",
    target,
    "--bundles",
    "deb,appimage",
    ...(signed
      ? []
      : [
          "--config",
          JSON.stringify({
            bundle: { createUpdaterArtifacts: false },
          }),
        ]),
  ],
  { env: { ...env, CARGO_TARGET_DIR: targetDir }, stdio: "inherit" },
);

const packageNames = readdirSync(debDir).filter((name) =>
  name.endsWith(`_${version}_${architecture}.deb`),
);
if (packageNames.length !== 1)
  throw new Error(`Expected one ${architecture} Debian package in ${debDir}.`);
const [packageName] = packageNames;
const deb = join(debDir, packageName);
const appImageSourceName = `Anser_${version}_${appImageArchitecture}.AppImage`;
const appImages = readdirSync(appImageDir).filter(
  (name) => name === appImageSourceName,
);
if (appImages.length !== 1)
  throw new Error(`Expected one ${architecture} AppImage in ${appImageDir}.`);
const appImage = join(appImageDir, appImageSourceName);
const signature = appImage + ".sig";
if (signed) {
  const value = readFileSync(signature, "utf8").trim();
  if (!value)
    throw new Error(`Missing AppImage update signature: ${signature}`);
}
const archiveName = `anser-${version}-linux-${architecture}`;
const appImageName = `Anser_${version}_${architecture}.AppImage`;
const temporary = mkdtempSync(join(tmpdir(), "anser-linux-"));
try {
  rmSync(outputDir, { recursive: true, force: true });
  mkdirSync(outputDir, { recursive: true });
  const tree = join(temporary, archiveName);
  execFileSync("dpkg-deb", ["--extract", deb, tree], { stdio: "inherit" });
  writeFileSync(
    join(tree, "anser"),
    '#!/bin/sh\nset -eu\nroot=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)\nexec "$root/usr/bin/anser" "$@"\n',
    { mode: 0o755 },
  );
  const archive = join(outputDir, `${archiveName}.tar.gz`);
  execFileSync("tar", ["-czf", archive, "-C", temporary, archiveName], {
    stdio: "inherit",
  });
  copyFileSync(deb, join(outputDir, packageName));
  copyFileSync(appImage, join(outputDir, appImageName));
  if (signed) copyFileSync(signature, join(outputDir, appImageName + ".sig"));
  console.log(archive);
  console.log(join(outputDir, packageName));
  console.log(join(outputDir, appImageName));
  if (signed) console.log(join(outputDir, appImageName + ".sig"));
} finally {
  rmSync(temporary, { recursive: true, force: true });
}
