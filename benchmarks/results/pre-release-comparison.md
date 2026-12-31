# Individual pre-release performance judgment

Candidate `68ba56e6` against the published `origin/master` reference measured with `12dc182`. Ten rounds, scale 25, per-case medians. Each metric is judged independently with the official tolerances. See [measurement provenance](native-jvm-metadata.json).

`IMPROVEMENT` means a gain beyond tolerance; `OK` means within tolerance; `REGRESSION` means a loss beyond tolerance. Wall/CPU times are in seconds, RSS in KiB, compilation in ms. The per-case tolerance is the greater of the relative and absolute bounds: 10% or 20 ms for wall/CPU, 5% or 512 KiB for RSS, and 10% or 100 ms for compilation.

## Cracking

| Program | Wall prod → candidate | CPU prod → candidate | RSS prod → candidate | Compile prod → candidate | Verdict |
|---|---:|---:|---:|---:|---|
| `01-arrays-and-strings/01-vector-sum.clj` | 0.000 → 0.000 (OK) | 0.000 → 0.000 (OK) | 2042.0 → 2046.0 (OK) | 164.0 → 168.5 (OK) | **APPROVED** |
| `01-arrays-and-strings/02-reverse-vector.clj` | 0.010 → 0.000 (OK) | 0.000 → 0.000 (OK) | 5116.0 → 5082.0 (OK) | 165.0 → 168.5 (OK) | **APPROVED** |
| `01-arrays-and-strings/03-rotate-left.clj` | 0.010 → 0.010 (OK) | 0.010 → 0.000 (OK) | 5096.0 → 5080.0 (OK) | 165.0 → 169.0 (OK) | **APPROVED** |
| `01-arrays-and-strings/04-compact-adjacent.clj` | 0.010 → 0.010 (OK) | 0.010 → 0.010 (OK) | 5116.0 → 5056.0 (OK) | 165.5 → 170.0 (OK) | **APPROVED** |
| `01-arrays-and-strings/05-matrix-diagonals.clj` | 0.010 → 0.000 (OK) | 0.005 → 0.000 (OK) | 2028.0 → 2014.0 (OK) | 165.5 → 167.5 (OK) | **APPROVED** |
| `01-arrays-and-strings/06-rolling-hash.clj` | 0.000 → 0.000 (OK) | 0.000 → 0.000 (OK) | 2028.0 → 2012.0 (OK) | 165.0 → 167.5 (OK) | **APPROVED** |
| `02-linked-lists/01-remove-value.clj` | 0.020 → 0.010 (OK) | 0.010 → 0.010 (OK) | 5112.0 → 5188.0 (OK) | 166.0 → 168.0 (OK) | **APPROVED** |
| `02-linked-lists/02-kth-from-end.clj` | 0.010 → 0.010 (OK) | 0.000 → 0.005 (OK) | 2044.0 → 1988.0 (OK) | 165.0 → 167.0 (OK) | **APPROVED** |
| `02-linked-lists/03-stable-partition.clj` | 0.030 → 0.020 (OK) | 0.030 → 0.020 (OK) | 5104.0 → 5224.0 (OK) | 166.0 → 172.0 (OK) | **APPROVED** |
| `02-linked-lists/04-reversed-digits.clj` | 0.060 → 0.040 (OK) | 0.060 → 0.035 (IMPROVEMENT) | 5116.0 → 5136.0 (OK) | 165.0 → 170.0 (OK) | **APPROVED** |
| `02-linked-lists/05-palindrome-list.clj` | 0.030 → 0.020 (OK) | 0.030 → 0.020 (OK) | 5218.0 → 5148.0 (OK) | 165.0 → 171.0 (OK) | **APPROVED** |
| `02-linked-lists/06-merge-sorted.clj` | 0.010 → 0.010 (OK) | 0.010 → 0.000 (OK) | 5116.0 → 5060.0 (OK) | 164.5 → 169.5 (OK) | **APPROVED** |
| `03-stacks-and-queues/01-stack-drain.clj` | 0.020 → 0.010 (OK) | 0.010 → 0.010 (OK) | 5234.0 → 5082.0 (OK) | 164.0 → 170.5 (OK) | **APPROVED** |
| `03-stacks-and-queues/02-min-stack.clj` | 0.020 → 0.010 (OK) | 0.020 → 0.010 (OK) | 5116.0 → 5072.0 (OK) | 165.5 → 169.0 (OK) | **APPROVED** |
| `03-stacks-and-queues/03-queue-two-stacks.clj` | 0.100 → 0.060 (IMPROVEMENT) | 0.090 → 0.060 (IMPROVEMENT) | 5174.0 → 5110.0 (OK) | 167.0 → 173.0 (OK) | **APPROVED** |
| `03-stacks-and-queues/04-balanced-tokens.clj` | 0.020 → 0.010 (OK) | 0.015 → 0.010 (OK) | 2040.0 → 1988.0 (OK) | 165.5 → 173.0 (OK) | **APPROVED** |
| `03-stacks-and-queues/05-monotonic-spans.clj` | 0.010 → 0.000 (OK) | 0.005 → 0.000 (OK) | 2044.0 → 2042.0 (OK) | 165.0 → 169.5 (OK) | **APPROVED** |
| `03-stacks-and-queues/06-round-robin.clj` | 0.140 → 0.120 (IMPROVEMENT) | 0.140 → 0.120 (IMPROVEMENT) | 5114.0 → 5090.0 (OK) | 166.0 → 169.0 (OK) | **APPROVED** |
| `04-trees-and-graphs/01-tree-height.clj` | 0.020 → 0.010 (OK) | 0.020 → 0.010 (OK) | 2036.0 → 1988.0 (OK) | 165.0 → 166.5 (OK) | **APPROVED** |
| `04-trees-and-graphs/02-bst-search.clj` | 0.010 → 0.010 (OK) | 0.010 → 0.010 (OK) | 2044.0 → 2010.0 (OK) | 165.5 → 169.0 (OK) | **APPROVED** |
| `04-trees-and-graphs/03-level-sums.clj` | 0.020 → 0.010 (OK) | 0.010 → 0.010 (OK) | 2044.0 → 2000.0 (OK) | 166.0 → 167.0 (OK) | **APPROVED** |
| `04-trees-and-graphs/04-balanced-tree.clj` | 0.020 → 0.010 (OK) | 0.020 → 0.010 (OK) | 2048.0 → 2010.0 (OK) | 165.5 → 167.5 (OK) | **APPROVED** |
| `04-trees-and-graphs/05-graph-reachability.clj` | 0.050 → 0.050 (OK) | 0.050 → 0.050 (OK) | 5120.0 → 5260.0 (OK) | 166.5 → 167.0 (OK) | **APPROVED** |
| `04-trees-and-graphs/06-connected-components.clj` | 0.060 → 0.055 (OK) | 0.060 → 0.050 (OK) | 5114.0 → 5122.0 (OK) | 167.0 → 168.0 (OK) | **APPROVED** |
| `05-bit-manipulation/01-popcount.clj` | 0.070 → 0.050 (IMPROVEMENT) | 0.070 → 0.050 (IMPROVEMENT) | 2040.0 → 2028.0 (OK) | 164.0 → 166.5 (OK) | **APPROVED** |
| `05-bit-manipulation/02-bit-parity.clj` | 0.150 → 0.100 (IMPROVEMENT) | 0.150 → 0.100 (IMPROVEMENT) | 2032.0 → 2012.0 (OK) | 164.5 → 165.0 (OK) | **APPROVED** |
| `05-bit-manipulation/03-hamming-distance.clj` | 0.060 → 0.050 (OK) | 0.060 → 0.050 (OK) | 2028.0 → 1988.0 (OK) | 165.0 → 164.5 (OK) | **APPROVED** |
| `05-bit-manipulation/04-reverse-low-bits.clj` | 0.030 → 0.020 (OK) | 0.030 → 0.020 (OK) | 2044.0 → 2116.0 (OK) | 164.0 → 165.5 (OK) | **APPROVED** |
| `05-bit-manipulation/05-power-of-two.clj` | 0.100 → 0.030 (IMPROVEMENT) | 0.100 → 0.030 (IMPROVEMENT) | 2040.0 → 1992.0 (OK) | 165.0 → 166.5 (OK) | **APPROVED** |
| `05-bit-manipulation/06-insert-bit-field.clj` | 0.020 → 0.010 (OK) | 0.020 → 0.010 (OK) | 2046.0 → 1996.0 (OK) | 166.0 → 166.0 (OK) | **APPROVED** |
| `06-math-and-logic/01-euclidean-gcd.clj` | 0.130 → 0.110 (IMPROVEMENT) | 0.130 → 0.110 (IMPROVEMENT) | 2044.0 → 2002.0 (OK) | 165.0 → 166.5 (OK) | **APPROVED** |
| `06-math-and-logic/02-least-common-multiple.clj` | 0.060 → 0.040 (OK) | 0.060 → 0.040 (OK) | 2038.0 → 1988.0 (OK) | 165.0 → 167.0 (OK) | **APPROVED** |
| `06-math-and-logic/03-prime-count.clj` | 0.030 → 0.020 (OK) | 0.030 → 0.020 (OK) | 2038.0 → 2016.0 (OK) | 165.0 → 168.5 (OK) | **APPROVED** |
| `06-math-and-logic/04-factorial-trailing-zeros.clj` | 0.040 → 0.020 (OK) | 0.040 → 0.020 (OK) | 2036.0 → 2014.0 (OK) | 164.0 → 165.5 (OK) | **APPROVED** |
| `06-math-and-logic/05-integer-square-root.clj` | 0.150 → 0.070 (IMPROVEMENT) | 0.150 → 0.070 (IMPROVEMENT) | 2042.0 → 2002.0 (OK) | 164.0 → 169.5 (OK) | **APPROVED** |
| `06-math-and-logic/06-modular-power.clj` | 0.070 → 0.040 (IMPROVEMENT) | 0.070 → 0.040 (IMPROVEMENT) | 2034.0 → 1992.0 (OK) | 165.5 → 169.5 (OK) | **APPROVED** |
| `07-object-oriented-design/01-point-record.clj` | 0.010 → 0.000 (OK) | 0.000 → 0.000 (OK) | 5228.0 → 5078.0 (OK) | 165.0 → 167.0 (OK) | **APPROVED** |
| `07-object-oriented-design/02-shape-protocol.clj` | 0.010 → 0.010 (OK) | 0.010 → 0.010 (OK) | 5114.0 → 5150.0 (OK) | 165.0 → 165.5 (OK) | **APPROVED** |
| `07-object-oriented-design/03-payroll-protocol.clj` | 0.010 → 0.010 (OK) | 0.010 → 0.010 (OK) | 2048.0 → 2004.0 (OK) | 165.5 → 166.0 (OK) | **APPROVED** |
| `07-object-oriented-design/04-card-records.clj` | 0.030 → 0.010 (OK) | 0.030 → 0.010 (OK) | 2040.0 → 2016.0 (OK) | 165.5 → 166.0 (OK) | **APPROVED** |
| `07-object-oriented-design/05-file-tree-protocol.clj` | 0.020 → 0.010 (OK) | 0.020 → 0.010 (OK) | 5120.0 → 5090.0 (OK) | 165.5 → 166.5 (OK) | **APPROVED** |
| `07-object-oriented-design/06-record-updates.clj` | 0.060 → 0.040 (OK) | 0.060 → 0.040 (OK) | 5096.0 → 5246.0 (OK) | 164.5 → 165.5 (OK) | **APPROVED** |
| `08-recursion-and-dp/01-fibonacci.clj` | 0.050 → 0.030 (IMPROVEMENT) | 0.050 → 0.030 (IMPROVEMENT) | 2044.0 → 1998.0 (OK) | 164.0 → 164.0 (OK) | **APPROVED** |
| `08-recursion-and-dp/02-staircase-ways.clj` | 0.020 → 0.010 (OK) | 0.020 → 0.010 (OK) | 2030.0 → 2008.0 (OK) | 164.0 → 164.5 (OK) | **APPROVED** |
| `08-recursion-and-dp/03-grid-paths.clj` | 0.050 → 0.040 (OK) | 0.040 → 0.040 (OK) | 5116.0 → 5060.0 (OK) | 166.0 → 166.5 (OK) | **APPROVED** |
| `08-recursion-and-dp/04-coin-change.clj` | 0.060 → 0.050 (OK) | 0.060 → 0.050 (OK) | 5116.0 → 5100.0 (OK) | 166.0 → 166.5 (OK) | **APPROVED** |
| `08-recursion-and-dp/05-longest-increasing-subsequence.clj` | 0.020 → 0.010 (OK) | 0.020 → 0.010 (OK) | 5120.0 → 5168.0 (OK) | 165.0 → 166.5 (OK) | **APPROVED** |
| `08-recursion-and-dp/06-subset-sum.clj` | 0.050 → 0.040 (OK) | 0.050 → 0.040 (OK) | 5112.0 → 5158.0 (OK) | 166.0 → 167.0 (OK) | **APPROVED** |
| `09-sorting-and-searching/01-binary-search.clj` | 0.080 → 0.050 (IMPROVEMENT) | 0.080 → 0.050 (IMPROVEMENT) | 2044.0 → 1998.0 (OK) | 165.5 → 166.5 (OK) | **APPROVED** |
| `09-sorting-and-searching/02-insertion-sort.clj` | 0.030 → 0.010 (OK) | 0.025 → 0.010 (OK) | 5102.0 → 5070.0 (OK) | 164.5 → 167.5 (OK) | **APPROVED** |
| `09-sorting-and-searching/03-bubble-sort-vector.clj` | 0.035 → 0.030 (OK) | 0.030 → 0.030 (OK) | 5102.0 → 5082.0 (OK) | 165.5 → 165.0 (OK) | **APPROVED** |
| `09-sorting-and-searching/04-merge-sorted-vectors.clj` | 0.020 → 0.020 (OK) | 0.020 → 0.010 (OK) | 5110.0 → 5040.0 (OK) | 169.5 → 170.0 (OK) | **APPROVED** |
| `09-sorting-and-searching/05-rotated-search.clj` | 0.070 → 0.050 (IMPROVEMENT) | 0.070 → 0.050 (IMPROVEMENT) | 2042.0 → 1996.0 (OK) | 166.0 → 165.0 (OK) | **APPROVED** |
| `09-sorting-and-searching/06-frequency-table.clj` | 0.040 → 0.030 (OK) | 0.040 → 0.030 (OK) | 5116.0 → 5082.0 (OK) | 165.0 → 166.5 (OK) | **APPROVED** |
| `10-moderate-problems/01-maximum-subarray.clj` | 0.020 → 0.010 (OK) | 0.020 → 0.010 (OK) | 2032.0 → 2008.0 (OK) | 164.5 → 165.0 (OK) | **APPROVED** |
| `10-moderate-problems/02-pair-sum-count.clj` | 0.050 → 0.035 (OK) | 0.050 → 0.030 (IMPROVEMENT) | 2040.0 → 2012.0 (OK) | 165.0 → 165.5 (OK) | **APPROVED** |
| `10-moderate-problems/03-mastermind-score.clj` | 0.060 → 0.040 (OK) | 0.060 → 0.040 (OK) | 5120.0 → 5060.0 (OK) | 165.5 → 168.5 (OK) | **APPROVED** |
| `10-moderate-problems/04-peak-population.clj` | 0.200 → 0.100 (IMPROVEMENT) | 0.200 → 0.100 (IMPROVEMENT) | 5120.0 → 5064.0 (OK) | 165.0 → 167.0 (OK) | **APPROVED** |
| `10-moderate-problems/05-arithmetic-swap.clj` | 0.030 → 0.010 (OK) | 0.020 → 0.010 (OK) | 2044.0 → 1984.0 (OK) | 164.0 → 164.5 (OK) | **APPROVED** |
| `10-moderate-problems/06-board-lengths.clj` | 0.110 → 0.080 (IMPROVEMENT) | 0.100 → 0.080 (IMPROVEMENT) | 5096.0 → 5060.0 (OK) | 165.0 → 167.0 (OK) | **APPROVED** |

## Cormen/CLRS

| Program | Wall prod → candidate | CPU prod → candidate | RSS prod → candidate | Compile prod → candidate | Verdict |
|---|---:|---:|---:|---:|---|
| `01-foundations-and-divide-conquer/01-binary-exponentiation.clj` | 0.020 → 0.010 (OK) | 0.020 → 0.010 (OK) | 2034.0 → 2002.0 (OK) | 164.5 → 165.5 (OK) | **APPROVED** |
| `01-foundations-and-divide-conquer/02-horner-polynomial.clj` | 0.040 → 0.020 (OK) | 0.040 → 0.020 (OK) | 2044.0 → 2050.0 (OK) | 165.0 → 170.5 (OK) | **APPROVED** |
| `01-foundations-and-divide-conquer/03-prefix-range-sums.clj` | 0.030 → 0.020 (OK) | 0.030 → 0.020 (OK) | 5120.0 → 5082.0 (OK) | 166.0 → 167.5 (OK) | **APPROVED** |
| `01-foundations-and-divide-conquer/04-iterative-binary-search.clj` | 0.080 → 0.045 (IMPROVEMENT) | 0.080 → 0.040 (IMPROVEMENT) | 2040.0 → 2052.0 (OK) | 166.0 → 166.5 (OK) | **APPROVED** |
| `01-foundations-and-divide-conquer/05-maximum-subarray-divide.clj` | 0.290 → 0.200 (IMPROVEMENT) | 0.285 → 0.200 (IMPROVEMENT) | 5102.0 → 5168.0 (OK) | 167.0 → 166.5 (OK) | **APPROVED** |
| `02-sorting-and-order-statistics/01-insertion-sort.clj` | 0.170 → 0.140 (IMPROVEMENT) | 0.170 → 0.140 (IMPROVEMENT) | 5106.0 → 5146.0 (OK) | 165.5 → 167.5 (OK) | **APPROVED** |
| `02-sorting-and-order-statistics/02-selection-sort.clj` | 0.130 → 0.095 (IMPROVEMENT) | 0.120 → 0.095 (IMPROVEMENT) | 5120.0 → 5060.0 (OK) | 166.0 → 166.5 (OK) | **APPROVED** |
| `02-sorting-and-order-statistics/03-counting-sort.clj` | 0.090 → 0.060 (IMPROVEMENT) | 0.085 → 0.060 (IMPROVEMENT) | 5108.0 → 5060.0 (OK) | 166.0 → 168.0 (OK) | **APPROVED** |
| `02-sorting-and-order-statistics/04-merge-sort.clj` | 0.260 → 0.230 (IMPROVEMENT) | 0.255 → 0.230 (OK) | 5118.0 → 5058.0 (OK) | 167.5 → 168.5 (OK) | **APPROVED** |
| `02-sorting-and-order-statistics/05-quickselect.clj` | 0.470 → 0.480 (OK) | 0.470 → 0.475 (OK) | 5124.0 → 5080.0 (OK) | 166.5 → 167.0 (OK) | **APPROVED** |
| `03-data-structures/01-build-max-heap.clj` | 0.100 → 0.070 (IMPROVEMENT) | 0.100 → 0.070 (IMPROVEMENT) | 5106.0 → 5140.0 (OK) | 166.5 → 166.5 (OK) | **APPROVED** |
| `03-data-structures/02-disjoint-set-union.clj` | 0.260 → 0.185 (IMPROVEMENT) | 0.260 → 0.180 (IMPROVEMENT) | 5108.0 → 5086.0 (OK) | 167.0 → 167.5 (OK) | **APPROVED** |
| `03-data-structures/03-chained-hash-table.clj` | 0.160 → 0.130 (IMPROVEMENT) | 0.160 → 0.130 (IMPROVEMENT) | 5106.0 → 5070.0 (OK) | 167.5 → 166.0 (OK) | **APPROVED** |
| `03-data-structures/04-circular-queue.clj` | 0.100 → 0.060 (IMPROVEMENT) | 0.100 → 0.060 (IMPROVEMENT) | 5114.0 → 5086.0 (OK) | 166.0 → 165.0 (OK) | **APPROVED** |
| `03-data-structures/05-binary-search-tree.clj` | 0.200 → 0.170 (IMPROVEMENT) | 0.200 → 0.170 (IMPROVEMENT) | 5208.0 → 5192.0 (OK) | 167.0 → 169.0 (OK) | **APPROVED** |
| `04-dynamic-programming-and-greedy/01-rod-cutting.clj` | 0.260 → 0.180 (IMPROVEMENT) | 0.250 → 0.180 (IMPROVEMENT) | 5116.0 → 5070.0 (OK) | 165.0 → 166.0 (OK) | **APPROVED** |
| `04-dynamic-programming-and-greedy/02-matrix-chain-order.clj` | 0.290 → 0.210 (IMPROVEMENT) | 0.280 → 0.200 (IMPROVEMENT) | 5120.0 → 5182.0 (OK) | 167.0 → 167.0 (OK) | **APPROVED** |
| `04-dynamic-programming-and-greedy/03-longest-common-subsequence.clj` | 0.700 → 0.560 (IMPROVEMENT) | 0.690 → 0.560 (IMPROVEMENT) | 5232.0 → 5192.0 (OK) | 166.0 → 167.0 (OK) | **APPROVED** |
| `04-dynamic-programming-and-greedy/04-zero-one-knapsack.clj` | 0.250 → 0.180 (IMPROVEMENT) | 0.250 → 0.180 (IMPROVEMENT) | 5100.0 → 5068.0 (OK) | 165.5 → 165.0 (OK) | **APPROVED** |
| `04-dynamic-programming-and-greedy/05-activity-selection.clj` | 0.030 → 0.020 (OK) | 0.030 → 0.020 (OK) | 2036.0 → 1988.0 (OK) | 165.0 → 166.0 (OK) | **APPROVED** |
| `05-graph-algorithms/01-breadth-first-search.clj` | 0.180 → 0.150 (IMPROVEMENT) | 0.180 → 0.150 (IMPROVEMENT) | 5136.0 → 5134.0 (OK) | 167.0 → 166.0 (OK) | **APPROVED** |
| `05-graph-algorithms/02-depth-first-search.clj` | 0.160 → 0.140 (OK) | 0.160 → 0.140 (OK) | 5172.0 → 5192.0 (OK) | 166.0 → 167.0 (OK) | **APPROVED** |
| `05-graph-algorithms/03-topological-sort.clj` | 0.265 → 0.220 (IMPROVEMENT) | 0.260 → 0.220 (IMPROVEMENT) | 5096.0 → 5158.0 (OK) | 168.0 → 169.5 (OK) | **APPROVED** |
| `05-graph-algorithms/04-bellman-ford.clj` | 0.210 → 0.150 (IMPROVEMENT) | 0.210 → 0.150 (IMPROVEMENT) | 5124.0 → 5092.0 (OK) | 167.0 → 167.5 (OK) | **APPROVED** |
| `05-graph-algorithms/05-floyd-warshall.clj` | 0.270 → 0.190 (IMPROVEMENT) | 0.260 → 0.180 (IMPROVEMENT) | 5124.0 → 5154.0 (OK) | 167.0 → 169.5 (OK) | **APPROVED** |
| `06-number-theory-and-string-matching/01-extended-euclid.clj` | 0.230 → 0.190 (IMPROVEMENT) | 0.220 → 0.190 (IMPROVEMENT) | 5118.0 → 5140.0 (OK) | 166.0 → 168.0 (OK) | **APPROVED** |
| `06-number-theory-and-string-matching/02-sieve-of-eratosthenes.clj` | 1.070 → 1.005 (OK) | 1.070 → 1.000 (OK) | 5102.0 → 5208.0 (OK) | 166.0 → 167.5 (OK) | **APPROVED** |
| `06-number-theory-and-string-matching/03-naive-string-matching.clj` | 0.210 → 0.150 (IMPROVEMENT) | 0.210 → 0.150 (IMPROVEMENT) | 2016.0 → 2016.0 (OK) | 166.0 → 168.0 (OK) | **APPROVED** |
| `06-number-theory-and-string-matching/04-rabin-karp.clj` | 0.150 → 0.090 (IMPROVEMENT) | 0.150 → 0.090 (IMPROVEMENT) | 2028.0 → 1986.0 (OK) | 168.0 → 169.5 (OK) | **APPROVED** |
| `06-number-theory-and-string-matching/05-knuth-morris-pratt.clj` | 0.070 → 0.050 (IMPROVEMENT) | 0.070 → 0.050 (IMPROVEMENT) | 5102.0 → 5106.0 (OK) | 167.5 → 168.5 (OK) | **APPROVED** |

## Exercism

| Program | Wall prod → candidate | CPU prod → candidate | RSS prod → candidate | Compile prod → candidate | Verdict |
|---|---:|---:|---:|---:|---|
| `01-practice/01-accumulate.clj` | 0.330 → 0.230 (IMPROVEMENT) | 0.330 → 0.230 (IMPROVEMENT) | 5112.0 → 5078.0 (OK) | 165.0 → 167.5 (OK) | **APPROVED** |
| `01-practice/02-binary-search.clj` | 0.190 → 0.135 (IMPROVEMENT) | 0.190 → 0.130 (IMPROVEMENT) | 2042.0 → 1988.0 (OK) | 165.0 → 168.0 (OK) | **APPROVED** |
| `01-practice/03-hello-world.clj` | 0.330 → 0.330 (OK) | 0.330 → 0.325 (OK) | 5112.0 → 5084.0 (OK) | 164.0 → 169.5 (OK) | **APPROVED** |
| `01-practice/04-knapsack.clj` | 0.410 → 0.395 (OK) | 0.400 → 0.390 (OK) | 5088.0 → 5086.0 (OK) | 165.0 → 167.5 (OK) | **APPROVED** |
| `01-practice/05-prime-factors.clj` | 3.280 → 2.590 (IMPROVEMENT) | 3.280 → 2.590 (IMPROVEMENT) | 5104.0 → 5060.0 (OK) | 165.0 → 164.5 (OK) | **APPROVED** |
| `01-practice/06-square-root.clj` | 0.170 → 0.060 (IMPROVEMENT) | 0.170 → 0.060 (IMPROVEMENT) | 2038.0 → 2016.0 (OK) | 164.0 → 169.5 (OK) | **APPROVED** |
| `01-practice/07-two-fer.clj` | 0.445 → 0.445 (OK) | 0.440 → 0.445 (OK) | 5086.0 → 5128.0 (OK) | 164.0 → 167.5 (OK) | **APPROVED** |
| `02-concept/01-annalyns-infiltration.clj` | 2.085 → 1.585 (IMPROVEMENT) | 2.080 → 1.585 (IMPROVEMENT) | 2036.0 → 1996.0 (OK) | 165.5 → 167.5 (OK) | **APPROVED** |

## HTTP by concurrency and metric

Each row uses the native production and candidate medians and the metric-specific bounds in `scripts/pre-release-check.py`.

### 1 connection

| Metric | Production | Candidate | Verdict |
|---|---:|---:|---|
| Throughput (req/s) | 54613.085 | 56209.751 | OK |
| P99 (ms) | 0.023 | 0.022 | OK |

### 8 connections

| Metric | Production | Candidate | Verdict |
|---|---:|---:|---|
| Throughput (req/s) | 148384.975 | 155607.761 | OK |
| P99 (ms) | 0.093 | 0.092 | OK |

### 32 connections

| Metric | Production | Candidate | Verdict |
|---|---:|---:|---|
| Throughput (req/s) | 150581.262 | 157660.266 | IMPROVEMENT |
| P99 (ms) | 0.408 | 0.390 | OK |
| CPU/request (µs) | 6.636 | 6.337 | OK |
| Anonymous peak (MiB) | 3.629 | 3.629 | OK |
| Idle RSS (MiB) | 4.719 | 4.656 | OK |
| startup (ms) | 40.000 | 39.000 | OK |

### 128 connections

| Metric | Production | Candidate | Verdict |
|---|---:|---:|---|
| Throughput (req/s) | 146798.400 | 156650.000 | OK |
| P99 (ms) | 0.970 | 0.960 | OK |

**Individual result:** 98 programs evaluated, zero regressions. Every Native/JVM checksum matched.
