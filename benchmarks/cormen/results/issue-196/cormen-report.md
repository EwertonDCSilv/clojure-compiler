# Cormen native IR A/B

- Control: `--ir-opt none --opt-level none`
- Candidate: `--ir-opt none --ir-experiment none --opt-level none`
- Repetitions: 7 paired and alternating
- Scale: 25
- Cases: 30
- Gate: **NOT PROMOTED**

| Scope | Wall candidate/control | Wall MAD | Wall 95% CI | CPU candidate/control | CPU MAD | CPU 95% CI |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Aggregate | 0.9794 | 0.0280 | 0.9678–1.0304 | 0.9793 | 0.0295 | 0.9675–1.0310 |
| 01-foundations-and-divide-conquer | 1.0000 | 0.0179 | 0.9741–1.0179 | 0.9912 | 0.0088 | 0.9911–1.0179 |
| 02-sorting-and-order-statistics | 1.0278 | 0.0428 | 0.9760–1.0705 | 1.0240 | 0.0432 | 0.9798–1.0672 |
| 03-data-structures | 1.0342 | 0.0276 | 0.9138–1.0617 | 1.0345 | 0.0214 | 0.9012–1.0559 |
| 04-dynamic-programming-and-greedy | 0.9920 | 0.0249 | 0.9596–1.0092 | 0.9920 | 0.0250 | 0.9610–1.0108 |
| 05-graph-algorithms | 0.9525 | 0.0401 | 0.9205–1.0957 | 0.9491 | 0.0400 | 0.9171–1.0938 |
| 06-number-theory-and-string-matching | 0.9581 | 0.0404 | 0.9272–1.0436 | 0.9595 | 0.0405 | 0.9285–1.0488 |

## Cases

| Benchmark | Wall candidate/control | Wall 95% CI | CPU candidate/control | CPU 95% CI | RSS control KiB | RSS candidate KiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `01-foundations-and-divide-conquer/01-binary-exponentiation.clj` | 1.0000 | 0.7500–1.3333 | 1.0000 | 1.0000–1.3333 | 1712 | 1696 |
| `01-foundations-and-divide-conquer/02-horner-polynomial.clj` | 1.0000 | 1.0000–1.0000 | 1.0000 | 1.0000–1.0000 | 1824 | 1704 |
| `01-foundations-and-divide-conquer/03-prefix-range-sums.clj` | 1.0000 | 0.8000–1.2500 | 1.0000 | 1.0000–1.2500 | 12316 | 12324 |
| `01-foundations-and-divide-conquer/04-iterative-binary-search.clj` | 1.0000 | 1.0000–1.0000 | 1.0000 | 1.0000–1.0000 | 1840 | 1820 |
| `01-foundations-and-divide-conquer/05-maximum-subarray-divide.clj` | 1.0000 | 0.9785–1.0111 | 0.9891 | 0.9890–1.0000 | 5660 | 5668 |
| `02-sorting-and-order-statistics/01-insertion-sort.clj` | 1.0426 | 0.9318–1.0732 | 1.0426 | 0.9535–1.0488 | 18988 | 18988 |
| `02-sorting-and-order-statistics/02-selection-sort.clj` | 0.9630 | 0.9615–1.0000 | 0.9615 | 0.9286–0.9630 | 18984 | 18984 |
| `02-sorting-and-order-statistics/03-counting-sort.clj` | 1.0000 | 0.9333–1.1538 | 1.0000 | 0.9286–1.0769 | 15136 | 15144 |
| `02-sorting-and-order-statistics/04-merge-sort.clj` | 1.0423 | 0.9241–1.1728 | 1.0429 | 0.9359–1.1605 | 16684 | 16676 |
| `02-sorting-and-order-statistics/05-quickselect.clj` | 0.9884 | 0.9767–1.0119 | 1.0000 | 0.9767–1.0119 | 5036 | 5024 |
| `03-data-structures/01-build-max-heap.clj` | 0.9565 | 0.9130–1.0000 | 0.9545 | 0.9091–1.0000 | 18984 | 18980 |
| `03-data-structures/02-disjoint-set-union.clj` | 1.0000 | 0.9800–1.0408 | 1.0000 | 0.9796–1.0208 | 13992 | 14000 |
| `03-data-structures/03-chained-hash-table.clj` | 0.9744 | 0.9512–1.0250 | 0.9487 | 0.9286–1.0256 | 13472 | 13472 |
| `03-data-structures/04-circular-queue.clj` | 1.0000 | 1.0000–1.0769 | 1.0000 | 0.9286–1.0833 | 13728 | 13732 |
| `03-data-structures/05-binary-search-tree.clj` | 1.0703 | 0.8529–1.0874 | 1.0761 | 0.8522–1.0879 | 20128 | 20136 |
| `04-dynamic-programming-and-greedy/01-rod-cutting.clj` | 0.9595 | 0.9510–1.0149 | 0.9650 | 0.9510–1.0149 | 7972 | 7972 |
| `04-dynamic-programming-and-greedy/02-matrix-chain-order.clj` | 0.9604 | 0.8981–0.9802 | 0.9505 | 0.9065–0.9802 | 13348 | 13344 |
| `04-dynamic-programming-and-greedy/03-longest-common-subsequence.clj` | 1.0076 | 0.9381–1.0674 | 1.0076 | 0.9414–1.0676 | 15528 | 15520 |
| `04-dynamic-programming-and-greedy/04-zero-one-knapsack.clj` | 0.9912 | 0.9912–1.0000 | 0.9911 | 0.9823–0.9912 | 5920 | 5920 |
| `04-dynamic-programming-and-greedy/05-activity-selection.clj` | 1.0000 | 1.0000–1.0000 | 1.0000 | 1.0000–1.3333 | 1836 | 1828 |
| `05-graph-algorithms/01-breadth-first-search.clj` | 0.9438 | 0.8571–1.0638 | 0.9326 | 0.8556–1.0753 | 20000 | 19996 |
| `05-graph-algorithms/02-depth-first-search.clj` | 1.0000 | 0.9333–1.1186 | 0.9811 | 0.9322–1.1207 | 20264 | 20260 |
| `05-graph-algorithms/03-topological-sort.clj` | 1.0594 | 0.8839–1.1760 | 1.0600 | 0.8750–1.1774 | 19492 | 19488 |
| `05-graph-algorithms/04-bellman-ford.clj` | 1.0000 | 1.0000–1.0345 | 1.0000 | 0.9688–1.0333 | 15524 | 15524 |
| `05-graph-algorithms/05-floyd-warshall.clj` | 1.0000 | 0.9149–1.0714 | 1.0000 | 0.9130–1.0732 | 15392 | 15404 |
| `06-number-theory-and-string-matching/01-extended-euclid.clj` | 1.0000 | 0.8831–1.1006 | 1.0000 | 0.8788–1.1011 | 20132 | 20136 |
| `06-number-theory-and-string-matching/02-sieve-of-eratosthenes.clj` | 0.9543 | 0.9315–1.0048 | 0.9542 | 0.9338–1.0049 | 22188 | 22172 |
| `06-number-theory-and-string-matching/03-naive-string-matching.clj` | 1.0000 | 0.9643–1.0000 | 1.0000 | 1.0000–1.0370 | 1828 | 1832 |
| `06-number-theory-and-string-matching/04-rabin-karp.clj` | 1.0000 | 1.0000–1.0588 | 1.0588 | 1.0000–1.0625 | 1828 | 1828 |
| `06-number-theory-and-string-matching/05-knuth-morris-pratt.clj` | 1.0000 | 0.9091–1.1000 | 1.0000 | 1.0000–1.0000 | 12324 | 12320 |
