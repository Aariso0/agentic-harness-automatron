# 0015: No reasoning in the read path

- Status: accepted
- Date: 2026-10-24

## Context

_Settled by: layering._

That is the caller's job. A layer that decides what matters cannot be replaced,
and cannot be reasoned about independently — and pruning already removes nodes,
so a pruning rule that *also* made a judgement call would be invisible.

Pruning removes **noise** (degenerate bounds, redundant containers). It does not
remove **relevance**. That line is the whole boundary.

## Decision

This crate extracts and reports. It does not rank, score, summarize, prioritize,
or judge whether a state change is important.

## Alternatives considered

None recorded.

## Consequences

**Cost.**

Some duplication across consumers. That is the price of a replaceable read layer.
