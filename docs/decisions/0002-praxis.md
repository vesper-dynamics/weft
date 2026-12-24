# 0002 · Keep task progress in the Praxis ledger

Implemented · [Decision index](README.md)

## Problem

A conversation can lose an objective or present a superseded success as proof. Replaying every turn also ties task lifetime to a provider window.

## Decision

[Task](../../../bd-praxis/src/lib.rs) owns the objective, constraints, focused steps, receipts and human decisions. A validated revision changes only pending work. A receipt identifies one attempt. The host retires a verified plan after displaying it.

## Consequences

The ledger survives model changes within a session. It incurs explicit retry and proof bookkeeping. There is no disk recovery. A future checkpoint format must preserve identity and privacy before it can restore proof.

## Check

Use `python3 scripts/context.py ledger`. See `praxis/tests/ledger.rs` for regression coverage.
