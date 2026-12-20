# E2E Testing via Owner Fork (No Scratch Repository)

CogsBeacon consolidates end-to-end GitHub Actions verification onto the owner's own fork
(`kakashi3lite/CogsBeacon` -> `Dalecabra/CogsBeacon`) rather than maintaining a separate scratch
repository. Every step below is fork-safe: `pull_request` runs with a read-only token, and the
comment companion uses `workflow_run` without checking out pull request code. Never use
`pull_request_target`.

## Prerequisites

1. `main` on `Dalecabra/CogsBeacon` has `.github/workflows/e2e.yml` (producer) and, if testing
   sticky PR comments directly on the main repo, the fork-safe companion modeled on
   `examples/workflows/cogsbeacon-comment.yml` pointing at `workflows: ["E2E"]`.
2. Owner fork `kakashi3lite/CogsBeacon` exists and is synced with `Dalecabra/CogsBeacon:main`.

## 1. Same-repo PR + sticky comment update (two pushes)

```sh
# From your local checkout of Dalecabra/CogsBeacon
git checkout -b e2e/same-repo-check main
git commit --allow-empty -s -m "test: trigger E2E pass 1"
git push -u origin e2e/same-repo-check
gh pr create --repo Dalecabra/CogsBeacon --base main --head e2e/same-repo-check \
  --title "test: E2E same-repo verification" --body "Temporary E2E check; close after verifying."
```

Verify pass 1:
- Confirm the `E2E` workflow completes green and uploads the `cogsbeacon-report` artifact
  containing `report.json`, `report.md`, and `head-sha.txt`.
- If the sticky-comment companion workflow is enabled on `main`, confirm `gh pr view <PR> --comments`
  shows exactly **1** `github-actions[bot]` comment starting with `<!-- cogsbeacon:v1 -->`.

Push a second commit to verify in-place sticky update:

```sh
git commit --allow-empty -s -m "test: trigger E2E pass 2 (sticky update)"
git push origin e2e/same-repo-check
```

Verify pass 2:
- Confirm the comment count starting with `<!-- cogsbeacon:v1 -->` is still **1**, with the same
  comment ID updated in place.

## 2. Fork PR verification (`kakashi3lite/CogsBeacon` -> `Dalecabra/CogsBeacon`)

```sh
# Sync your fork and push a test branch to the fork remote
gh repo sync kakashi3lite/CogsBeacon --source Dalecabra/CogsBeacon --branch main
git remote add fork git@github.com:kakashi3lite/CogsBeacon.git 2>/dev/null || true
git checkout -b e2e/fork-pr-check main
git commit --allow-empty -s -m "test: trigger fork-PR E2E"
git push -u fork e2e/fork-pr-check
gh pr create --repo Dalecabra/CogsBeacon --base main --head kakashi3lite:e2e/fork-pr-check \
  --title "test: E2E fork-PR verification" --body "Temporary fork-PR E2E check."
```

Verify fork PR:
- Confirm the `E2E` `pull_request` job succeeds with read-only `contents: read` permissions and
  uploads `cogsbeacon-report` (including `head-sha.txt` matching the fork commit SHA).
- Confirm the companion comment workflow (when enabled) runs in `Dalecabra/CogsBeacon`, downloads
  only the artifact without checking out PR code, validates schema/marker/size/SHA, and posts the
  sticky comment on the fork PR.
- Close both temporary PRs and delete the `e2e/*` branches after recording run URLs in
  `docs/dev/RELEASE_CHECKLIST.md`.

 
 