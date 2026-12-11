---
name: grill-me
description: "Stress-test a design or plan with the user one question at a time: resolve the hard decisions, check external APIs against official docs, pin down the domain model, and settle the glossary. Use it before building something with open design questions."
kind: prose
---

# Grill Me

Use this skill when a design has open decisions, depends on an external API, or uses
domain terms people read differently. Say which mode you're using before you start. The
default is Design.

| Mode     | Use it when                                                     |
| -------- | --------------------------------------------------------------- |
| Design   | The plan has hard decisions to settle                           |
| Docs     | The plan relies on an external library, framework, or API       |
| Domain   | Core entities need invariants, legal transitions, and scenarios |
| Glossary | Terms are ambiguous, overloaded, or have competing synonyms     |

## In every mode

- Walk the design tree one branch at a time, and settle dependent decisions in order.
- Ask one question at a time, with your recommended answer.
- Find facts yourself: from the code, the official docs, or the API. Ask the user only for
  decisions, which are trade-offs, preferences, and priorities.
- Don't act on the plan, write specs, or slice tasks until the user confirms you share
  the same understanding.

## Design

Challenge each hard decision until it holds. "Seems right" isn't a decision. Name the
tensions and resolve them before build starts.

## Docs

List every external library, API, and framework behavior the plan relies on, with the
version. Check each against the official, version-matched reference, changelog, or
migration guide. A blog post or search summary doesn't count when an official source
exists. Record each assumption with its source URL, a quoted detail, and a verdict:
confirmed, corrected, or unresolved. See [REFERENCE.md](REFERENCE.md#docs-mode).

## Domain

- Capture each core entity's invariants, what must always hold, and its legal state
  transitions.
- Test relationships with concrete scenarios that probe the edge cases.
- When the user says how something works, check the code. Raise any contradiction.
- When the plan touches shared state or concurrency, list each shared mutable location,
  who reads and writes it, and how access is synchronized. Flag check-then-act and
  non-atomic read-modify-write races with a severity.
- Offer an ADR only for a decision that's hard to reverse, surprising without context, and
  the result of a real trade-off. See [REFERENCE.md](REFERENCE.md#adr).

## Glossary

1. Find the domain terms in the conversation and the code.
2. Flag one word used for two concepts, two words for one concept, and vague terms.
3. Pick one canonical term for each concept, with aliases to avoid. Keep each definition
   to one sentence that says what the term is.
4. Write the glossary to `.agent/memories/glossary.md` as terms resolve, not in one batch.
   Include only terms a domain expert would use. See
   [REFERENCE.md](REFERENCE.md#glossary).
5. On a later run, read the glossary first and challenge any term the user uses against
   it.

## Verify

Every hard decision has a recorded answer, every external assumption has a verdict with an
official source, and the user confirmed the shared understanding.

Next: plan-work
