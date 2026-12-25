# Individual pre-release performance judgment

Candidate `12dc1826` against the published `origin/master` reference measured with `1200b86`. Ten rounds, scale 25, per-case medians. Each metric is judged independently with the official tolerances. See [measurement provenance](native-jvm-metadata.json).

`IMPROVEMENT` means a gain beyond tolerance; `OK` means within tolerance; `REGRESSION` means a loss beyond tolerance. Wall/CPU times are in seconds, RSS in KiB, compilation in ms. The per-case tolerance is the greater of the relative and absolute bounds: 10% or 20 ms for wall/CPU, 5% or 512 KiB for RSS, and 10% or 100 ms for compilation.

## Cracking

| Program | Wall prod → candidate | CPU prod → candidate | RSS prod → candidate | Compile prod → candidate | Verdict |
|---|---:|---:|---:|---:|---|
| `01-arrays-and-strings/01-vector-sum.clj` | 0.000 → 0.000 (OK) | 0.000 → 0.000 (OK) | 1830.0 → 2042.0 (OK) | 454.5 → 164.0 (IMPROVEMENT) | **APPROVED** |
| `01-arrays-and-strings/02-reverse-vector.clj` | 0.010 → 0.010 (OK) | 0.010 → 0.000 (OK) | 4858.0 → 5116.0 (OK) | 453.5 → 165.0 (IMPROVEMENT) | **APPROVED** |
| `01-arrays-and-strings/03-rotate-left.clj` | 0.010 → 0.010 (OK) | 0.010 → 0.010 (OK) | 4808.0 → 5096.0 (OK) | 450.5 → 165.0 (IMPROVEMENT) | **APPROVED** |
| `01-arrays-and-strings/04-compact-adjacent.clj` | 0.020 → 0.010 (OK) | 0.020 → 0.010 (OK) | 4798.0 → 5116.0 (OK) | 449.5 → 165.5 (IMPROVEMENT) | **APPROVED** |
| `01-arrays-and-strings/05-matrix-diagonals.clj` | 0.010 → 0.010 (OK) | 0.000 → 0.005 (OK) | 1834.0 → 2028.0 (OK) | 452.0 → 165.5 (IMPROVEMENT) | **APPROVED** |
| `01-arrays-and-strings/06-rolling-hash.clj` | 0.000 → 0.000 (OK) | 0.000 → 0.000 (OK) | 1870.0 → 2028.0 (OK) | 448.0 → 165.0 (IMPROVEMENT) | **APPROVED** |
| `02-linked-lists/01-remove-value.clj` | 0.020 → 0.020 (OK) | 0.020 → 0.010 (OK) | 4936.0 → 5112.0 (OK) | 449.5 → 166.0 (IMPROVEMENT) | **APPROVED** |
| `02-linked-lists/02-kth-from-end.clj` | 0.010 → 0.010 (OK) | 0.010 → 0.000 (OK) | 1848.0 → 2044.0 (OK) | 452.0 → 165.0 (IMPROVEMENT) | **APPROVED** |
| `02-linked-lists/03-stable-partition.clj` | 0.030 → 0.030 (OK) | 0.025 → 0.030 (OK) | 5080.0 → 5104.0 (OK) | 449.0 → 166.0 (IMPROVEMENT) | **APPROVED** |
| `02-linked-lists/04-reversed-digits.clj` | 0.070 → 0.060 (OK) | 0.070 → 0.060 (OK) | 4992.0 → 5116.0 (OK) | 449.0 → 165.0 (IMPROVEMENT) | **APPROVED** |
| `02-linked-lists/05-palindrome-list.clj` | 0.040 → 0.030 (OK) | 0.030 → 0.030 (OK) | 4806.0 → 5218.0 (OK) | 451.0 → 165.0 (IMPROVEMENT) | **APPROVED** |
| `02-linked-lists/06-merge-sorted.clj` | 0.010 → 0.010 (OK) | 0.010 → 0.010 (OK) | 4862.0 → 5116.0 (OK) | 451.0 → 164.5 (IMPROVEMENT) | **APPROVED** |
| `03-stacks-and-queues/01-stack-drain.clj` | 0.020 → 0.020 (OK) | 0.015 → 0.010 (OK) | 4862.0 → 5234.0 (OK) | 449.0 → 164.0 (IMPROVEMENT) | **APPROVED** |
| `03-stacks-and-queues/02-min-stack.clj` | 0.020 → 0.020 (OK) | 0.020 → 0.020 (OK) | 4924.0 → 5116.0 (OK) | 453.0 → 165.5 (IMPROVEMENT) | **APPROVED** |
| `03-stacks-and-queues/03-queue-two-stacks.clj` | 0.110 → 0.100 (OK) | 0.110 → 0.090 (IMPROVEMENT) | 5002.0 → 5174.0 (OK) | 448.5 → 167.0 (IMPROVEMENT) | **APPROVED** |
| `03-stacks-and-queues/04-balanced-tokens.clj` | 0.020 → 0.020 (OK) | 0.020 → 0.015 (OK) | 1848.0 → 2040.0 (OK) | 449.5 → 165.5 (IMPROVEMENT) | **APPROVED** |
| `03-stacks-and-queues/05-monotonic-spans.clj` | 0.010 → 0.010 (OK) | 0.010 → 0.005 (OK) | 1830.0 → 2044.0 (OK) | 453.0 → 165.0 (IMPROVEMENT) | **APPROVED** |
| `03-stacks-and-queues/06-round-robin.clj` | 0.145 → 0.140 (OK) | 0.140 → 0.140 (OK) | 4900.0 → 5114.0 (OK) | 448.5 → 166.0 (IMPROVEMENT) | **APPROVED** |
| `04-trees-and-graphs/01-tree-height.clj` | 0.020 → 0.020 (OK) | 0.020 → 0.020 (OK) | 1860.0 → 2036.0 (OK) | 448.0 → 165.0 (IMPROVEMENT) | **APPROVED** |
| `04-trees-and-graphs/02-bst-search.clj` | 0.010 → 0.010 (OK) | 0.010 → 0.010 (OK) | 1898.0 → 2044.0 (OK) | 451.0 → 165.5 (IMPROVEMENT) | **APPROVED** |
| `04-trees-and-graphs/03-level-sums.clj` | 0.010 → 0.020 (OK) | 0.010 → 0.010 (OK) | 1848.0 → 2044.0 (OK) | 449.5 → 166.0 (IMPROVEMENT) | **APPROVED** |
| `04-trees-and-graphs/04-balanced-tree.clj` | 0.020 → 0.020 (OK) | 0.020 → 0.020 (OK) | 1804.0 → 2048.0 (OK) | 450.5 → 165.5 (IMPROVEMENT) | **APPROVED** |
| `04-trees-and-graphs/05-graph-reachability.clj` | 0.050 → 0.050 (OK) | 0.050 → 0.050 (OK) | 4928.0 → 5120.0 (OK) | 451.0 → 166.5 (IMPROVEMENT) | **APPROVED** |
| `04-trees-and-graphs/06-connected-components.clj` | 0.060 → 0.060 (OK) | 0.060 → 0.060 (OK) | 4974.0 → 5114.0 (OK) | 450.5 → 167.0 (IMPROVEMENT) | **APPROVED** |
| `05-bit-manipulation/01-popcount.clj` | 0.070 → 0.070 (OK) | 0.060 → 0.070 (OK) | 1810.0 → 2040.0 (OK) | 449.0 → 164.0 (IMPROVEMENT) | **APPROVED** |
| `05-bit-manipulation/02-bit-parity.clj` | 0.150 → 0.150 (OK) | 0.150 → 0.150 (OK) | 1828.0 → 2032.0 (OK) | 451.0 → 164.5 (IMPROVEMENT) | **APPROVED** |
| `05-bit-manipulation/03-hamming-distance.clj` | 0.060 → 0.060 (OK) | 0.060 → 0.060 (OK) | 1748.0 → 2028.0 (OK) | 448.5 → 165.0 (IMPROVEMENT) | **APPROVED** |
| `05-bit-manipulation/04-reverse-low-bits.clj` | 0.030 → 0.030 (OK) | 0.030 → 0.030 (OK) | 1856.0 → 2044.0 (OK) | 448.0 → 164.0 (IMPROVEMENT) | **APPROVED** |
| `05-bit-manipulation/05-power-of-two.clj` | 0.140 → 0.100 (IMPROVEMENT) | 0.140 → 0.100 (IMPROVEMENT) | 1848.0 → 2040.0 (OK) | 451.0 → 165.0 (IMPROVEMENT) | **APPROVED** |
| `05-bit-manipulation/06-insert-bit-field.clj` | 0.020 → 0.020 (OK) | 0.020 → 0.020 (OK) | 1852.0 → 2046.0 (OK) | 450.5 → 166.0 (IMPROVEMENT) | **APPROVED** |
| `06-math-and-logic/01-euclidean-gcd.clj` | 0.130 → 0.130 (OK) | 0.130 → 0.130 (OK) | 1968.0 → 2044.0 (OK) | 449.0 → 165.0 (IMPROVEMENT) | **APPROVED** |
| `06-math-and-logic/02-least-common-multiple.clj` | 0.060 → 0.060 (OK) | 0.060 → 0.060 (OK) | 1854.0 → 2038.0 (OK) | 451.5 → 165.0 (IMPROVEMENT) | **APPROVED** |
| `06-math-and-logic/03-prime-count.clj` | 0.030 → 0.030 (OK) | 0.030 → 0.030 (OK) | 1852.0 → 2038.0 (OK) | 448.5 → 165.0 (IMPROVEMENT) | **APPROVED** |
| `06-math-and-logic/04-factorial-trailing-zeros.clj` | 0.040 → 0.040 (OK) | 0.040 → 0.040 (OK) | 1918.0 → 2036.0 (OK) | 447.0 → 164.0 (IMPROVEMENT) | **APPROVED** |
| `06-math-and-logic/05-integer-square-root.clj` | 0.150 → 0.150 (OK) | 0.145 → 0.150 (OK) | 1920.0 → 2042.0 (OK) | 451.0 → 164.0 (IMPROVEMENT) | **APPROVED** |
| `06-math-and-logic/06-modular-power.clj` | 0.090 → 0.070 (OK) | 0.090 → 0.070 (OK) | 1836.0 → 2034.0 (OK) | 449.0 → 165.5 (IMPROVEMENT) | **APPROVED** |
| `07-object-oriented-design/01-point-record.clj` | 0.010 → 0.010 (OK) | 0.010 → 0.000 (OK) | 4910.0 → 5228.0 (OK) | 448.5 → 165.0 (IMPROVEMENT) | **APPROVED** |
| `07-object-oriented-design/02-shape-protocol.clj` | 0.010 → 0.010 (OK) | 0.010 → 0.010 (OK) | 4888.0 → 5114.0 (OK) | 451.5 → 165.0 (IMPROVEMENT) | **APPROVED** |
| `07-object-oriented-design/03-payroll-protocol.clj` | 0.010 → 0.010 (OK) | 0.010 → 0.010 (OK) | 1840.0 → 2048.0 (OK) | 451.0 → 165.5 (IMPROVEMENT) | **APPROVED** |
| `07-object-oriented-design/04-card-records.clj` | 0.030 → 0.030 (OK) | 0.030 → 0.030 (OK) | 1852.0 → 2040.0 (OK) | 450.0 → 165.5 (IMPROVEMENT) | **APPROVED** |
| `07-object-oriented-design/05-file-tree-protocol.clj` | 0.020 → 0.020 (OK) | 0.020 → 0.020 (OK) | 4878.0 → 5120.0 (OK) | 453.0 → 165.5 (IMPROVEMENT) | **APPROVED** |
| `07-object-oriented-design/06-record-updates.clj` | 0.060 → 0.060 (OK) | 0.060 → 0.060 (OK) | 4924.0 → 5096.0 (OK) | 449.0 → 164.5 (IMPROVEMENT) | **APPROVED** |
| `08-recursion-and-dp/01-fibonacci.clj` | 0.050 → 0.050 (OK) | 0.050 → 0.050 (OK) | 1730.0 → 2044.0 (OK) | 449.0 → 164.0 (IMPROVEMENT) | **APPROVED** |
| `08-recursion-and-dp/02-staircase-ways.clj` | 0.020 → 0.020 (OK) | 0.020 → 0.020 (OK) | 1984.0 → 2030.0 (OK) | 451.5 → 164.0 (IMPROVEMENT) | **APPROVED** |
| `08-recursion-and-dp/03-grid-paths.clj` | 0.070 → 0.050 (IMPROVEMENT) | 0.070 → 0.040 (IMPROVEMENT) | 4788.0 → 5116.0 (OK) | 451.0 → 166.0 (IMPROVEMENT) | **APPROVED** |
| `08-recursion-and-dp/04-coin-change.clj` | 0.100 → 0.060 (IMPROVEMENT) | 0.090 → 0.060 (IMPROVEMENT) | 4918.0 → 5116.0 (OK) | 449.5 → 166.0 (IMPROVEMENT) | **APPROVED** |
| `08-recursion-and-dp/05-longest-increasing-subsequence.clj` | 0.020 → 0.020 (OK) | 0.020 → 0.020 (OK) | 4816.0 → 5120.0 (OK) | 453.0 → 165.0 (IMPROVEMENT) | **APPROVED** |
| `08-recursion-and-dp/06-subset-sum.clj` | 0.080 → 0.050 (IMPROVEMENT) | 0.080 → 0.050 (IMPROVEMENT) | 4908.0 → 5112.0 (OK) | 449.5 → 166.0 (IMPROVEMENT) | **APPROVED** |
| `09-sorting-and-searching/01-binary-search.clj` | 0.080 → 0.080 (OK) | 0.080 → 0.080 (OK) | 1912.0 → 2044.0 (OK) | 450.0 → 165.5 (IMPROVEMENT) | **APPROVED** |
| `09-sorting-and-searching/02-insertion-sort.clj` | 0.030 → 0.030 (OK) | 0.030 → 0.025 (OK) | 4802.0 → 5102.0 (OK) | 451.5 → 164.5 (IMPROVEMENT) | **APPROVED** |
| `09-sorting-and-searching/03-bubble-sort-vector.clj` | 0.040 → 0.035 (OK) | 0.040 → 0.030 (OK) | 4820.0 → 5102.0 (OK) | 450.0 → 165.5 (IMPROVEMENT) | **APPROVED** |
| `09-sorting-and-searching/04-merge-sorted-vectors.clj` | 0.030 → 0.020 (OK) | 0.030 → 0.020 (OK) | 5002.0 → 5110.0 (OK) | 451.0 → 169.5 (IMPROVEMENT) | **APPROVED** |
| `09-sorting-and-searching/05-rotated-search.clj` | 0.070 → 0.070 (OK) | 0.070 → 0.070 (OK) | 1958.0 → 2042.0 (OK) | 453.0 → 166.0 (IMPROVEMENT) | **APPROVED** |
| `09-sorting-and-searching/06-frequency-table.clj` | 0.040 → 0.040 (OK) | 0.040 → 0.040 (OK) | 4902.0 → 5116.0 (OK) | 450.0 → 165.0 (IMPROVEMENT) | **APPROVED** |
| `10-moderate-problems/01-maximum-subarray.clj` | 0.020 → 0.020 (OK) | 0.020 → 0.020 (OK) | 1872.0 → 2032.0 (OK) | 449.5 → 164.5 (IMPROVEMENT) | **APPROVED** |
| `10-moderate-problems/02-pair-sum-count.clj` | 0.050 → 0.050 (OK) | 0.050 → 0.050 (OK) | 1816.0 → 2040.0 (OK) | 452.0 → 165.0 (IMPROVEMENT) | **APPROVED** |
| `10-moderate-problems/03-mastermind-score.clj` | 0.060 → 0.060 (OK) | 0.060 → 0.060 (OK) | 4814.0 → 5120.0 (OK) | 450.0 → 165.5 (IMPROVEMENT) | **APPROVED** |
| `10-moderate-problems/04-peak-population.clj` | 0.200 → 0.200 (OK) | 0.200 → 0.200 (OK) | 4820.0 → 5120.0 (OK) | 450.5 → 165.0 (IMPROVEMENT) | **APPROVED** |
| `10-moderate-problems/05-arithmetic-swap.clj` | 0.020 → 0.030 (OK) | 0.020 → 0.020 (OK) | 1844.0 → 2044.0 (OK) | 451.5 → 164.0 (IMPROVEMENT) | **APPROVED** |
| `10-moderate-problems/06-board-lengths.clj` | 0.120 → 0.110 (OK) | 0.120 → 0.100 (OK) | 4930.0 → 5096.0 (OK) | 450.0 → 165.0 (IMPROVEMENT) | **APPROVED** |

## Cormen/CLRS

| Program | Wall prod → candidate | CPU prod → candidate | RSS prod → candidate | Compile prod → candidate | Verdict |
|---|---:|---:|---:|---:|---|
| `01-foundations-and-divide-conquer/01-binary-exponentiation.clj` | 0.020 → 0.020 (OK) | 0.020 → 0.020 (OK) | 1790.0 → 2034.0 (OK) | 453.5 → 164.5 (IMPROVEMENT) | **APPROVED** |
| `01-foundations-and-divide-conquer/02-horner-polynomial.clj` | 0.040 → 0.040 (OK) | 0.035 → 0.040 (OK) | 1828.0 → 2044.0 (OK) | 451.0 → 165.0 (IMPROVEMENT) | **APPROVED** |
| `01-foundations-and-divide-conquer/03-prefix-range-sums.clj` | 0.030 → 0.030 (OK) | 0.030 → 0.030 (OK) | 4814.0 → 5120.0 (OK) | 451.0 → 166.0 (IMPROVEMENT) | **APPROVED** |
| `01-foundations-and-divide-conquer/04-iterative-binary-search.clj` | 0.080 → 0.080 (OK) | 0.080 → 0.080 (OK) | 1932.0 → 2040.0 (OK) | 452.0 → 166.0 (IMPROVEMENT) | **APPROVED** |
| `01-foundations-and-divide-conquer/05-maximum-subarray-divide.clj` | 0.295 → 0.290 (OK) | 0.290 → 0.285 (OK) | 4822.0 → 5102.0 (OK) | 451.0 → 167.0 (IMPROVEMENT) | **APPROVED** |
| `02-sorting-and-order-statistics/01-insertion-sort.clj` | 0.215 → 0.170 (IMPROVEMENT) | 0.210 → 0.170 (IMPROVEMENT) | 4814.0 → 5106.0 (OK) | 450.5 → 165.5 (IMPROVEMENT) | **APPROVED** |
| `02-sorting-and-order-statistics/02-selection-sort.clj` | 0.140 → 0.130 (OK) | 0.140 → 0.120 (IMPROVEMENT) | 4802.0 → 5120.0 (OK) | 453.5 → 166.0 (IMPROVEMENT) | **APPROVED** |
| `02-sorting-and-order-statistics/03-counting-sort.clj` | 0.100 → 0.090 (OK) | 0.100 → 0.085 (OK) | 4908.0 → 5108.0 (OK) | 451.0 → 166.0 (IMPROVEMENT) | **APPROVED** |
| `02-sorting-and-order-statistics/04-merge-sort.clj` | 0.440 → 0.260 (IMPROVEMENT) | 0.440 → 0.255 (IMPROVEMENT) | 4914.0 → 5118.0 (OK) | 456.0 → 167.5 (IMPROVEMENT) | **APPROVED** |
| `02-sorting-and-order-statistics/05-quickselect.clj` | 0.510 → 0.470 (OK) | 0.510 → 0.470 (OK) | 4964.0 → 5124.0 (OK) | 450.0 → 166.5 (IMPROVEMENT) | **APPROVED** |
| `03-data-structures/01-build-max-heap.clj` | 0.120 → 0.100 (OK) | 0.110 → 0.100 (OK) | 4816.0 → 5106.0 (OK) | 453.0 → 166.5 (IMPROVEMENT) | **APPROVED** |
| `03-data-structures/02-disjoint-set-union.clj` | 0.290 → 0.260 (IMPROVEMENT) | 0.280 → 0.260 (OK) | 4798.0 → 5108.0 (OK) | 451.0 → 167.0 (IMPROVEMENT) | **APPROVED** |
| `03-data-structures/03-chained-hash-table.clj` | 0.220 → 0.160 (IMPROVEMENT) | 0.220 → 0.160 (IMPROVEMENT) | 4896.0 → 5106.0 (OK) | 453.5 → 167.5 (IMPROVEMENT) | **APPROVED** |
| `03-data-structures/04-circular-queue.clj` | 0.100 → 0.100 (OK) | 0.100 → 0.100 (OK) | 4814.0 → 5114.0 (OK) | 450.0 → 166.0 (IMPROVEMENT) | **APPROVED** |
| `03-data-structures/05-binary-search-tree.clj` | 0.300 → 0.200 (IMPROVEMENT) | 0.300 → 0.200 (IMPROVEMENT) | 4942.0 → 5208.0 (OK) | 452.5 → 167.0 (IMPROVEMENT) | **APPROVED** |
| `04-dynamic-programming-and-greedy/01-rod-cutting.clj` | 0.285 → 0.260 (OK) | 0.280 → 0.250 (IMPROVEMENT) | 4780.0 → 5116.0 (OK) | 451.0 → 165.0 (IMPROVEMENT) | **APPROVED** |
| `04-dynamic-programming-and-greedy/02-matrix-chain-order.clj` | 0.360 → 0.290 (IMPROVEMENT) | 0.360 → 0.280 (IMPROVEMENT) | 4892.0 → 5120.0 (OK) | 451.5 → 167.0 (IMPROVEMENT) | **APPROVED** |
| `04-dynamic-programming-and-greedy/03-longest-common-subsequence.clj` | 1.070 → 0.700 (IMPROVEMENT) | 1.070 → 0.690 (IMPROVEMENT) | 4918.0 → 5232.0 (OK) | 451.0 → 166.0 (IMPROVEMENT) | **APPROVED** |
| `04-dynamic-programming-and-greedy/04-zero-one-knapsack.clj` | 0.250 → 0.250 (OK) | 0.250 → 0.250 (OK) | 4798.0 → 5100.0 (OK) | 450.5 → 165.5 (IMPROVEMENT) | **APPROVED** |
| `04-dynamic-programming-and-greedy/05-activity-selection.clj` | 0.030 → 0.030 (OK) | 0.030 → 0.030 (OK) | 1860.0 → 2036.0 (OK) | 450.0 → 165.0 (IMPROVEMENT) | **APPROVED** |
| `05-graph-algorithms/01-breadth-first-search.clj` | 0.270 → 0.180 (IMPROVEMENT) | 0.270 → 0.180 (IMPROVEMENT) | 4908.0 → 5136.0 (OK) | 454.0 → 167.0 (IMPROVEMENT) | **APPROVED** |
| `05-graph-algorithms/02-depth-first-search.clj` | 0.250 → 0.160 (IMPROVEMENT) | 0.250 → 0.160 (IMPROVEMENT) | 4966.0 → 5172.0 (OK) | 452.0 → 166.0 (IMPROVEMENT) | **APPROVED** |
| `05-graph-algorithms/03-topological-sort.clj` | 0.410 → 0.265 (IMPROVEMENT) | 0.410 → 0.260 (IMPROVEMENT) | 4910.0 → 5096.0 (OK) | 455.5 → 168.0 (IMPROVEMENT) | **APPROVED** |
| `05-graph-algorithms/04-bellman-ford.clj` | 0.220 → 0.210 (OK) | 0.220 → 0.210 (OK) | 4966.0 → 5124.0 (OK) | 452.5 → 167.0 (IMPROVEMENT) | **APPROVED** |
| `05-graph-algorithms/05-floyd-warshall.clj` | 0.280 → 0.270 (OK) | 0.280 → 0.260 (OK) | 4906.0 → 5124.0 (OK) | 455.0 → 167.0 (IMPROVEMENT) | **APPROVED** |
| `06-number-theory-and-string-matching/01-extended-euclid.clj` | 0.260 → 0.230 (IMPROVEMENT) | 0.260 → 0.220 (IMPROVEMENT) | 4812.0 → 5118.0 (OK) | 449.5 → 166.0 (IMPROVEMENT) | **APPROVED** |
| `06-number-theory-and-string-matching/02-sieve-of-eratosthenes.clj` | 1.840 → 1.070 (IMPROVEMENT) | 1.840 → 1.070 (IMPROVEMENT) | 4916.0 → 5102.0 (OK) | 454.0 → 166.0 (IMPROVEMENT) | **APPROVED** |
| `06-number-theory-and-string-matching/03-naive-string-matching.clj` | 0.210 → 0.210 (OK) | 0.210 → 0.210 (OK) | 1742.0 → 2016.0 (OK) | 451.0 → 166.0 (IMPROVEMENT) | **APPROVED** |
| `06-number-theory-and-string-matching/04-rabin-karp.clj` | 0.150 → 0.150 (OK) | 0.150 → 0.150 (OK) | 1864.0 → 2028.0 (OK) | 455.0 → 168.0 (IMPROVEMENT) | **APPROVED** |
| `06-number-theory-and-string-matching/05-knuth-morris-pratt.clj` | 0.070 → 0.070 (OK) | 0.070 → 0.070 (OK) | 4820.0 → 5102.0 (OK) | 453.5 → 167.5 (IMPROVEMENT) | **APPROVED** |

## Exercism

| Program | Wall prod → candidate | CPU prod → candidate | RSS prod → candidate | Compile prod → candidate | Verdict |
|---|---:|---:|---:|---:|---|
| `01-practice/01-accumulate.clj` | 0.390 → 0.330 (IMPROVEMENT) | 0.390 → 0.330 (IMPROVEMENT) | 4878.0 → 5112.0 (OK) | 450.5 → 165.0 (IMPROVEMENT) | **APPROVED** |
| `01-practice/02-binary-search.clj` | 0.190 → 0.190 (OK) | 0.190 → 0.190 (OK) | 1842.0 → 2042.0 (OK) | 452.0 → 165.0 (IMPROVEMENT) | **APPROVED** |
| `01-practice/03-hello-world.clj` | 0.330 → 0.330 (OK) | 0.320 → 0.330 (OK) | 4820.0 → 5112.0 (OK) | 447.5 → 164.0 (IMPROVEMENT) | **APPROVED** |
| `01-practice/04-knapsack.clj` | 0.420 → 0.410 (OK) | 0.420 → 0.400 (OK) | 4804.0 → 5088.0 (OK) | 450.5 → 165.0 (IMPROVEMENT) | **APPROVED** |
| `01-practice/05-prime-factors.clj` | 3.470 → 3.280 (OK) | 3.460 → 3.280 (OK) | 4796.0 → 5104.0 (OK) | 448.0 → 165.0 (IMPROVEMENT) | **APPROVED** |
| `01-practice/06-square-root.clj` | 0.170 → 0.170 (OK) | 0.170 → 0.170 (OK) | 1774.0 → 2038.0 (OK) | 449.0 → 164.0 (IMPROVEMENT) | **APPROVED** |
| `01-practice/07-two-fer.clj` | 0.455 → 0.445 (OK) | 0.455 → 0.440 (OK) | 4868.0 → 5086.0 (OK) | 448.5 → 164.0 (IMPROVEMENT) | **APPROVED** |
| `02-concept/01-annalyns-infiltration.clj` | 2.085 → 2.085 (OK) | 2.080 → 2.080 (OK) | 1840.0 → 2036.0 (OK) | 450.0 → 165.5 (IMPROVEMENT) | **APPROVED** |

## HTTP by concurrency and metric

Each row uses the native production and candidate medians and the metric-specific bounds in `scripts/pre-release-check.py`.

### 1 connection

| Metric | Production | Candidate | Verdict |
|---|---:|---:|---|
| Throughput (req/s) | 54924.378 | 54613.085 | OK |
| P99 (ms) | 0.111 | 0.023 | OK |

### 8 connections

| Metric | Production | Candidate | Verdict |
|---|---:|---:|---|
| Throughput (req/s) | 146561.791 | 148384.975 | OK |
| P99 (ms) | 0.220 | 0.093 | IMPROVEMENT |

### 32 connections

| Metric | Production | Candidate | Verdict |
|---|---:|---:|---|
| Throughput (req/s) | 151363.987 | 150581.262 | OK |
| P99 (ms) | 0.399 | 0.408 | OK |
| CPU/request (µs) | 6.601 | 6.636 | OK |
| Anonymous peak (MiB) | 3.391 | 3.629 | OK |
| Idle RSS (MiB) | 4.492 | 4.719 | OK |
| startup (ms) | 37.000 | 40.000 | OK |

### 128 connections

| Metric | Production | Candidate | Verdict |
|---|---:|---:|---|
| Throughput (req/s) | 149868.756 | 146798.400 | OK |
| P99 (ms) | 1.130 | 0.970 | OK |

**Individual result:** 98 programs evaluated, zero regressions. Every Native/JVM checksum matched.
