# Grill Me Reference

## Docs mode

1. List the external libraries, APIs, and framework behaviors, and the version of each.
2. Fetch official, version-matched sources, in this order: the API reference for the exact
   method, versioned docs and changelogs, migration guides, then official limits and error
   guidance.
3. For each assumption, record the plan's claim, the source URL, a quoted detail such as
   a signature, version, deprecation, quota, timeout, or documented error, and whether the
   source confirms it.
4. State each mismatch precisely, and don't soften it into a suggestion:

   > The plan calls `library.doThing(a, b)`. The [API reference](https://example.com)
   > documents `doThing(config: {a, b})`, so the positional call fails.

5. Apply each correction after the user confirms the decision it implies. Record a fact
   that no official source settles as an open question.

| Assumption     | Official source | Quoted detail    | Verdict                             | Correction         |
| -------------- | --------------- | ---------------- | ----------------------------------- | ------------------ |
| `<plan claim>` | `<URL>`         | `<exact detail>` | confirmed, corrected, or unresolved | `<change or none>` |

## Glossary

```md
# Glossary

## Orders

| Term        | Definition                                              | Avoid                 |
| ----------- | ------------------------------------------------------- | --------------------- |
| **Order**   | A customer's request to purchase one or more items      | Purchase, transaction |
| **Invoice** | A request for payment sent to a customer after delivery | Bill                  |

## Relationships

- An **Order** produces one or more **Invoices**.

## Flagged ambiguities

- "account" meant both **Customer** and **User**. They are separate concepts.
```

Group terms under headings when they cluster. Leave out general programming terms, such
as timeouts and error types, even when the project uses them a lot.

## ADR

Write ADRs in the project's ADR directory, numbered in sequence: `0001-slug.md`. Number a
new one after the highest existing number. An ADR can be one paragraph:

```md
# Short title of the decision

The context, what was decided, and why, in one to three sentences.
```

Add a status, the considered options, or the consequences only when they help a future
reader. Good candidates are an architectural shape, an integration pattern between
contexts, a technology choice with lock-in, a scope boundary, a deliberate deviation from
the obvious path, or a constraint the code doesn't show.
