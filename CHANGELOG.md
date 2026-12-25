# Changelog

Moved from fs-lib-git@85c4658 (the head of its local `main`: GitHub `main` 22dcc3d4 plus one card commit that is pushed to `fs-lib-git` in the same wave; a pure move without history: the tree is the same apart from the manifests, the name and this line; the crate is now `fs-module-git`, the repo `fs-lib-git` is retired by a fold head there). The cards of its CHECKLIST.md moved whole; N1, N2 and K1 are the TAG conditions of the first tag of this repo.

Baseline: new library, no lockstep history (it was first written as `fs-kernel-git` in the interfaces repo, never released or tagged there; the Supervisor placed it outside the kernel, named `fs-lib-git`); its own version and this file are the whole record.

## Unreleased

- Changed (behaviour, tag conditions N1 and N2; AI-written, Claude Sonnet 5.5, c10): a one-line text (`Subject`, names) refuses U+2028 and U+2029 (line and paragraph separators: not Cf, so they passed before); `is_hidden` itself stays the Cf list. Every range of `is_hidden` is pinned at both ends and at both neighbours by `tests/hidden.rs` (before, a test sampled four characters). Two mutants checked red.

## 0.1.0

- Added (new crate, pre-V1 working version, only lightly tested, may change; AI-written, Claude Sonnet 5.5, c10; SECURITY class, rows Advisor1+Advisor2 R1-R6 and Advisor4 G1-G6 on the paper `PAPER-fs-kernel-git-read-contract` (the paper of its first name; the library is `fs-lib-git`)): the git read standard of the release flow. Checked values `CommitId` (sha1 and sha256 never mix), `RefName` (full form only, through `branch`/`tag`/`full`), `RefPrefix`, `CommitRange`, `Limit` (fixed ceiling), `RepoPath`, `HostRepo`, `TreePath` (exact bytes), `Identity` and `Subject` (a control or format character is refused, never masked or cut). The trait `GitRead` (`ancestor`, `log`, `changed_paths`, `resolve`; a range over the limit is `TooMany`, never a cut list) and the trait `HostCiRead` (`runs` of a commit, `ref_of` on the host) with the open `Answer` (facts, `Pending`, refusal); a `CiRun` names its workflow by file, carries the head repository, the exact event (unknown is `Other`, never `Push`), the attempt and its jobs. Stable refusal codes, no sentence. Feature `kit`: a fake repository, a fake host and the conformance rows of `GitRead`. No write, no fetch, no token, no word about deployment reviews or environments (a test greps the item names).
