# DONT: overcalls over their suitless bids

Agreed 2026-12-29 (the user's write-up, then four answers). It replaces
`notrump overcalls: TODO (DONT)` (`competitive::part_scores`). Strengths are
TP. They move with **d\*** (the situation, `notes/dstar`) and with the
**price**: +3 TP per level above the 2 level (`Adjustments::hcp_per_level`).
So DONT at the 3 level is rare.

## Where it applies

It applies over their bids that show no suit (`overcalls::over_no_suit_shown`):
1NT, 2NT, 2♣ (strong), 2♣-2♦, 2♣-2♦-2NT, 2♦-2NT and 2♦-2♥-2NT. It applies
directly and in the balancing seat (1NT P P ?).

**Assumed:** the balancing seat uses the same menu.

Once they bid a natural suit, DONT stops. From then on the standard menus
apply: overcalls, competitive support and reopening. That includes 1♣-1♥-1NT
(suits shown), a Jacoby transfer, or a completed Stayman. A transfer or
Stayman counts as showing its suit.

## The overcalls

Over 1NT:

| Call | Shows | TP |
|---|---|---|
| X | one suit, 6+ (any; spades with 11+) | 11+ |
| 2♣ | 5+ clubs and 4+ of a higher suit | 11+ |
| 2♦ | 5+ diamonds and 4+ of a higher suit | 11+ |
| 2♥ | 5+ hearts and 4+ spades | 11+ |
| 2♠ | 6+ spades | 8-10 |

**Over the higher openings** the structure is the same, starting from the
cheapest call:
- X is one 6+ suit.
- Each suit from the cheapest legal bid upwards shows it plus 4+ of a higher
  suit.
- The top suit is the six-card one.

For example:
- Over 2NT: X, then 3♣, 3♦, 3♥, and 3♠ for six spades.
- Over 2♣: X, then 2♦ (♦ + higher), 2♥ (♥ + ♠), 2♠ (six spades), and 3♣
  (♣ + higher).

Each bid carries the price of its level as well as d\*. So 3♣ over 2♣ or 2NT
needs 3 more than the table.

**Assumed:**
- The 2♠ six-card bid is only at the 2 level (over 1NT and 2♣). At the 3
  level the price leaves no 8-10, so six spades double there.
- No upper limit on any bid.
- X isn't marked forcing: the advancer's relay takes every hand without
  something better.

## Advancer

The advancer is the overcaller's partner.

**Over X:**
- The relay to the cheapest suit (2♣ over 1NT) asks for the suit. The
  overcaller passes with it, or bids the suit.
- 2NT asks (12+).
- Natural 6+ to play, cheapest.

**Over a two-suiter:**
- **Pass** with tolerance for the suit shown.
- **One step up** asks the overcaller to pass or correct to their second
  suit. Bid it with 4+ in every possible second suit, or with 3+ in each and
  at most one card in the suit shown.
- **2NT** asks (12+).
- **Natural 6+** to play, cheapest.

**Over 2♠:**
- Pass, or a natural 6+ suit.

**Assumed:**
- No 2NT ask over 2♠.
- The ask exists only where 2NT is still available (over 1NT, 2♣ and 2♣-2♦).

### The overcaller's answers to 2NT (12+)

After X:

| Call | Shows |
|---|---|
| 3♣ / 3♦ / 3♥ / 3♠ | six of that suit, minimum (≤ 12 TP) |
| 3NT | a six-card minor, maximum (13+) |
| 4♥ / 4♠ | six of that major, maximum (13+) |

After 2♣ (clubs and a higher suit):

| Call | Shows |
|---|---|
| 3♣ | minimum (≤ 12). The advancer can bid up the line to stop at 3 in the second suit, or bid 3NT. |
| 3♦ / 3♥ / 3♠ | 4+ in that suit, maximum (13+) |

**Assumed:** after 2♦ and 2♥ the answers follow the 2♣ pattern. 3♣ is the
artificial minimum, and the second suit at 3 shows a maximum.

## Our defence

The defence is the opener's side. The responder uses the standard menus,
with d\* applied.

**Over X (one unknown suit):**
- No stayman or transfers.
- Responder bids naturally: a 5+ suit, cheap with d\* (d\* about 2-3, so 7-8
  TP at the 2 level), or passes.

**Over a suited bid:**
- The suit shown is their suit.
- Responder has the competitive-support menu: the takeout double (3+ in the
  other suits, 11+ less the d\* discount, about 8-9+), a new suit 5+, and 3NT
  with their suit stopped.
- The 3NT acts as a stopper-showing bid against their minor. It's the
  competitive 3NT, which already needs their suits stopped.

**Interrupted X:** if we bid over their X (1NT X 2♥), the X counts as an
interrupted double (`view::read_interrupted`). The DONT side is then on its
standard overcall menu over 2♥.

## Example lines

Auctions are written in rows of four.

```
1NT  X    P    2♣
P    2♥
```

- 1NT: 15-17 balanced.
- X: one 6+ suit.
- P: responder can't compete.
- 2♣: the relay.
- P: opener's reopening menu (only a 5+ new suit can apply).
- 2♥: the overcaller corrects to the six-card suit.

```
1NT  2♦   P    2♥
P    2♠
```

- 2♥: responder (the advancer) asks for the second suit. It holds 4+ hearts
  and spades, or 3+ of each and at most one diamond.
- 2♠: five diamonds and four spades, so the overcaller corrects.

```
1NT  X    2♥   P
P    P
```

- 2♥: a natural 5+ hearts, 7-8 TP with d\*.
- The DONT side is then on its standard overcall menu over hearts, because
  the X was interrupted.

```
1NT  2♦   X    P
2♥   P    P    P
```

- X: responder's competitive-support takeout double (3+ in the suits other
  than diamonds, about 8-9+ with d\*).

```
1NT  2♦   3NT  P
P    P
```

- 3NT: game values with diamonds stopped.

```
1NT  X    P    2NT
```

- 2NT: the advancer asks, 12+. The overcaller answers from the X table.

```
1NT  2♣   P    2NT
```

- 2NT: the advancer asks, 12+. The overcaller answers from the 2♣ table.

Not in scope: overcalls over their artificial bids that do show a suit
(doubling a transfer, say). They wait until those bids are read as natural.

## Status, 2026-12-29

Built (`competitive::dont`):
- The overcalls.
- The advancer's relay, preference, 2NT ask and own 6+ suit.
- The overcaller's pass-or-correct and its answers to the ask.
- Our defence: over our 1NT, the shared competitive menu is now open to
  responder, plus the takeout double over their DONT suit. Opener answers it
  as a negative double.

Found while building:
- **d\* gives no discount over 1NT (2♦).** The DONT bids have no maximum, so
  RHO reads as 11-29. A 2-level new suit then needs 11 (8 + 3 for the
  level), not the 7-8 the write-up expected.
- Over 2♣-2♦-2NT no hand can afford DONT.
- Over 2♣ and 2NT our side's defence is still the old menus.

Not yet:
- The advancer's continuations after the ask's answers (up the line to the
  second suit), beyond the generic game states.
- After an interrupted X (1NT X 2♥), the DONT side's standard overcall
  menu: the natural menu wants a natural opening, so it passes.
