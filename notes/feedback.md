# Practice feedback

Written by `practice` (type `feedback` once the bidding is over). Each entry has the deal's facts: the hands, the auction, what the system said about each call, and the result.

**Status** goes at the start of each heading:

- **OPEN**: not yet looked at.
- **ADDRESSED**: changed in the system. The response says how, and when.
- **CLOSED**: decided not to change it. The response says why.

### F1. OPEN: Here because N is a passed hand we don't use forcing 1NT. Instead we use 1NT: 6-

- **Deal:** 2026-12-27, practice seed 2, deal 1, N deals, nobody vulnerable (`practice 2`, then deal 1).
- **Feedback:**
  > Here because N is a passed hand we don't use forcing 1NT. Instead we use 1NT: 6-10 and 2NT 11-12 invite and 3NT 13+ (H stopper), 3S: 13+ (no H stopper) 
  > 
  > Let's fold this in with "general 3NT fixes."
- **Hands:**
  - N: `J.K653.AT543.Q62` (11 TP, 10 HCP, 1=4=5=3)
  - E: `A53.JT7.872.K985` (8 TP, 8 HCP, 3=3=3=4)
  - S: `K9762.Q92.QJ.AT4` (12 TP, 12 HCP, 5=3=2=3)
  - W: `QT84.A84.K96.J73` (10 TP, 10 HCP, 4=3=3=3)
- **Auction:**

```
N     E     S     W
P     P     1♠    P
1NT   P     2♣    P
2NT   P     P     P
```

- **Each call** (seat, call, what the system said about it):
  1. N P: `P: too weak | 8-11 TP, (not bid 2♦, not bid 2♥, not bid 2♠, not bid 3♣, not bid 3♦, not bid 3♥, not bid 3♠)`
  2. E P: `P: too weak | 8-11 TP, (not bid 2♦, not bid 2♥, not bid 2♠, not bid 3♣, not bid 3♦, not bid 3♥, not bid 3♠)`
  3. S 1♠: `1♠: major opening | 12-14 TP, (♠ 5+), (♠ >= ♥)`
  4. W P: `P: too weak | 0-10 TP`
  5. N 1NT: `1NT: 1NT forcing | 11 TP, (♠ 0-2), (not bid 2NT, not bid 3♣, not bid 3♦)`
  6. E P: `P: too weak | 0+ TP`
  7. S 2♣: `2♣: 1M-1NT: better minor | 12-14 TP, (♠ 5), (♣ >= ♦, ♦ 0-3), (not bid 2♥)` **South bid P; the system's call was kept.**
  8. W P: `P: too weak | 1-11 TP`
  9. N 2NT: `2NT: 1M-1NT: notrump invite | 11 TP, (♥ 0-7)`
  10. E P: `P: too weak | 0+ TP`
  11. S P: `P: too weak | 12 TP`
  12. W P: `P: too weak | 6+ TP`
- **Result:**

```
Contract: 2NT by N, makes (8 tricks): +120 for N-S, -1 IMPs vs par
Par: 1♥ by N/S, makes +2: +140

Makes double dummy, by declarer:
    ♣   ♦   ♥   ♠  NT
N   2   3   3   2   2
S   2   3   3   2   2
E   —   —   —   —   —
W   —   —   —   —   —
```

- **Response:** 

### F2. OPEN: Here instead of bidding 4C S should bid 3S -> GF strength, no H s according to s

- **Deal:** 2026-12-27, practice seed 2, deal 7, S deals, nobody vulnerable (`practice 2`, then deal 7).
- **Feedback:**
  > Here instead of bidding 4C S should bid 3S -> GF strength, no H s according to some "game state reachback" lines, which I'll define better. But approximately: 3NT if H stopper, 3S if not (or could 4C with a good C fit.) Let's also make sure to adress this line in the 3NT reqork.
- **Hands:**
  - N: `T.KJ763.KT84.QJ3` (11 TP, 10 HCP, 1=5=4=3)
  - E: `K9864.5.Q653.T98` (6 TP, 5 HCP, 5=1=4=3)
  - S: `AQJ73.T92.A7.K72` (14 TP, 14 HCP, 5=3=2=3)
  - W: `52.AQ84.J92.A654` (11 TP, 11 HCP, 2=4=3=4)
- **Auction:**

```
N     E     S     W
            1♠    P
1NT   P     2♣    P
2NT   P     4♣    P
P     P
```

- **Each call** (seat, call, what the system said about it):
  1. S 1♠: `1♠: major opening | 12-14 TP, (♠ 5+), (♠ >= ♥)`
  2. W P: `P: too weak | 11 TP, (not bid 2♣, not bid 2♦, not bid 2♥)`
  3. N 1NT: `1NT: 1NT forcing | 11-12 TP, (♠ 0-2), (not bid 3♣, not bid 3♦, not bid 3♥)`
  4. E P: `P: too weak | 0-11 TP`
  5. S 2♣: `2♣: 1M-1NT: better minor | 12-14 TP, (♠ 5), (♣ >= ♦, ♦ 0-3), (not bid 2♥)`
  6. W P: `P: too weak | 11+ TP, (not bid X)`
  7. N 2NT: `2NT: 1M-1NT: notrump invite | 11+ TP, (♠ 0-2)`
  8. E P: `P: too weak | 0-15 TP`
  9. S 4♣: `4♣: notrump game: no stopper, 4m | 13-14 TP, (♥ 0-3), (no ♥ stopper), (♣ > ♦)` **South bid 3NT; the system's call was kept.**
  10. W P: `P: no competing at 3NT or higher yet (no bid is on offer here)`
  11. N P: `P: to play | 11+ TP, (not bid 4♦)`
  12. E P: `P: no competing at 3NT or higher yet (no bid is on offer here)`
- **Result:**

```
Contract: 4♣ by S, down 2 (8 tricks): -100 for N-S, -11 IMPs vs par
Par: 4♥ by N/S, makes: +420

Makes double dummy, by declarer:
    ♣   ♦   ♥   ♠  NT
N   2   2   4   2   3
S   2   2   4   2   3
E   —   —   —   —   —
W   —   —   —   —   —
```

- **Response:** 

### F3. OPEN: This is a missed game with 28 collective HCP. We likely need some more "natural"

- **Deal:** 2026-12-27, practice seed 2, deal 10, E deals, nobody vulnerable (`practice 2`, then deal 10).
- **Feedback:**
  > This is a missed game with 28 collective HCP. We likely need some more "natural" development from this kind of position for E and W. I am not sure of the best way to do this, I think it's some kind of "competitive development" or "interrupted development" style bids for E here. It could be motivated by the wide open W range. The bids I'd imagine being available to E are fit confirming in H at reasonable levels (2H = 12-14, 3H = 15-16, 4H = 17+) and the NT bid here12-14, or a C bid. Maybe we should kick the tyres on "system on" standard development bids iin tabsence of a bid suit, or even with a bid opposition suit? I'm unssure. Let's fold this in with "game state improvements"
- **Hands:**
  - N: `Q92.J43.Q987.T92` (5 TP, 5 HCP, 3=3=4=3)
  - E: `AT6.2.AJ32.KJ874` (14 TP, 13 HCP, 3=1=4=5)
  - S: `K543.K95.KT54.63` (9 TP, 9 HCP, 4=3=4=2)
  - W: `J87.AQT876.6.AQ5` (14 TP, 13 HCP, 3=6=1=3)
- **Auction:**

```
N     E     S     W
      1♣    X     1♥
P     P     P
```

- **Each call** (seat, call, what the system said about it):
  1. E 1♣: `1♣: minor opening | 12-14 TP, (♣ 3+), (♣ > ♦ or ♦ 0-3), (not bid 1♥, not bid 1♠)`
  2. S X: `X: strong double, takeout double | 9-10 TP, (♠ 3+, ♥ 3+, ♦ 3+), (not bid 1♦, not bid 1♥, not bid 1♠, not bid 2♦, not bid 2♥, not bid 2♠)`
  3. W 1♥: `1♥: competitive new suit | 12-23 TP, (♥ 5+), (♥ > ♠, ♥ >= ♦), (not bid 4♥, not bid 4♠)`
  4. N P: `P: too weak | 0-6 TP`
  5. E P: `P: to play | 12-15 TP`
  6. S P: `P: too weak | 9-11 TP`
- **Result:**

```
Contract: 1♥ by W, makes +4 (11 tricks): -200 for N-S, +12 IMPs vs par
Par: 6♣ by E/W, makes: -920

Makes double dummy, by declarer:
    ♣   ♦   ♥   ♠  NT
N   —   —   —   —   —
S   —   —   —   —   —
E   6   2   5   4   4
W   6   2   5   3   3
```

- **Response:** 

### F4. OPEN: This is a pretty hard hand to bid but there's just a response node we're yet to 

- **Deal:** 2026-12-27, practice seed 2, deal 14, E deals, nobody vulnerable (`practice 2`, then deal 14).
- **Feedback:**
  > This is a pretty hard hand to bid but there's just a response node we're yet to define that can help. 1 lower - 3 higher = semi solid suit 6+. Semi solid is 2 of the 3 honours, though we could consider a cheaper definition. This is invite to 3nt and we can go from there.
- **Hands:**
  - N: `JT94.J754.5.A864` (6 TP, 6 HCP, 4=4=1=4)
  - E: `AK72.92.K64.Q953` (12 TP, 12 HCP, 4=2=3=4)
  - S: `865.KQT63.9.JT72` (7 TP, 6 HCP, 3=5=1=4)
  - W: `Q3.A8.AQJT8732.K` (16 TP, 16 HCP, 2=2=8=1)
- **Auction:**

```
N     E     S     W
      1♣    P     2♦
P     2♠    P     2NT
P     3NT   P     P
P
```

- **Each call** (seat, call, what the system said about it):
  1. E 1♣: `1♣: minor opening | 12-14 TP, (♣ 3+), (♣ > ♦ or ♦ 0-3), (not bid 1♥, not bid 1♠)`
  2. S P: `P: too weak | 6-7 TP, (not bid 2♦, not bid 2♥, not bid 2♠)`
  3. W 2♦: `2♦: 2♦ over 1♣ | 13+ TP, (♦ 4+), (♥ 0-3, ♠ 0-3)`
  4. N P: `P: too weak | 0-15 TP`
  5. E 2♠: `2♠: 2/1: second suit, notrump game: show a stopper | 12+ TP, (♠ 4+, ♣ 0-5), (not bid 2♥)`
  6. S P: `P: artificial overcalls: TODO | 0+ TP`
  7. W 2NT: `2NT: 2/1: waiting 2NT | 13+ TP, (♠ 1+), (♥ stopper)`
  8. N P: `P: artificial overcalls: TODO | 0+ TP`
  9. E 3NT: `3NT: notrump game | 12-20 TP, (♠ stopper), (not bid 3♦)`
  10. S P: `P: no competing at 3NT or higher yet (no bid is on offer here)`
  11. W P: `P: to play | 13-21 TP`
  12. N P: `P: no competing at 3NT or higher yet (no bid is on offer here)`
- **Result:**

```
Contract: 3NT by W, makes +3 (12 tricks): -490 for N-S, +11 IMPs vs par
Par: 6NT by E/W, makes: -990

Makes double dummy, by declarer:
    ♣   ♦   ♥   ♠  NT
N   —   —   —   —   —
S   —   —   —   —   —
E   1   6   1   2   6
W   1   6   1   2   6
```

- **Response:** 

### F5. OPEN: Please pull up this hand when we do the 3NT rework. Basically, we need the escap

- **Deal:** 2026-12-27, practice seed 2, deal 17, N deals, nobody vulnerable (`practice 2`, then deal 17).
- **Feedback:**
  > Please pull up this hand when we do the 3NT rework. Basically, we need the escape bid to not clash with the no stopper invite bid. For this exact hand we could fsf and then w could use 2d as the no stopper bid.
- **Hands:**
  - N: `KT32.Q532.QT6.A4` (11 TP, 11 HCP, 4=4=3=2)
  - E: `8764.8.A82.QT632` (6 TP, 6 HCP, 4=1=3=5)
  - S: `Q95.KJT9.93.K975` (9 TP, 9 HCP, 3=4=2=4)
  - W: `AJ.A764.KJ754.J8` (15 TP, 14 HCP, 2=4=5=2)
- **Auction:**

```
N     E     S     W
P     P     P     1♦
P     1♠    P     2♥
P     3♦    P     P
P
```

- **Each call** (seat, call, what the system said about it):
  1. N P: `P: too weak | 8-11 TP, (not bid 2♦, not bid 2♥, not bid 2♠, not bid 3♣, not bid 3♦, not bid 3♥, not bid 3♠)`
  2. E P: `P: too weak | 6-7 TP, (not bid 2♦, not bid 2♥, not bid 2♠)`
  3. S P: `P: too weak | 8-11 TP, (not bid 2♦, not bid 2♥, not bid 2♠, not bid 3♣, not bid 3♦, not bid 3♥, not bid 3♠)`
  4. W 1♦: `1♦: minor opening | 15-17 TP, (♦ 3+), (♦ >= ♣), (not bid 1♥, not bid 1♠, not bid 1NT)`
  5. N P: `P: too weak | 11 TP, (not bid X, not bid 1♥, not bid 1♠, not bid 2♣)`
  6. E 1♠: `1♠: major 1-over-1 | 6+ TP, (♠ 4+), (not bid 1♥)`
  7. S P: `P: too weak | 0+ TP`
  8. W 2♥: `2♥: 1m-1y: reverse | 15-17 TP, (♥ 4+, ♦ 5), (not bid 3♠)`
  9. N P: `P: too weak | 1+ TP`
  10. E 3♦: `3♦: escape: partner's first suit, escape: a six-card suit already bid | 6-7 TP, (♦ 2+)`
  11. S P: `P: too weak | 5+ TP`
  12. W P: `P: no development coded (no bid is on offer here)`
  13. N P: `P: too weak | 5+ TP`
- **Result:**

```
Contract: 3♦ by W, down 1 (8 tricks): +50 for N-S, -2 IMPs vs par
Par: 3♦x by E/W, down 1: +100

Makes double dummy, by declarer:
    ♣   ♦   ♥   ♠  NT
N   —   —   2   —   —
S   —   —   2   —   1
E   1   2   —   —   —
W   1   2   —   —   —
```

- **Response:** 

### F6. OPEN: Here we have way too many points not to play. Probably a 3NT bid will show up wh

- **Deal:** 2026-12-27, practice seed 2, deal 30, E deals, nobody vulnerable (`practice 2`, then deal 30).
- **Feedback:**
  > Here we have way too many points not to play. Probably a 3NT bid will show up when we reform game states. We should also consider a 3H cue bid that is GF. My guess is this sHandle this with the reform of game states + competitive development.
- **Hands:**
  - N: `AK7.73.962.QJ764` (10 TP, 10 HCP, 3=2=3=5)
  - E: `6.QJ6542.J74.AT5` (8 TP, 8 HCP, 1=6=3=3)
  - S: `QJ952.AK9.AKQ.K2` (22 TP, 22 HCP, 5=3=3=2)
  - W: `T843.T8.T853.983` (0 TP, 0 HCP, 4=2=4=3)
- **Auction:**

```
N     E     S     W
      2♦    P     2♥
3♣    P     3♠    P
P     P
```

- **Each call** (seat, call, what the system said about it):
  1. E 2♦: `2♦: multi 2♦ | 8-11 TP, (♥ 6+ or ♠ 6+), (not bid 3♣, not bid 3♦, not bid 3♥, not bid 3♠)`
  2. S P: `P: artificial overcalls: TODO | 0+ TP`
  3. W 2♥: `2♥: multi pass or correct | 0-14 TP`
  4. N 3♣: `3♣: overcall | 10-17 TP, (♣ 5+), (♣ > ♠, ♣ > ♦)`
  5. E P: `P: messy: pass (no bid is on offer here)`
  6. S 3♠: `3♠: competitive new suit | 14-23 TP, (♠ 5+), (♠ >= ♦), (not bid 4♠)` **South bid 4NT; the system's call was kept.**
  7. W P: `P: messy: pass (no bid is on offer here)`
  8. N P: `P: to play | 10 TP`
  9. E P: `P: messy: pass (no bid is on offer here)`
- **Result:**

```
Contract: 3♠ by S, makes +3 (12 tricks): +230 for N-S, -13 IMPs vs par
Par: 6NT by N/S, makes: +990

Makes double dummy, by declarer:
    ♣   ♦   ♥   ♠  NT
N   5   5   2   6   6
S   5   5   2   6   6
E   —   —   —   —   —
W   —   —   —   —   —
```

- **Response:** 

### F7. OPEN: This is not a great hand. I think there are two needed changes. 1: formal stoppe

- **Deal:** 2026-12-27, practice seed 2, deal 31, S deals, nobody vulnerable (`practice 2`, then deal 31).
- **Feedback:**
  > This is not a great hand. I think there are two needed changes. 1: formal stoppers in the minors, we can only call on these when opps have bid in the m suits (and so we need a stopper to bid NT.) I think E bidding 2NT is the correct line. And, rather than just having 4C as a 4 level bid, we might as well have H and S there as well.
- **Hands:**
  - N: `87.J984.53.QJ653` (4 TP, 4 HCP, 2=4=2=5)
  - E: `Q964.A73.AK6.T94` (13 TP, 13 HCP, 4=3=3=3)
  - S: `AJ53.QT2.Q987.A7` (13 TP, 13 HCP, 4=3=4=2)
  - W: `KT2.K65.JT42.K82` (10 TP, 10 HCP, 3=3=4=3)
- **Auction:**

```
N     E     S     W
            1♦    X
P     4♣    P     P
P
```

- **Each call** (seat, call, what the system said about it):
  1. S 1♦: `1♦: minor opening | 12-14 TP, (♦ 3+), (♦ > ♣ or (♦ >= ♣, ♦ 4+)), (not bid 1♥, not bid 1♠)`
  2. W X: `X: strong double, takeout double | 9-10 TP, (♠ 3+, ♥ 3+, ♣ 3+), (not bid 1♥, not bid 1♠, not bid 2♥, not bid 2♠)`
  3. N P: `P: can't compete | 0-5 TP`
  4. E 4♣: `4♣: takeout: double jump | 12-14 TP, (♦ 0-3 or ♠ 4+ or ♥ 4+), (not bid P)`
  5. S P: `P: messy: pass (no bid is on offer here)`
  6. W P: `P: to play | 9-17 TP`
  7. N P: `P: messy: pass (no bid is on offer here)`
- **Result:**

```
Contract: 4♣ by E, down 4 (6 tricks): +200 for N-S, +12 IMPs vs par
Par: 3NT by E/W, makes: -400

Makes double dummy, by declarer:
    ♣   ♦   ♥   ♠  NT
N   1   —   1   —   —
S   1   —   1   —   —
E   —   2   —   3   3
W   —   2   —   3   3
```

- **Response:** 

### F8. OPEN: We can also use the semi solid bid concept over the minor as well 1d - 3s

- **Deal:** 2026-12-27, practice seed 2, deal 33, N deals, nobody vulnerable (`practice 2`, then deal 33).
- **Feedback:**
  > We can also use the semi solid bid concept over the minor as well 1d - 3s
- **Hands:**
  - N: `QJ9..A8762.A8753` (13 TP, 11 HCP, 3=0=5=5)
  - E: `5.JT9864.JT94.94` (2 TP, 2 HCP, 1=6=4=2)
  - S: `AKT87642.Q2.K.T2` (13 TP, 12 HCP, 8=2=1=2)
  - W: `3.AK753.Q53.KQJ6` (16 TP, 15 HCP, 1=5=3=4)
- **Auction:**

```
N     E     S     W
1♦    P     1♠    2♥
P     P     4♠    P
P     P
```

- **Each call** (seat, call, what the system said about it):
  1. N 1♦: `1♦: minor opening | 12-14 TP, (♦ 3+), (♦ > ♣ or (♦ >= ♣, ♦ 4+)), (not bid 1♥, not bid 1♠)`
  2. E P: `P: too weak | 0-5 TP`
  3. S 1♠: `1♠: major 1-over-1 | 8-30 TP, (♠ 4+), (♠ > ♥ or (♠ >= ♥, ♠ 5+))`
  4. W 2♥: `2♥: overcall | 12-17 TP, (♥ 5+), (♥ >= ♣)`
  5. N P: `P: can't compete, messy: pass | 12-14 TP, (not bid 3♦, not bid 3♠)`
  6. E P: `P: too weak | 0-11 TP`
  7. S 4♠: `4♠: competitive game, major game | 9+ TP, (♠ 8+)`
  8. W P: `P: messy: pass (no bid is on offer here)`
  9. N P: `P: no development coded (no bid is on offer here)`
  10. E P: `P: unauthored pass (no bid is on offer here)`
- **Result:**

```
Contract: 4♠ by S, makes +3 (13 tricks): +510 for N-S, -14 IMPs vs par
Par: 7♠ by N/S, makes: +1510

Makes double dummy, by declarer:
    ♣   ♦   ♥   ♠  NT
N   2   1   —   7   1
S   2   1   —   7   1
E   —   —   1   —   —
W   —   —   1   —   —
```

- **Response:** 

### F9. OPEN: feedback

- **Deal:** 2026-12-27, practice seed 2, deal 37, N deals, nobody vulnerable (`practice 2`, then deal 37).
- **Feedback:**
  > feedback
  > The options for south's second bid here look a little crazy, 3NT only on exactly 12 HCP? I think the actual bid in this situation is fine, but I'd want 3NT to be a better option whehere's 13+ TP.
- **Hands:**
  - N: `T87.J.Q983.AKJ63` (12 TP, 11 HCP, 3=1=4=5)
  - E: `QJ4.9865.52.Q754` (5 TP, 5 HCP, 3=4=2=4)
  - S: `A96532.KQT2.J6.8` (11 TP, 10 HCP, 6=4=2=1)
  - W: `K.A743.AKT74.T92` (15 TP, 14 HCP, 1=4=5=3)
- **Auction:**

```
N     E     S     W
1♣    P     1♠    2♦
P     P     2♠    P
P     P
```

- **Each call** (seat, call, what the system said about it):
  1. N 1♣: `1♣: minor opening | 12-14 TP, (♣ 3+), (♣ > ♦ or ♦ 0-3), (not bid 1♥, not bid 1♠)`
  2. E P: `P: too weak | 0-5 TP`
  3. S 1♠: `1♠: major 1-over-1 | 8-12 TP, (♠ 4+), (♠ > ♥ or (♠ >= ♥, ♠ 5+))`
  4. W 2♦: `2♦: overcall | 12-17 TP, (♦ 5+), (♦ > ♥)`
  5. N P: `P: can't compete, messy: pass | 12-14 TP, (not bid 3♣, not bid 3♠)`
  6. E P: `P: too weak | 0-11 TP`
  7. S 2♠: `2♠: compete in our fit, messy: own suit | 9-11 TP, (♠ 6-7), (not bid 3♣)` **South bid P; the system's call was kept.**
  8. W P: `P: can't compete, messy: pass | 12-15 TP`
  9. N P: `P: to play | 12-15 TP`
  10. E P: `P: can't compete, messy: pass | 4+ TP, (not bid 3♦)`
- **Result:**

```
Contract: 2♠ by S, makes (8 tricks): +110 for N-S, 0 IMPs vs par
Par: 2♠ by N/S, makes: +110

Makes double dummy, by declarer:
    ♣   ♦   ♥   ♠  NT
N   —   —   —   2   1
S   —   —   —   2   —
E   —   —   1   —   —
W   —   —   1   —   —
```

- **Response:** 

### F10. OPEN:   N     E     S     W

- **Deal:** 2026-12-27, practice seed 2, deal 38, E deals, nobody vulnerable (`practice 2`, then deal 38).
- **Feedback:**
  >   N     E     S     W
  >         1♥    X     2♥
  >   P     P     X
- **Hands:**
  - N: `J864.732.J653.96` (2 TP, 2 HCP, 4=3=4=2)
  - E: `7.QJT54.82.AKJT4` (12 TP, 11 HCP, 1=5=2=5)
  - S: `AT952.AK.AQ7.Q73` (19 TP, 19 HCP, 5=2=3=3)
  - W: `KQ3.986.KT94.852` (8 TP, 8 HCP, 3=3=4=3)
- **Auction:**

```
N     E     S     W
      1♥    X     2♥
P     P     X     P
2♠    3♥    3♠    P
P     P
```

- **Each call** (seat, call, what the system said about it):
  1. E 1♥: `1♥: major opening | 12-14 TP, (♥ 5+), (♥ > ♠)`
  2. S X: `X: strong double, takeout double | 18+ TP` **South bid 1♠; the system's call was kept.**
  3. W 2♥: `2♥: competitive raise | 8-9 TP, (♥ 3+)`
  4. N P: `P: too weak | 0-3 TP`
  5. E P: `P: to play | 12-17 TP`
  6. S X: `X: strong double, takeout double | 18+ TP` **South bid 2♠; the system's call was kept.**
  7. W P: `P: messy: pass (no bid is on offer here)`
  8. N 2♠: `2♠: takeout: cheapest suit | 0-6 TP, (♠ >= ♦, ♠ >= ♣)`
  9. E 3♥: `3♥: compete in our fit, messy: own suit | 12-14 TP, (♥ any)`
  10. S 3♠: `3♠: strong double: major, compete in our fit | 18-23 TP, (♠ 4+)` **South bid 4♠; the system's call was kept.**
  11. W P: `P: messy: pass (no bid is on offer here)`
  12. N P: `P: to play | 0-5 TP`
  13. E P: `P: messy: pass (no bid is on offer here)`
- **Result:**

```
Contract: 3♠ by N, down 1 (8 tricks): -50 for N-S, -4 IMPs vs par
Par: 2NTx by E/W, down 1 or 3♥x by E/W, down 1 or 3♣x by E/W, down 1: +100

Makes double dummy, by declarer:
    ♣   ♦   ♥   ♠  NT
N   —   1   —   2   —
S   —   1   —   2   —
E   2   —   2   —   1
W   2   —   2   —   1
```

- **Response:** 

### F11. OPEN: I'm not exactly sure how this hand should bid. But, I think that W should bid 3d

- **Deal:** 2026-12-27, practice seed 2, deal 46, E deals, nobody vulnerable (`practice 2`, then deal 46).
- **Feedback:**
  > I'm not exactly sure how this hand should bid. But, I think that W should bid 3d to show 5-5 18+ GF.
- **Hands:**
  - N: `AQT5.52.76.QJ752` (9 TP, 9 HCP, 4=2=2=5)
  - E: `J962.T6.KT952.K6` (7 TP, 7 HCP, 4=2=5=2)
  - S: `K843.J84.3.A9843` (9 TP, 8 HCP, 4=3=1=5)
  - W: `7.AKQ973.AQJ84.T` (19 TP, 16 HCP, 1=6=5=1)
- **Auction:**

```
N     E     S     W
      P     P     1♥
P     1♠    P     2NT
P     3NT   P     P
P
```

- **Each call** (seat, call, what the system said about it):
  1. E P: `P: too weak | 6-7 TP, (not bid 2♦, not bid 2♥, not bid 2♠)`
  2. S P: `P: too weak | 8-11 TP, (not bid 2♦, not bid 2♥, not bid 2♠, not bid 3♣, not bid 3♦, not bid 3♥, not bid 3♠)`
  3. W 1♥: `1♥: major opening | 18-19 TP, (♥ 5+), (♥ > ♠)`
  4. N P: `P: too weak | 8-10 TP, (not bid 1♠, not bid 2♠)`
  5. E 1♠: `1♠: major 1-over-1 | 6-9 TP, (♠ 4+), (not bid 2♦, not bid 2♥)`
  6. S P: `P: too weak | 0+ TP`
  7. W 2NT: `2NT: 1m-1y: 2NT | 18+ TP`
  8. N P: `P: artificial overcalls: TODO | 0+ TP`
  9. E 3NT: `3NT: notrump game | 6+ TP, (♠ stopper), (not bid 3♣)`
  10. S P: `P: no competing at 3NT or higher yet (no bid is on offer here)`
  11. W P: `P: to play | 18+ TP, (not bid 4♥, not bid 4♠)`
  12. N P: `P: no competing at 3NT or higher yet (no bid is on offer here)`
- **Result:**

```
Contract: 3NT by W, down 4 (5 tricks): +200 for N-S, +11 IMPs vs par
Par: 5♠x by N/S, down 2: -300

Makes double dummy, by declarer:
    ♣   ♦   ♥   ♠  NT
N   3   —   —   3   —
S   3   —   —   3   —
E   —   5   5   —   —
W   —   5   5   —   —
```

- **Response:** 

### F12. OPEN: Bring this up as a case of "competititve development." It's a shame that 28 stre

- **Deal:** 2026-12-27, practice seed 6095670336842614695, deal 13, N deals, nobody vulnerable (`practice 6095670336842614695`, then deal 13).
- **Feedback:**
  > Bring this up as a case of "competititve development." It's a shame that 28 strength hands were not able to find each other, more on the case of W. Probabbly the thing to do here is jump, or redouble. I'll check my notes.
- **Hands:**
  - N: `T.9753.T642.QT87` (2 TP, 2 HCP, 1=4=4=4)
  - E: `Q97.Q4.Q53.AK632` (14 TP, 13 HCP, 3=2=3=5)
  - S: `AK85.KT62.J987.4` (11 TP, 11 HCP, 4=4=4=1)
  - W: `J6432.AJ8.AK.J95` (14 TP, 14 HCP, 5=3=2=3)
- **Auction:**

```
N     E     S     W
P     1♣    X     1♠
P     P     P
```

- **Each call** (seat, call, what the system said about it):
  1. N P: `P: too weak | 0-5 TP`
  2. E 1♣: `1♣: minor opening | 12-14 TP, (♣ 3+), (♣ > ♦ or ♦ 0-3), (not bid 1♥, not bid 1♠)`
  3. S X: `X: strong double, takeout double | 11-14 TP, (♠ 3+, ♥ 3+, ♦ 3+), (not bid 1♦, not bid 1♥, not bid 1♠)`
  4. W 1♠: `1♠: competitive new suit | 12-23 TP, (♠ 5+), (♠ >= ♥, ♠ >= ♦), (not bid 4♥, not bid 4♠)`
  5. N P: `P: too weak | 0-9 TP`
  6. E P: `P: to play | 12-15 TP`
  7. S P: `P: too weak | 9-13 TP`
- **Result:**

```
Contract: 1♠ by W, makes +3 (10 tricks): -170 for N-S, +6 IMPs vs par
Par: 3NT by E, makes +1: -430

Makes double dummy, by declarer:
    ♣   ♦   ♥   ♠  NT
N   —   —   —   —   —
S   —   —   —   —   —
E   3   —   1   4   4
W   3   —   1   4   3
```

- **Response:** 

### F13. OPEN: we should go to 4s here. Solve is game reach back in tbis situation

- **Deal:** 2026-12-27, practice seed 6095670336842614695, deal 53, N deals, nobody vulnerable (`practice 6095670336842614695`, then deal 53).
- **Feedback:**
  > we should go to 4s here. Solve is game reach back in tbis situation
- **Hands:**
  - N: `K92.KQ.J74.KQ963` (14 TP, 14 HCP, 3=2=3=5)
  - E: `AJ3.JT5.AQ532.84` (12 TP, 12 HCP, 3=3=5=2)
  - S: `QT84.A976.K96.A2` (13 TP, 13 HCP, 4=4=3=2)
  - W: `765.8432.T8.JT75` (1 TP, 1 HCP, 3=4=2=4)
- **Auction:**

```
N     E     S     W
1♣    1♦    X     P
1♠    P     P     P
```

- **Each call** (seat, call, what the system said about it):
  1. N 1♣: `1♣: minor opening | 12-14 TP, (♣ 3+), (♣ > ♦ or ♦ 0-3), (not bid 1♥, not bid 1♠)`
  2. E 1♦: `1♦: overcall | 11-17 TP, (♦ 5+), (♦ > ♠, ♦ > ♥)`
  3. S X: `X: negative double | 13+ TP, (♥ 3+, ♠ 3+), (not bid 1♥, not bid 1♠, not bid 3NT, not bid 4♥, not bid 4♠)`
  4. W P: `P: can't compete, messy: pass | 0-4 TP`
  5. N 1♠: `1♠: negative: cheapest suit | 14 TP, (♠ >= ♥, ♦ 0-3 or ♠ 4+, not (♦ 5+ or ) or ), (not bid 2♣)`
  6. E P: `P: can't compete, messy: pass | 11+ TP, (not bid 2♦, not bid 3♦)`
  7. S P: `P: no development coded (no bid is on offer here)` **South bid 4♠; the system's call was kept.**
  8. W P: `P: can't compete, messy: pass | 0-15 TP`
- **Result:**

```
Contract: 1♠ by N, makes +4 (11 tricks): +200 for N-S, -6 IMPs vs par
Par: 3NT by N/S, makes +2: +460

Makes double dummy, by declarer:
    ♣   ♦   ♥   ♠  NT
N   4   3   5   5   5
S   4   3   5   5   5
E   —   —   —   —   —
W   —   —   —   —   —
```

- **Response:** 

### F14. ADDRESSED: The supportive bid here shouldn't be 0-10, it should be something like 8-14 with

- **Deal:** 2026-12-27, practice seed 6095670336842614695, deal 68, W deals, nobody vulnerable (`practice 6095670336842614695`, then deal 68).
- **Feedback:**
  > The supportive bid here shouldn't be 0-10, it should be something like 8-14 with
- **Hands:**
  - N: `AT32.K85.J7.KJ82` (12 TP, 12 HCP, 4=3=2=4)
  - E: `Q987.973.K62.AT6` (9 TP, 9 HCP, 4=3=3=3)
  - S: `.AQ2.AT9843.9543` (12 TP, 10 HCP, 0=3=6=4)
  - W: `KJ654.JT64.Q5.Q7` (9 TP, 9 HCP, 5=4=2=2)
- **Auction:**

```
N     E     S     W
                  2♠
P     3♠    X     P
3NT   P     P     P
```

- **Each call** (seat, call, what the system said about it):
  1. W 2♠: `2♠: weak five-four | 8-11 TP, (♠ 5, ♥ 4+), (not bid 2♦, not bid 2♥, not bid 3♥)`
  2. N P: `P: too weak | 12-17 TP, (not bid X, not bid 3♣, not bid 3♦, not bid 3♥)`
  3. E 3♠: `3♠: weak two: pre-emptive raise | 0-10 TP, (♠ 3+)`
  4. S X: `X: strong double, takeout double | 12-17 TP, (♥ 3+, ♦ 3+, ♣ 3+)` **South bid P; the system's call was kept.**
  5. W P: `P: messy: pass (no bid is on offer here)`
  6. N 3NT: `3NT: notrump game | 12-14 TP, (♠ stopper), (not bid 4♥, not bid P)`
  7. E P: `P: messy: pass (no bid is on offer here)`
  8. S P: `P: to play | 12-17 TP, (not bid 4♥)`
  9. W P: `P: messy: pass (no bid is on offer here)`
- **Result:**

```
Contract: 3NT by N, down 2 (7 tricks): -100 for N-S, -6 IMPs vs par
Par: 3♦ by N/S, makes +1 or 3♣ by N/S, makes +1: +130

Makes double dummy, by declarer:
    ♣   ♦   ♥   ♠  NT
N   4   4   1   —   1
S   4   4   1   —   1
E   —   —   —   1   —
W   —   —   —   1   —
```

- **Response:**
  2026-12-29: 2M-3M is now `weak two: raise`, 8-14 TP with 3+ (was the 0-10 barrage), in and out of competition; 0-7 with a fit passes. In competition the raise comes before the penalty double. Here E (9 TP, three spades) still raises to 3♠. 

### F15. OPEN: This is a superlative hand. Maybe we should do slam interest based on loser coun

- **Deal:** 2026-12-29, practice seed 4, deal 1, N deals, nobody vulnerable (`practice 4`, then deal 1).
- **Feedback:**
  > This is a superlative hand. Maybe we should do slam interest based on loser count instead of proving 28+
- **Hands:**
  - N: `A.QJT8643.J8.Q63` (10 TP, 10 HCP, 1=7=2=3)
  - E: `Q95.K.AQ97654.52` (11 TP, 11 HCP, 3=1=7=2)
  - S: `KT832.A95..AKT74` (16 TP, 14 HCP, 5=3=0=5)
  - W: `J764.72.KT32.J98` (5 TP, 5 HCP, 4=2=4=3)
- **Auction:**

```
N     E     S     W
3♥    P     4♥    P
P     P
```

- **Each call** (seat, call, what the system said about it):
  1. N 3♥: `3♥: three-level pre-empt | 8-11 TP, (♥ 7+)`
  2. E P: `P: too weak | 11-14 TP, (not bid 3♠)`
  3. S 4♥: `4♥: pre-empt: major game | 16-19 TP, (♥ 1+)` **South bid 4♣; the system's call was kept.**
  4. W P: `P: no competing at 3NT or higher yet (no bid is on offer here)`
  5. N P: `P: no development coded (no bid is on offer here)`
  6. E P: `P: unauthored pass (no bid is on offer here)`
- **Result:**

```
Contract: 4♥ by N, makes +3 (13 tricks): +510 for N-S, -14 IMPs vs par
Par: 7♥ by N/S, makes: +1510

Makes double dummy, by declarer:
    ♣   ♦   ♥   ♠  NT
N   7   —   7   3   —
S   7   —   7   3   —
E   —   1   —   —   —
W   —   1   —   —   —
```

- **Response:** 

### F16. OPEN: Should decline at cheapest available suit

- **Deal:** 2026-12-29, practice seed 4, deal 9, N deals, nobody vulnerable (`practice 4`, then deal 9).
- **Feedback:**
  > Should decline at cheapest available suit
- **Hands:**
  - N: `764.AQ63.K9542.T` (10 TP, 9 HCP, 3=4=5=1)
  - E: `J9.KJ872.AQ86.Q6` (14 TP, 13 HCP, 2=5=4=2)
  - S: `AKQT3.54.T3.K542` (13 TP, 12 HCP, 5=2=2=4)
  - W: `852.T9.J7.AJ9873` (6 TP, 6 HCP, 3=2=2=6)
- **Auction:**

```
N     E     S     W
P     1♥    1♠    P
2♥    P     3♠    P
P     P
```

- **Each call** (seat, call, what the system said about it):
  1. N P: `P: too weak | 8-11 TP, (not bid 2♦, not bid 2♥, not bid 2♠, not bid 3♣, not bid 3♦, not bid 3♥, not bid 3♠)`
  2. E 1♥: `1♥: major opening | 12-14 TP, (♥ 5+), (♥ > ♠)`
  3. S 1♠: `1♠: overcall | 11-14 TP, (♠ 5+), (♠ >= ♦, ♠ >= ♣)`
  4. W P: `P: can't compete | 5-6 TP, (not bid 2♥, not bid 3♥)`
  5. N 2♥: `2♥: cue raise | 9+ TP, (♠ 3+)`
  6. E P: `P: messy: pass (no bid is on offer here)`
  7. S 3♠: `3♠: cue raise: decline | 8-14 TP` **South bid 2♠; the system's call was kept.**
  8. W P: `P: messy: pass (no bid is on offer here)`
  9. N P: `P: no development coded (no bid is on offer here)`
  10. E P: `P: unauthored pass (no bid is on offer here)`
- **Result:**

```
Contract: 3♠ by S, down 2 (7 tricks): -100 for N-S, -5 IMPs vs par
Par: 3♥x by E/W, down 1 or 3♣x by E/W, down 1: +100

Makes double dummy, by declarer:
    ♣   ♦   ♥   ♠  NT
N   —   —   —   2   1
S   —   —   —   1   —
E   2   1   2   —   —
W   2   1   2   —   —
```

- **Response:** 

### F17. OPEN: We'd like to get cue bidding and showing slam interest here. Separately, we'd pr

- **Deal:** 2026-12-29, practice seed 4, deal 11, S deals, nobody vulnerable (`practice 4`, then deal 11).
- **Feedback:**
  > We'd like to get cue bidding and showing slam interest here. Separately, we'd prefer not to bid 5H here. This is hand worth studying. I kind of suspect the correct line is 1S - 2H - 3H - 4C - 4H - 4NT - 5H - 6H. Basically, get enough points ine opinoin f N such that it wants to cue bid. Void and loser count probably suffice, you could imagine the side fit also being very valauble.
- **Hands:**
  - N: `874.KQJ96.AQ972.` (14 TP, 12 HCP, 3=5=5=0)
  - E: `J5.4.J854.AQT982` (9 TP, 8 HCP, 2=1=4=6)
  - S: `AKQ632.A83.T6.J5` (15 TP, 14 HCP, 6=3=2=2)
  - W: `T9.T752.K3.K7643` (6 TP, 6 HCP, 2=4=2=5)
- **Auction:**

```
N     E     S     W
            1♠    P
2♥    P     3♥    P
4♠    P     5♥    P
P     P
```

- **Each call** (seat, call, what the system said about it):
  1. S 1♠: `1♠: major opening | 15-17 TP, (♠ 5+), (♠ >= ♥), (not bid 1NT)`
  2. W P: `P: too weak | 0-10 TP`
  3. N 2♥: `2♥: 2-over-1 | 13-30 TP, (♥ 5+), (♥ >= ♦, ♥ >= ♣), (not bid 2NT)`
  4. E P: `P: too weak | 0-17 TP`
  5. S 3♥: `3♥: 2/1: raise a major | 12+ TP, (♥ 3+)`
  6. W P: `P: too weak | 0+ TP`
  7. N 4♠: `4♠: cue bid, major game, major game: 5-2 | 13-15 TP, (♠ 2+), (not bid 4♥)`
  8. E P: `P: no competing at 3NT or higher yet (no bid is on offer here)`
  9. S 5♥: `5♥: cue bids: back to the major | 15+ TP, (not bid 4NT)` **South bid P; the system's call was kept.**
  10. W P: `P: no competing at 3NT or higher yet (no bid is on offer here)`
  11. N P: `P: no development coded | 13+ TP`
  12. E P: `P: unauthored pass (no bid is on offer here)`
- **Result:**

```
Contract: 5♥ by N, makes +2 (13 tricks): +510 for N-S, -14 IMPs vs par
Par: 7♠ by N/S, makes or 7♥ by N/S, makes: +1510

Makes double dummy, by declarer:
    ♣   ♦   ♥   ♠  NT
N   —   5   7   7   1
S   —   5   7   7   1
E   2   —   —   —   —
W   2   —   —   —   —
```

- **Response:** 

### F18. OPEN: This is a hand that requires some more competitive development

- **Deal:** 2026-12-29, practice seed 4, deal 15, S deals, nobody vulnerable (`practice 4`, then deal 15).
- **Feedback:**
  > This is a hand that requires some more competitive development
- **Hands:**
  - N: `AT84.K9762.Q5.A6` (14 TP, 13 HCP, 4=5=2=2)
  - E: `9632.85.9642.952` (0 TP, 0 HCP, 4=2=4=3)
  - S: `Q5.AJ3.KT73.QT74` (12 TP, 12 HCP, 2=3=4=4)
  - W: `KJ7.QT4.AJ8.KJ83` (15 TP, 15 HCP, 3=3=3=4)
- **Auction:**

```
N     E     S     W
            1♦    X
1♥    P     P     P
```

- **Each call** (seat, call, what the system said about it):
  1. S 1♦: `1♦: minor opening | 12-14 TP, (♦ 3+), (♦ > ♣ or (♦ >= ♣, ♦ 4+)), (not bid 1♥, not bid 1♠)`
  2. W X: `X: strong double, takeout double | 15-17 TP, (♠ 3+, ♥ 3+, ♣ 3+), (not bid 1♥, not bid 1♠, not bid 1NT, not bid 2♣)`
  3. N 1♥: `1♥: competitive new suit | 12+ TP, (♥ 5+), (♥ > ♠, ♥ >= ♣), (not bid 4♥, not bid 4♠)`
  4. E P: `P: too weak | 0-6 TP`
  5. S P: `P: to play | 12-15 TP`
  6. W P: `P: too weak | 12-17 TP, (not bid X)`
- **Result:**

```
Contract: 1♥ by N, makes +3 (10 tricks): +170 for N-S, -6 IMPs vs par
Par: 4♥ by N/S, makes: +420

Makes double dummy, by declarer:
    ♣   ♦   ♥   ♠  NT
N   2   2   4   3   3
S   3   3   4   3   3
E   —   —   —   —   —
W   —   —   —   —   —
```

- **Response:** 

### F19. OPEN: This is solved by having minor stoppers for opp contracts. Clearly NT is better 

- **Deal:** 2026-12-29, practice seed 4, deal 22, E deals, nobody vulnerable (`practice 4`, then deal 22).
- **Feedback:**
  > This is solved by having minor stoppers for opp contracts. Clearly NT is better here for N
- **Hands:**
  - N: `Q43.9654.KQ2.JT8` (8 TP, 8 HCP, 3=4=3=3)
  - E: `AJ72.Q73.AT54.K9` (14 TP, 14 HCP, 4=3=4=2)
  - S: `K965.KT82.8.AQ72` (12 TP, 12 HCP, 4=4=1=4)
  - W: `T8.AJ.J9763.6543` (6 TP, 6 HCP, 2=2=5=4)
- **Auction:**

```
N     E     S     W
      1♦    X     2♦
X     P     4♣    P
P     P
```

- **Each call** (seat, call, what the system said about it):
  1. E 1♦: `1♦: minor opening | 12-14 TP, (♦ 3+), (♦ > ♣ or (♦ >= ♣, ♦ 4+)), (not bid 1♥, not bid 1♠)`
  2. S X: `X: strong double, takeout double | 11-14 TP, (♠ 3+, ♥ 3+, ♣ 3+), (not bid 1♥, not bid 1♠, not bid 2♣)`
  3. W 2♦: `2♦: competitive raise | 6-9 TP, (♦ 5+)`
  4. N X: `X: strong double, takeout double | 7-8 TP, (♠ 3+, ♥ 3+, ♣ 3+), (not bid 2♥, not bid 2♠)`
  5. E P: `P: messy: pass (no bid is on offer here)`
  6. S 4♣: `4♣: takeout: jump | 12-14 TP` **South bid 2♠; the system's call was kept.**
  7. W P: `P: messy: pass (no bid is on offer here)`
  8. N P: `P: to play | 7-17 TP`
  9. E P: `P: messy: pass (no bid is on offer here)`
- **Result:**

```
Contract: 4♣ by S, down 3 (7 tricks): -150 for N-S, -2 IMPs vs par
Par: 3♥x by N/S, down 1: -100

Makes double dummy, by declarer:
    ♣   ♦   ♥   ♠  NT
N   1   —   2   —   —
S   1   —   2   —   —
E   —   3   —   —   1
W   —   3   —   —   1
```

- **Response:** 

### F20. OPEN: This is a silly bid. We should clean up our double response ranges.

- **Deal:** 2026-12-29, practice seed 4, deal 22, E deals, nobody vulnerable (`practice 4`, then deal 22).
- **Feedback:**
  > This is a silly bid. We should clean up our double response ranges.
- **Hands:**
  - N: `Q43.9654.KQ2.JT8` (8 TP, 8 HCP, 3=4=3=3)
  - E: `AJ72.Q73.AT54.K9` (14 TP, 14 HCP, 4=3=4=2)
  - S: `K965.KT82.8.AQ72` (12 TP, 12 HCP, 4=4=1=4)
  - W: `T8.AJ.J9763.6543` (6 TP, 6 HCP, 2=2=5=4)
- **Auction:**

```
N     E     S     W
      1♦    X     2♦
X     P     4♣    P
P     P
```

- **Each call** (seat, call, what the system said about it):
  1. E 1♦: `1♦: minor opening | 12-14 TP, (♦ 3+), (♦ > ♣ or (♦ >= ♣, ♦ 4+)), (not bid 1♥, not bid 1♠)`
  2. S X: `X: strong double, takeout double | 11-14 TP, (♠ 3+, ♥ 3+, ♣ 3+), (not bid 1♥, not bid 1♠, not bid 2♣)`
  3. W 2♦: `2♦: competitive raise | 6-9 TP, (♦ 5+)`
  4. N X: `X: strong double, takeout double | 7-8 TP, (♠ 3+, ♥ 3+, ♣ 3+), (not bid 2♥, not bid 2♠)`
  5. E P: `P: can't compete, messy: pass | 12-17 TP`
  6. S 4♣: `4♣: takeout: jump | 12-14 TP` **South bid 2♠; the system's call was kept.**
  7. W P: `P: messy: pass (no bid is on offer here)`
  8. N P: `P: to play | 7-12 TP`
  9. E P: `P: messy: pass (no bid is on offer here)`
- **Result:**

```
Contract: 4♣ by S, down 3 (7 tricks): -150 for N-S, -2 IMPs vs par
Par: 3♥x by N/S, down 1: -100

Makes double dummy, by declarer:
    ♣   ♦   ♥   ♠  NT
N   1   —   2   —   —
S   1   —   2   —   —
E   —   3   —   —   1
W   —   3   —   —   1
```

- **Response:** 

### F21. OPEN: Where are North’s bidding options coming from?. I thought we’d work back from ge

- **Deal:** 2026-12-29, practice seed 4, deal 28, W deals, nobody vulnerable (`practice 4`, then deal 28).
- **Feedback:**
  > Where are North’s bidding options coming from?. I thought we’d work back from generic game, where 5d for N should beat out unproven 3NT. And, I thought we couldn’t bid the 3NT without stopper in opp bid suit, 3H here. Here N knows the 24+ with a 9 card fit so the 5m d game should be on.
- **Hands:**
  - N: `.J72.AQ6532.AQT8` (15 TP, 13 HCP, 0=3=6=4)
  - E: `J87.KQ54.T.J7654` (7 TP, 7 HCP, 3=4=1=5)
  - S: `KT43.A.KJ974.K92` (14 TP, 14 HCP, 4=1=5=3)
  - W: `AQ9652.T9863.8.3` (7 TP, 6 HCP, 6=5=1=1)
- **Auction:**

```
N     E     S     W
                  2♦
P     2♥    3♦    P
3NT   P     P     P
```

- **Each call** (seat, call, what the system said about it):
  1. W 2♦: `2♦: multi 2♦ | 6-7 TP, (♥ 6+ or ♠ 6+)`
  2. N P: `P: artificial overcalls: TODO | 0+ TP`
  3. E 2♥: `2♥: multi pass or correct | 0-14 TP`
  4. S 3♦: `3♦: overcall | 10-17 TP, (♦ 5+), (♦ > ♠, ♦ >= ♣)`
  5. W P: `P: messy: pass (no bid is on offer here)`
  6. N 3NT: `3NT: notrump game | 14-15 TP, (not bid 3♠, not bid 4♠)`
  7. E P: `P: messy: pass (no bid is on offer here)`
  8. S P: `P: no development coded (no bid is on offer here)`
  9. W P: `P: unauthored pass (no bid is on offer here)`
- **Result:**

```
Contract: 3NT by N, makes +2 (11 tricks): +460 for N-S, -12 IMPs vs par
Par: 7♥x by W, down 5: +1100

Makes double dummy, by declarer:
    ♣   ♦   ♥   ♠  NT
N   3   7   —   —   5
S   4   7   —   —   5
E   —   —   1   1   —
W   —   —   2   1   —
```

- **Response:** 

### F22. OPEN: We might need to do a bit of a doubling rework. This 4H is clearly not a good id

- **Deal:** 2026-12-29, practice seed 4, deal 82, E deals, nobody vulnerable (`practice 4`, then deal 82).
- **Feedback:**
  > We might need to do a bit of a doubling rework. This 4H is clearly not a good idea going for the strong here.
- **Hands:**
  - N: `K942.KQ92.T54.T8` (8 TP, 8 HCP, 4=4=3=2)
  - E: `Q3.A8.QJ9863.542` (9 TP, 9 HCP, 2=2=6=3)
  - S: `AT876.543.7.J973` (6 TP, 5 HCP, 5=3=1=4)
  - W: `J5.JT76.AK2.AKQ6` (19 TP, 18 HCP, 2=4=3=4)
- **Auction:**

```
N     E     S     W
      P     2♠    X
3♠    P     P     X
P     4♦    P     4♥
P     P     P
```

- **Each call** (seat, call, what the system said about it):
  1. E P: `P: too weak | 8-11 TP, (not bid 2♦, not bid 2♥, not bid 2♠, not bid 3♣, not bid 3♦, not bid 3♥, not bid 3♠)`
  2. S 2♠: `2♠: weak five-four | 6-7 TP, ((♠ 5, ♣ 4+) or (♠ 5, ♦ 4+))`
  3. W X: `X: strong double, takeout double | 18+ TP`
  4. N 3♠: `3♠: weak two: raise | 8-14 TP, (♠ 3+)`
  5. E P: `P: too weak | 8+ TP, (not bid X)`
  6. S P: `P: no development coded (no bid is on offer here)`
  7. W X: `X: strong double, takeout double | 18+ TP`
  8. N P: `P: messy: pass (no bid is on offer here)`
  9. E 4♦: `4♦: takeout: cheapest suit | 5-9 TP, (not bid 4♣, not bid 4♥, not bid P)`
  10. S P: `P: messy: pass (no bid is on offer here)`
  11. W 4♥: `4♥: strong double: major game, strong double: major, major game, major game: 5-2 | 18-33 TP, (♥ 4+)`
  12. N P: `P: messy: pass (no bid is on offer here)`
  13. E P: `P: no development coded (no bid is on offer here)`
  14. S P: `P: unauthored pass (no bid is on offer here)`
- **Result:**

```
Contract: 4♥ by W, down 4 (6 tricks): +200 for N-S, +7 IMPs vs par
Par: 4♠x by N/S, down 1: -100

Makes double dummy, by declarer:
    ♣   ♦   ♥   ♠  NT
N   —   —   —   3   —
S   —   —   —   3   —
E   3   4   —   —   2
W   3   4   —   —   2
```

- **Response:** 
