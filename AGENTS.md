# Repository instructions

Follow the user's global instructions and current session authorization first.

- Read PROJECT_DOCTRINE.md and CURRENT_STATE.md, then only the implementation
  and reconstruction documents relevant to the task.
- Preserve working source, configuration and operator policy. Actual machine
  behavior requires live proof; tests and historical captures are not that proof.
- Use existing native owners and deployment/verify/rollback paths. Never restore
  a whole old snapshot over unrelated newer work.
- Keep secrets, biometric enrollment and runtime receipts out of Git.
- Batch independent read-only checks; reuse evidence unless plausible drift
  changes the decision. Continue authorized work without routine approval gates.
- Use focused branches, small commits and PRs; do not merge without operator
  authorization. Prefer local checks and avoid unnecessary Actions runs.
- Document only unique reconstruction, configuration, recovery or policy
  information. Git/PR history owns progress, test transcripts and old decisions.