# 02: Transactions

Branch: `codex/c1-transactions`, from 01's branch.

Implement `transaction_id` (currently rejected as unsupported). A transaction groups several commands and applies all or nothing: validate every command against one staged copy, send nothing to the engine until all pass, apply as one revision bump, and return one structured error naming the failing command index if any fails. Bound the number of commands per transaction and document the limit. Queries inside a transaction are rejected.

Done when: tests show a failing third command leaves the project and the engine untouched, a passing transaction bumps the revision once, and the limit is enforced (T07).
