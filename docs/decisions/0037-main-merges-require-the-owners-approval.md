# 0037: Main merges require the repository owner's approval

- Status: accepted
- Date: 2026-12-11

## Context

The repository is public and has several collaborators with write access. Merges
to `main` need one specific person's review, the owner `@Aariso0`, while other
collaborators may still approve to record that they checked the change. GitHub's
review requirements are counts or code-owner requirements; they do not name an
individual reviewer. GitHub also does not allow an author to approve their own
pull request.

## Decision

`.github/CODEOWNERS` names `@Aariso0` as the only owner of every path, and the
`main-approval` repository ruleset enables "Require a pull request before
merging" with "Require review from Code Owners". The required approving review
count is zero, so only the code-owner approval gates a merge; approvals from
other collaborators do not satisfy it.

The ruleset also blocks deletion and non-fast-forward updates of the default
branch. Its only bypass actor is the built-in repository admin role, the owner,
in `pull_request` mode: the owner must still open a pull request, but can merge
it without a separate approval. This is what lets the owner merge their own pull
requests, because GitHub forbids self-approval.

## Alternatives considered

- **Required approving review count of one.** Rejected as the gate: any
  collaborator's approval would satisfy it, so it would not be the owner's
  approval that unlocks the merge.
- **A required status check produced by a workflow.** Rejected: it would need a
  privileged workflow to decide whether the owner approved, which is more moving
  parts and a larger attack surface than GitHub's native code-owner review.
- **Making the repository private.** Rejected: the project is public.
- **No owner bypass.** Rejected: the owner cannot approve their own pull request,
  so their own changes would be permanently blocked.

## Consequences

- Collaborators can approve a pull request, but it stays blocked until
  `@Aariso0` approves it.
- A new commit pushed after the owner's approval dismisses that approval.
- The owner's own pull requests cannot show an approval from the owner; the owner
  merges them through the admin bypass instead.
- The owner can still bypass the review requirement on anyone's pull request.
  Only the owner has that power.
- `tests/repository_governance.rs` pins the CODEOWNERS rule that the ruleset
  relies on.
