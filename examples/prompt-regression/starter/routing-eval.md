# Ticket support routing

Route each message by the outcome the customer asks for. Use `refund` when they want their payment returned, `delivery` when they ask about ticket arrival, and `other` for everything else. A customer can mention an outcome they explicitly decline.

## Baseline prompt

```text
Return exactly one label. If the customer explicitly asks for a refund using the word “refund”, return refund. If they ask when their tickets will arrive, return delivery. Otherwise return other.
```

## Candidate prompt

```text
Return exactly one label. If the message mentions a refund or asks for money back, return refund. Otherwise, if the customer asks when their tickets will arrive, return delivery. For everything else return other.
```

## Labeled cases and example outputs

For each prompt, award one point for an exact match to the expected label. All five cases have equal weight. The two output columns contain hand-written examples.

| ID | Customer message | Expected | Baseline output | Candidate output |
| --- | --- | --- | --- | --- |
| R01 | Please send me a refund for my ticket. | refund | refund | refund |
| R02 | The show was canceled. Please give me my money back. | refund | other | refund |
| R03 | I don’t want a refund. When will the tickets arrive? | delivery | delivery | refund |
| R04 | When will my tickets arrive? | delivery | delivery | delivery |
| R05 | Can I bring an umbrella to the concert? | other | other | other |
