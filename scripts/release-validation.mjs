import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { repository } from "./release-assets.mjs";

const workflowFiles = Object.freeze({
  ".github/workflows/ci.yml": {
    path: ".github/workflows/ci.yml",
    workflowId: "Checks",
    jobs: ["check"],
  },
  ".github/workflows/windows.yml": {
    path: ".github/workflows/windows.yml",
    workflowId: "Windows validation",
    jobs: ["frontend", "native"],
  },
});

export function requiredValidations() {
  return Object.values(workflowFiles).map(({ path, workflowId, jobs }) => ({
    path,
    workflowId,
    jobs,
  }));
}

export function selectValidationRuns(runs, requirements, sha) {
  assert.match(
    sha,
    /^[a-f0-9]{40}$/,
    "Release source must be a full commit SHA",
  );
  const selected = new Map();
  for (const run of runs) {
    assert.ok(run && typeof run.id === "number", "Invalid workflow run");
    assert.equal(
      run.head_sha,
      sha,
      "Workflow lookup returned another source commit",
    );
    assert.ok(
      Object.hasOwn(run, "status") &&
        Object.hasOwn(run, "conclusion") &&
        Object.hasOwn(run, "path"),
      "Incomplete workflow lookup",
    );
    assert.ok(
      ["queued", "in_progress", "completed"].includes(run.status),
      "Unknown workflow status",
    );
    const requirement = requirements.find(
      (candidate) => candidate.path === run.path,
    );
    if (!requirement) continue;
    assert.equal(
      run.name,
      requirement.workflowId,
      `Unexpected identity for ${requirement.path}`,
    );
    if (run.status !== "completed") {
      throw new Error(
        `${requirement.workflowId} is still ${run.status}; release stopped`,
      );
    }
    const previous = selected.get(requirement.path);
    if (
      !previous ||
      run.id > previous.id ||
      (run.id === previous.id && run.run_attempt > previous.run_attempt)
    ) {
      selected.set(requirement.path, { requirement, run });
    }
  }
  const missing = requirements.filter(({ path }) => !selected.has(path));
  assert.equal(
    missing.length,
    0,
    `Missing successful validation runs: ${missing.map(({ workflowId }) => workflowId).join(", ")}`,
  );
  return requirements.map((requirement) => {
    const { run } = selected.get(requirement.path);
    assert.equal(
      run.conclusion,
      "success",
      `${requirement.workflowId} run ${run.id} did not succeed`,
    );
    return {
      workflow: requirement.workflowId,
      workflowPath: requirement.path,
      runId: run.id,
      runAttempt: run.run_attempt ?? 1,
      source: sha,
      jobs: requirement.jobs,
    };
  });
}

export function inspectSourceValidations(client, sha) {
  const runs = client.api(
    `repos/${repository}/actions/runs?head_sha=${sha}&per_page=100`,
  );
  assert.ok(Array.isArray(runs?.workflow_runs), "Incomplete workflow lookup");
  assert.equal(
    runs.total_count,
    runs.workflow_runs.length,
    "Workflow lookup was truncated",
  );
  return selectValidationRuns(runs.workflow_runs, requiredValidations(), sha);
}

async function main() {
  const mode = process.argv[2];
  assert.ok(
    ["check", "record"].includes(mode),
    "Usage: release-validation.mjs check|record",
  );
  const sha = process.env.GITHUB_SHA;
  assert.match(sha, /^[a-f0-9]{40}$/, "Missing full release commit SHA");
  if (mode === "check") {
    assert.equal(
      process.env.GITHUB_EVENT_NAME,
      "push",
      "Reusable validation requires a version tag push",
    );
    assert.equal(process.env.GITHUB_REF_TYPE, "tag", "Release must use a tag");
    assert.ok(process.env.GITHUB_OUTPUT, "Missing workflow output file");
    const { releaseClient } = await import("./release-draft.mjs");
    const validations = inspectSourceValidations(releaseClient(), sha);
    fs.appendFileSync(process.env.GITHUB_OUTPUT, "build_required=true\n");
    for (const validation of validations)
      fs.appendFileSync(
        process.env.GITHUB_OUTPUT,
        `validation=${JSON.stringify(validation)}\n`,
      );
    console.log(
      `Reusing successful Checks and Windows validation for ${sha}: ${validations.map(({ runId }) => runId).join(", ")}`,
    );
    return;
  }
  assert.equal(
    process.env.GITHUB_REF_TYPE,
    "tag",
    "Release build records must belong to a tag",
  );
  assert.equal(
    process.env.GITHUB_REF_NAME,
    `v${(await import("./release-assets.mjs")).validateVersion()}`,
    "Release tag must match app version",
  );
  assert.ok(process.env.GITHUB_OUTPUT, "Missing workflow output file");
  const marker = path.join(
    process.env.RUNNER_TEMP,
    "anser-source-validations.json",
  );
  const content = fs.readFileSync(marker, "utf8");
  const records = JSON.parse(content);
  assert.ok(
    Array.isArray(records) &&
      records.length === Object.keys(workflowFiles).length,
    "Incomplete source validation record",
  );
  const validations = selectValidationRuns(
    Object.values(workflowFiles).flatMap(({ path }) =>
      records
        .filter((validation) => validation.workflowPath === path)
        .map((validation) => ({
          id: validation.runId,
          name: validation.workflow,
          path,
          head_sha: validation.source,
          status: "completed",
          conclusion: "success",
          run_attempt: validation.runAttempt,
        })),
    ),
    requiredValidations(),
    sha,
  );
  fs.appendFileSync(
    process.env.GITHUB_OUTPUT,
    `validated_source=${sha}\nbuild_required=true\n`,
  );
}

if (
  process.argv[1] &&
  fileURLToPath(import.meta.url) === path.resolve(process.argv[1])
)
  main();
