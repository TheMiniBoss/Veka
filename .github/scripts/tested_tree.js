// Which contents (git tree) already passed the macOS tests, so that a merge does not repeat them.
// A pull request that passes leaves a small artifact named after the tree it tested. ci.yml looks for it on main.

const proofName = (tree) => `macos-tests-passed-${tree}`;

// The artifact proving that `tree` passed, or undefined: then the tests must run.
// A fork can change the workflow and name an artifact as it likes: only branches of this repository count.
function alreadyTested(artifacts, tree, repositoryId) {
  if (!/^[0-9a-f]{40}$/.test(tree)) return undefined;
  return artifacts.find(
    (a) => a.name === proofName(tree) && !a.expired && a.workflow_run?.head_repository_id === repositoryId,
  );
}

module.exports = { proofName, alreadyTested };
