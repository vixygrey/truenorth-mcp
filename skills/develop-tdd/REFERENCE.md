# Develop TDD Reference

## Vertical slices

Write one test, then the code that passes it, then the next test. Writing every test
first and then all the code tests imagined behavior instead of real behavior, and the
tests stop noticing real changes.

```text
Wrong (horizontal):
  RED:   test1, test2, test3
  GREEN: impl1, impl2, impl3

Right (vertical):
  test1 -> impl1
  test2 -> impl2
  test3 -> impl3
```

## FIRST

Check each test, or each test file in an audit, against all five criteria. Fix a
failure, then run `truenorth_verify_gate` again to confirm the suite still passes.

| Criterion       | The test                                                                   |
| --------------- | -------------------------------------------------------------------------- |
| Fast            | Runs in milliseconds, with no real network, disk, or sleep it doesn't need |
| Independent     | Passes alone and in any order, and shares no mutable state                 |
| Repeatable      | Gives the same result on every machine, with clocks and randomness fixed   |
| Self-validating | Asserts its own outcome, so nobody reads output to judge it                |
| Timely          | Was written before the code it covers, at red                              |

A quick audit checks Fast, Independent, and Self-validating, which need no context.

## Visual slices

For a UI component where unit tests are brittle:

1. Move the logic, such as state transitions, formatting, and validation, into a
   controller, view model, or hook. Build that test-first through the normal cycle.
2. For the view itself, write the component signature and a preview or snapshot that
   fails, then implement it and verify it by running it, previewing it, or with a
   snapshot test.
3. Refine the styling until it matches the design, then commit the slice.
