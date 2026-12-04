import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { spawnSync } from "node:child_process";
import {
  inspectSourceValidations,
  requiredValidations,
  selectValidationRuns,
  writeValidationOutput,
} from "./release-validation.mjs";

const sha = "a".repeat(40);
const otherSha = "b".repeat(40);
function runs(count = 1) {
  return requiredValidations().flatMap(({ path, workflowId }, index) =>
    Array.from({ length: count }, (_, attempt) => ({
      id: 100 + index,
      name: workflowId,
      path,
      head_sha: sha,
      status: "completed",
      conclusion: "success",
      run_attempt: attempt + 1,
    })),
  );
}

test("source gate keeps the workflow files and runtime policy in sync", () => {
  const requirements = requiredValidations();
  assert.equal(
    fs
      .readFileSync(".github/workflows/ci.yml", "utf8")
      .match(/^name:\s*(.+)$/m)?.[1]
      .trim(),
    requirements[0].workflowId,
  );
  assert.equal(
    fs
      .readFileSync(".github/workflows/windows.yml", "utf8")
      .match(/^name:\s*(.+)$/m)?.[1]
      .trim(),
    requirements[1].workflowId,
  );
  assert.deepEqual(
    requirements.map(({ path }) => path),
    [".github/workflows/ci.yml", ".github/workflows/windows.yml"],
  );
  assert.equal(requirements[0].workflowId, "Checks");
  assert.deepEqual(requirements[0].jobs, ["check"]);
  assert.equal(requirements[1].workflowId, "Windows validation");
  assert.deepEqual(requirements[1].jobs, ["frontend", "native"]);
});

test("matching successful runs are reused with their exact source and jobs", () => {
  const selected = selectValidationRuns(runs(), requiredValidations(), sha);
  assert.deepEqual(selected, [
    {
      workflow: "Checks",
      workflowPath: ".github/workflows/ci.yml",
      runId: 100,
      runAttempt: 1,
      source: sha,
      jobs: ["check"],
    },
    {
      workflow: "Windows validation",
      workflowPath: ".github/workflows/windows.yml",
      runId: 101,
      runAttempt: 1,
      source: sha,
      jobs: ["frontend", "native"],
    },
  ]);
});

test("release builds install frontend dependencies before invoking Tauri", () => {
  const source = fs.readFileSync(".github/workflows/release.yml", "utf8");
  const blocks = [
    source.match(/\n  build:\n([\s\S]*?)\n  build-windows:\n/)?.[1],
    source.match(/\n  build-windows:\n([\s\S]*?)\n  build-linux:\n/)?.[1],
    source.match(/\n  build-linux:\n([\s\S]*?)\n  draft:\n/)?.[1],
  ];
  for (const block of blocks) {
    assert.ok(block, "Missing release build job");
    const install = block.indexOf("run: pnpm install --frozen-lockfile");
    const build = Math.max(
      block.indexOf("tauri-apps/tauri-action@"),
      block.indexOf("run: pnpm desktop:build:linux"),
    );
    assert.ok(install >= 0, "Release build must install frontend dependencies");
    assert.ok(build >= 0, "Release build must invoke a native builder");
    assert.ok(
      install < build,
      "Frontend dependencies must be installed before the native builder",
    );
  }
});

test("Linux release matrix builds both Debian architectures before drafting", () => {
  const source = fs.readFileSync(".github/workflows/release.yml", "utf8");
  const block = source.match(/\n  build-linux:\n([\s\S]*?)\n  draft:\n/)?.[1];
  assert.ok(block, "Missing Linux release job");
  assert.match(block, /runner: ubuntu-22\.04/);
  assert.match(block, /architecture: amd64/);
  assert.match(block, /runner: ubuntu-22\.04-arm/);
  assert.match(block, /architecture: arm64/);
  assert.match(block, /name: release-linux-\$\{\{ matrix\.architecture \}\}/);
  assert.match(block, /TAURI_SIGNING_PRIVATE_KEY/);
  assert.match(block, /\.AppImage/);
  assert.match(block, /\.AppImage\.sig/);
  assert.match(source, /needs: \[build, build-windows, build-linux\]/);
});

test("Linux arm64 packaging finds Tauri's aarch64 AppImage source", () => {
  const source = fs.readFileSync("scripts/linux-build.mjs", "utf8");
  assert.match(
    source,
    /arm64:\s*\{[\s\S]*?architecture: "arm64",[\s\S]*?appImageArchitecture: "aarch64",[\s\S]*?target: "aarch64-unknown-linux-gnu"/,
  );
  assert.match(
    source,
    /appImageSourceName = `Anser_\$\{version\}_\$\{appImageArchitecture\}\.AppImage`/,
  );
});

test("missing, failed, cancelled, and skipped validations stop the release", () => {
  const requirements = requiredValidations();
  assert.throws(
    () => selectValidationRuns(runs().slice(0, 1), requirements, sha),
    /Missing successful validation/,
  );
  for (const conclusion of ["failure", "cancelled", "skipped", "neutral"]) {
    const candidates = runs();
    candidates[0].conclusion = conclusion;
    assert.throws(
      () => selectValidationRuns(candidates, requirements, sha),
      /did not succeed/,
    );
  }
});

test("pending or in-progress validations stop instead of falling back to tests", () => {
  for (const status of ["queued", "in_progress"]) {
    const candidates = runs();
    candidates[0].status = status;
    assert.throws(
      () => selectValidationRuns(candidates, requiredValidations(), sha),
      /still/,
    );
  }
});

test("workflow name or path mismatch is rejected rather than accepting another check", () => {
  for (const drift of ["name", "path"]) {
    const candidates = runs();
    candidates[0][drift] = "another-workflow";
    assert.throws(
      () => selectValidationRuns(candidates, requiredValidations(), sha),
      /Unexpected identity|Missing successful validation/,
    );
  }
});

test("latest run and attempt must both have passed", () => {
  const requirements = requiredValidations();
  const candidates = runs(2);
  candidates[2].conclusion = "failure";
  assert.throws(
    () => selectValidationRuns(candidates, requirements, sha),
    /did not succeed/,
  );
  candidates[2].run_attempt = 3;
  candidates[2].conclusion = "success";
  candidates[0].run_attempt = 2;
  const selected = selectValidationRuns(candidates, requirements, sha);
  assert.equal(selected[0].runAttempt, 2);
});

test("truncated workflow lookups never authorize reuse", () => {
  assert.throws(
    () =>
      inspectSourceValidations(
        {
          api: () => ({
            total_count: 101,
            workflow_runs: runs(),
          }),
        },
        sha,
      ),
    /lookup was truncated/,
  );
});

test("record mode binds validation evidence to the tag before building", (t) => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "anser-release-record-"));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  const source = fs.readFileSync(".github/workflows/release.yml", "utf8");
  const sourceVersion = fs
    .readFileSync("package.json", "utf8")
    .match(/"version": "([^"]+)"/)[1];
  const marker = path.join(root, "anser-source-validations.json");
  const output = path.join(root, "github-output");
  const records = selectValidationRuns(runs(), requiredValidations(), sha);
  const checkOutput = path.join(root, "check-output");
  writeValidationOutput(checkOutput, records);
  const lines = fs.readFileSync(checkOutput, "utf8").trimEnd().split("\n");
  assert.equal(lines.length, 1);
  assert.match(lines[0], /^validation=/);
  const validation = lines[0].slice("validation=".length);
  assert.deepEqual(JSON.parse(validation), records);
  fs.writeFileSync(marker, validation);
  assert.ok(
    !source.includes(
      "needs.check.outputs.build_required == 'true' &&\n    needs.validations",
    ),
  );
  assert.ok(
    source.includes("if: needs.check.outputs.build_required == 'true'"),
  );
  assert.ok(
    source.includes(
      "VALIDATION_RECORDS: ${{ needs.check.outputs.validation }}",
    ),
  );
  assert.ok(
    !source.includes("toJSON(needs.check.outputs.validation)"),
    "Validation records must be written once, without JSON double encoding",
  );
  assert.ok(source.includes("process.env.VALIDATION_RECORDS"));
  assert.equal(
    (
      source.match(
        /if: needs.validations.outputs.validated_source == github.sha/g,
      ) ?? []
    ).length,
    3,
  );
  const env = {
    ...process.env,
    GITHUB_SHA: sha,
    GITHUB_REF_TYPE: "tag",
    GITHUB_REF_NAME: `v${sourceVersion}`,
    GITHUB_OUTPUT: output,
    RUNNER_TEMP: root,
  };
  const command = path.resolve("scripts/release-validation.mjs");
  let result = spawnSync(process.execPath, [command, "record"], {
    env,
    encoding: "utf8",
  });
  assert.equal(result.status, 0, result.stderr);
  assert.ok(
    fs.readFileSync(output, "utf8").includes(`validated_source=${sha}`),
  );

  fs.writeFileSync(marker, JSON.stringify(records.slice(0, 1)));
  result = spawnSync(process.execPath, [command, "record"], {
    env,
    encoding: "utf8",
  });
  assert.notEqual(result.status, 0);
  assert.match(result.stderr, /Incomplete source validation record/);

  fs.writeFileSync(
    marker,
    JSON.stringify(records.map((record) => ({ ...record, source: otherSha }))),
  );
  result = spawnSync(process.execPath, [command, "record"], {
    env,
    encoding: "utf8",
  });
  assert.notEqual(result.status, 0);
  assert.match(result.stderr, /another source/);
});

test("malformed, truncated-looking, or different-source results never authorize reuse", () => {
  const requirements = requiredValidations();
  assert.throws(
    () => selectValidationRuns(runs(), requirements, "main"),
    /full commit SHA/,
  );
  for (const result of [null, {}, { workflow_runs: null }]) {
    assert.throws(() =>
      selectValidationRuns(result?.workflow_runs, requirements, sha),
    );
  }
  const candidates = runs();
  candidates[0].head_sha = otherSha;
  assert.throws(
    () => selectValidationRuns(candidates, requirements, sha),
    /another source/,
  );
  const malformed = runs();
  delete malformed[0].conclusion;
  assert.throws(
    () => selectValidationRuns(malformed, requirements, sha),
    /Incomplete workflow lookup/,
  );
});
