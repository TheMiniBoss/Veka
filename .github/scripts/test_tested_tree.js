// node --test .github/scripts/test_tested_tree.js
const test = require("node:test");
const assert = require("node:assert");
const { proofName, alreadyTested } = require("./tested_tree.js");

const TREE = "22ab0e31ed99ba7c8dbacf75f4d8604f3560eb82";
const REPO = 1474281823;
const proof = (change = {}) => ({
  name: proofName(TREE),
  expired: false,
  workflow_run: { id: 7, repository_id: REPO, head_repository_id: REPO },
  ...change,
});

test("a proof from a branch of this repository counts", () => {
  assert.equal(alreadyTested([proof()], TREE, REPO)?.workflow_run.id, 7);
});

test("without a proof the tests run", () => {
  assert.equal(alreadyTested([], TREE, REPO), undefined);
});

test("a proof for other contents does not count", () => {
  const other = proof({ name: proofName("8cf52004f58ba9ede958e64c0a2a601570b5dfe8") });
  assert.equal(alreadyTested([other], TREE, REPO), undefined);
});

test("a proof made by a fork does not count", () => {
  const fork = proof({ workflow_run: { id: 8, repository_id: REPO, head_repository_id: 42 } });
  assert.equal(alreadyTested([fork], TREE, REPO), undefined);
  assert.equal(alreadyTested([proof({ workflow_run: null })], TREE, REPO), undefined);
});

test("an expired proof does not count", () => {
  assert.equal(alreadyTested([proof({ expired: true })], TREE, REPO), undefined);
});

test("a tree that is not a full hash never counts", () => {
  assert.equal(alreadyTested([proof({ name: proofName("") })], "", REPO), undefined);
});
