import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import {
  manifest,
  validateVersion,
  collect,
  targetAssets,
} from "./release-assets.mjs";
function fixture(t) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "anser-release-"));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  fs.mkdirSync(path.join(root, "src-tauri"));
  fs.mkdirSync(path.join(root, "docs/releases"), { recursive: true });
  fs.writeFileSync(
    path.join(root, "src-tauri/tauri.conf.json"),
    JSON.stringify({
      version: "1.2.3",
      identifier: "dev.maildesk.desktop",
      plugins: {
        updater: {
          pubkey: "test-public-key",
          endpoints: [
            "https://github.com/ansermail/anser/releases/latest/download/latest.json",
          ],
        },
      },
    }),
  );
  fs.writeFileSync(
    path.join(root, "package.json"),
    JSON.stringify({ name: "anser", version: "1.2.3" }),
  );
  fs.writeFileSync(
    path.join(root, "src-tauri/Cargo.toml"),
    '[package]\nname = "anser"\nversion = "1.2.3"\n',
  );
  fs.writeFileSync(path.join(root, "docs/releases/v1.2.3.md"), "Release notes");
  return root;
}
test("release fails when version sources disagree", (t) => {
  const root = fixture(t);
  fs.writeFileSync(
    path.join(root, "package.json"),
    JSON.stringify({ version: "1.2.4" }),
  );
  assert.throws(() => validateVersion(root), /versions must match/);
});
test("manifest requires both Mac architectures and the signed Windows installer", (t) => {
  const root = fixture(t),
    out = path.join(root, "assets");
  fs.mkdirSync(out);
  assert.throws(() => manifest(out, root));
  for (const arch of ["aarch64", "x86_64"]) {
    fs.writeFileSync(
      path.join(out, `Anser_1.2.3_${arch}.app.tar.gz`),
      "archive",
    );
    fs.writeFileSync(path.join(out, `Anser_1.2.3_${arch}.dmg`), "installer");
    fs.writeFileSync(
      path.join(out, `Anser_1.2.3_${arch}.app.tar.gz.sig`),
      `signature-${arch}`,
    );
  }
  assert.throws(() => manifest(out, root));
  fs.writeFileSync(
    path.join(out, "Anser_1.2.3_x86_64-setup.exe"),
    "windows installer",
  );
  assert.throws(() => manifest(out, root));
  fs.writeFileSync(
    path.join(out, "Anser_1.2.3_x86_64-setup.exe.sig"),
    "windows signature",
  );
  assert.throws(() => manifest(out, root));
  for (const [architecture, platform] of [
    ["amd64", "linux-x86_64-appimage"],
    ["arm64", "linux-aarch64-appimage"],
  ]) {
    fs.writeFileSync(
      path.join(out, `Anser_1.2.3_${architecture}.deb`),
      "debian",
    );
    fs.writeFileSync(
      path.join(out, `anser-1.2.3-linux-${architecture}.tar.gz`),
      "portable",
    );
    fs.writeFileSync(
      path.join(out, `Anser_1.2.3_${architecture}.AppImage`),
      "appimage",
    );
    fs.writeFileSync(
      path.join(out, `Anser_1.2.3_${architecture}.AppImage.sig`),
      `${platform} signature`,
    );
  }
  const m = manifest(out, root);
  assert.deepEqual(Object.keys(m.platforms), [
    "darwin-aarch64",
    "darwin-x86_64",
    "windows-x86_64",
    "linux-x86_64-appimage",
    "linux-aarch64-appimage",
  ]);
  assert.equal(m.platforms["windows-x86_64"].signature, "windows signature");
  assert.match(
    m.platforms["windows-x86_64"].url,
    /Anser_1\.2\.3_x86_64-setup\.exe$/,
  );
  assert.equal(m.platforms["darwin-aarch64"].signature, "signature-aarch64");
  assert.match(
    m.platforms["darwin-x86_64"].url,
    /releases\/download\/v1.2.3\/Anser_1.2.3_x86_64.app.tar.gz$/,
  );
  assert.match(
    m.platforms["linux-aarch64-appimage"].url,
    /releases\/download\/v1.2.3\/Anser_1.2.3_arm64.AppImage$/,
  );
});
test("release assets include signed AppImage updater entries for both Linux architectures", () => {
  const version = "1.2.3";
  assert.deepEqual(targetAssets("x86_64-unknown-linux-gnu", version), {
    platform: "linux-x86_64-appimage",
    updater: "Anser_1.2.3_amd64.AppImage",
    files: [
      "Anser_1.2.3_amd64.deb",
      "anser-1.2.3-linux-amd64.tar.gz",
      "Anser_1.2.3_amd64.AppImage",
      "Anser_1.2.3_amd64.AppImage.sig",
    ],
  });
  assert.deepEqual(targetAssets("aarch64-unknown-linux-gnu", version), {
    platform: "linux-aarch64-appimage",
    updater: "Anser_1.2.3_arm64.AppImage",
    files: [
      "Anser_1.2.3_arm64.deb",
      "anser-1.2.3-linux-arm64.tar.gz",
      "Anser_1.2.3_arm64.AppImage",
      "Anser_1.2.3_arm64.AppImage.sig",
    ],
  });
});
test("release validation requires Linux to build updater-capable AppImage bundles", (t) => {
  const root = fixture(t);
  const file = path.join(root, "src-tauri/tauri.linux.conf.json");
  fs.writeFileSync(
    file,
    JSON.stringify({
      bundle: {
        targets: ["deb", "appimage"],
        createUpdaterArtifacts: true,
      },
    }),
  );
  assert.equal(validateVersion(root), "1.2.3");
  fs.writeFileSync(
    file,
    JSON.stringify({
      bundle: { targets: ["deb"], createUpdaterArtifacts: false },
    }),
  );
  assert.throws(() => validateVersion(root), /deb and AppImage/);
});
test("collects the Windows executable and its matching updater signature without renaming bytes", (t) => {
  const root = fixture(t),
    target = "x86_64-pc-windows-msvc",
    out = path.join(root, "assets");
  const folder = path.join(
    root,
    "src-tauri/target",
    target,
    "release/bundle/nsis",
  );
  fs.mkdirSync(folder, { recursive: true });
  fs.writeFileSync(
    path.join(folder, "original-setup.exe"),
    Buffer.from([77, 90, 0, 1, 2]),
  );
  assert.throws(() => collect(target, out, root));
  fs.writeFileSync(
    path.join(folder, "original-setup.exe.sig"),
    "matching signature",
  );
  collect(target, out, root);
  assert.deepEqual(
    fs.readFileSync(path.join(out, "Anser_1.2.3_x86_64-setup.exe")),
    Buffer.from([77, 90, 0, 1, 2]),
  );
  assert.equal(
    fs.readFileSync(path.join(out, "Anser_1.2.3_x86_64-setup.exe.sig"), "utf8"),
    "matching signature",
  );
  fs.writeFileSync(path.join(folder, "extra.exe"), "other version");
  assert.throws(() => collect(target, out, root), /one Windows installer/);
});
test("release cannot silently ship the legacy repository update endpoint", (t) => {
  const root = fixture(t);
  const file = path.join(root, "src-tauri/tauri.conf.json");
  const config = JSON.parse(fs.readFileSync(file));
  config.plugins.updater.endpoints = [
    "https://github.com/yn-zxj/yanxin/releases/latest/download/latest.json",
  ];
  fs.writeFileSync(file, JSON.stringify(config));
  assert.throws(() => validateVersion(root), /organization repository/);
});
