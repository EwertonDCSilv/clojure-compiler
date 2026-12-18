# Individual pre-release performance judgment

Candidate `83651dc5` against the published `origin/master` reference measured with `74b43d6`. Ten rounds, scale 25, per-case medians. Each metric is judged independently with the official tolerances. See [measurement provenance](native-jvm-metadata.json).

`IMPROVEMENT` means a gain beyond tolerance; `OK` means within tolerance; `REGRESSION` means a loss beyond tolerance. Wall/CPU times are in seconds, RSS in KiB, compilation in ms. The per-case tolerance is the greater of the relative and absolute bounds: 10% or 20 ms for wall/CPU, 5% or 512 KiB for RSS, and 10% or 100 ms for compilation.

## Cracking

| Program | Wall prod → candidate | CPU prod → candidate | RSS prod → candidate | Compile prod → candidate | Verdict |
|---|---:|---:|---:|---:|---|
| `01-arrays-and-strings/01-vector-sum.clj` | 0.000 → 0.000 (OK) | 0.000 → 0.000 (OK) | 1868.0 → 2200.0 (OK) | 2633.5 → 455.5 (IMPROVEMENT) | **APPROVED** |
| `01-arrays-and-strings/02-reverse-vector.clj` | 0.010 → 0.010 (OK) | 0.010 → 0.010 (OK) | 5834.0 → 5286.0 (IMPROVEMENT) | 2618.5 → 456.5 (IMPROVEMENT) | **APPROVED** |
| `01-arrays-and-strings/03-rotate-left.clj` | 0.010 → 0.010 (OK) | 0.010 → 0.010 (OK) | 5826.0 → 5274.0 (IMPROVEMENT) | 2616.5 → 456.5 (IMPROVEMENT) | **APPROVED** |
| `01-arrays-and-strings/04-compact-adjacent.clj` | 0.020 → 0.020 (OK) | 0.020 → 0.020 (OK) | 6010.0 → 5270.0 (IMPROVEMENT) | 2624.0 → 456.5 (IMPROVEMENT) | **APPROVED** |
| `01-arrays-and-strings/05-matrix-diagonals.clj` | 0.010 → 0.010 (OK) | 0.000 → 0.010 (OK) | 1832.0 → 2180.0 (OK) | 2631.0 → 456.0 (IMPROVEMENT) | **APPROVED** |
| `01-arrays-and-strings/06-rolling-hash.clj` | 0.000 → 0.000 (OK) | 0.000 → 0.000 (OK) | 1972.0 → 2174.0 (OK) | 2620.0 → 456.5 (IMPROVEMENT) | **APPROVED** |
| `02-linked-lists/01-remove-value.clj` | 0.020 → 0.020 (OK) | 0.020 → 0.020 (OK) | 4926.0 → 5296.0 (OK) | 2620.5 → 455.0 (IMPROVEMENT) | **APPROVED** |
| `02-linked-lists/02-kth-from-end.clj` | 0.010 → 0.010 (OK) | 0.010 → 0.010 (OK) | 1820.0 → 2194.0 (OK) | 2621.5 → 457.5 (IMPROVEMENT) | **APPROVED** |
| `02-linked-lists/03-stable-partition.clj` | 0.040 → 0.030 (OK) | 0.035 → 0.030 (OK) | 4966.0 → 5308.0 (OK) | 2628.0 → 459.0 (IMPROVEMENT) | **APPROVED** |
| `02-linked-lists/04-reversed-digits.clj` | 0.070 → 0.070 (OK) | 0.070 → 0.070 (OK) | 4956.0 → 5218.0 (OK) | 2630.5 → 455.0 (IMPROVEMENT) | **APPROVED** |
| `02-linked-lists/05-palindrome-list.clj` | 0.030 → 0.040 (OK) | 0.030 → 0.030 (OK) | 5044.0 → 5252.0 (OK) | 2620.5 → 455.0 (IMPROVEMENT) | **APPROVED** |
| `02-linked-lists/06-merge-sorted.clj` | 0.010 → 0.010 (OK) | 0.010 → 0.010 (OK) | 4912.0 → 5306.0 (OK) | 2621.5 → 458.5 (IMPROVEMENT) | **APPROVED** |
| `03-stacks-and-queues/01-stack-drain.clj` | 0.020 → 0.020 (OK) | 0.010 → 0.010 (OK) | 5044.0 → 5308.0 (OK) | 2623.0 → 456.0 (IMPROVEMENT) | **APPROVED** |
| `03-stacks-and-queues/02-min-stack.clj` | 0.030 → 0.030 (OK) | 0.030 → 0.030 (OK) | 5972.0 → 5280.0 (IMPROVEMENT) | 2622.5 → 457.0 (IMPROVEMENT) | **APPROVED** |
| `03-stacks-and-queues/03-queue-two-stacks.clj` | 0.120 → 0.120 (OK) | 0.115 → 0.120 (OK) | 5934.0 → 5280.0 (IMPROVEMENT) | 2617.5 → 455.5 (IMPROVEMENT) | **APPROVED** |
| `03-stacks-and-queues/04-balanced-tokens.clj` | 0.020 → 0.020 (OK) | 0.020 → 0.020 (OK) | 1806.0 → 2206.0 (OK) | 2623.5 → 458.0 (IMPROVEMENT) | **APPROVED** |
| `03-stacks-and-queues/05-monotonic-spans.clj` | 0.010 → 0.010 (OK) | 0.010 → 0.010 (OK) | 1844.0 → 2210.0 (OK) | 2613.5 → 455.0 (IMPROVEMENT) | **APPROVED** |
| `03-stacks-and-queues/06-round-robin.clj` | 0.190 → 0.140 (IMPROVEMENT) | 0.190 → 0.140 (IMPROVEMENT) | 4930.0 → 5242.0 (OK) | 2623.5 → 455.5 (IMPROVEMENT) | **APPROVED** |
| `04-trees-and-graphs/01-tree-height.clj` | 0.020 → 0.020 (OK) | 0.020 → 0.020 (OK) | 1908.0 → 2224.0 (OK) | 2618.5 → 456.5 (IMPROVEMENT) | **APPROVED** |
| `04-trees-and-graphs/02-bst-search.clj` | 0.020 → 0.010 (OK) | 0.015 → 0.010 (OK) | 1754.0 → 2196.0 (OK) | 2625.5 → 458.0 (IMPROVEMENT) | **APPROVED** |
| `04-trees-and-graphs/03-level-sums.clj` | 0.020 → 0.010 (OK) | 0.015 → 0.010 (OK) | 1836.0 → 2174.0 (OK) | 2623.5 → 456.5 (IMPROVEMENT) | **APPROVED** |
| `04-trees-and-graphs/04-balanced-tree.clj` | 0.020 → 0.020 (OK) | 0.020 → 0.020 (OK) | 1802.0 → 2222.0 (OK) | 2623.5 → 457.0 (IMPROVEMENT) | **APPROVED** |
| `04-trees-and-graphs/05-graph-reachability.clj` | 0.090 → 0.050 (IMPROVEMENT) | 0.090 → 0.040 (IMPROVEMENT) | 5160.0 → 5312.0 (OK) | 2620.0 → 455.0 (IMPROVEMENT) | **APPROVED** |
| `04-trees-and-graphs/06-connected-components.clj` | 0.100 → 0.060 (IMPROVEMENT) | 0.100 → 0.060 (IMPROVEMENT) | 6046.0 → 5302.0 (IMPROVEMENT) | 2624.5 → 456.5 (IMPROVEMENT) | **APPROVED** |
| `05-bit-manipulation/01-popcount.clj` | 0.095 → 0.070 (IMPROVEMENT) | 0.090 → 0.070 (OK) | 1882.0 → 2234.0 (OK) | 2630.5 → 455.5 (IMPROVEMENT) | **APPROVED** |
| `05-bit-manipulation/02-bit-parity.clj` | 0.220 → 0.150 (IMPROVEMENT) | 0.220 → 0.150 (IMPROVEMENT) | 1754.0 → 2226.0 (OK) | 2622.0 → 454.5 (IMPROVEMENT) | **APPROVED** |
| `05-bit-manipulation/03-hamming-distance.clj` | 0.080 → 0.060 (IMPROVEMENT) | 0.080 → 0.060 (IMPROVEMENT) | 1832.0 → 2206.0 (OK) | 2614.0 → 454.0 (IMPROVEMENT) | **APPROVED** |
| `05-bit-manipulation/04-reverse-low-bits.clj` | 0.040 → 0.030 (OK) | 0.040 → 0.030 (OK) | 1844.0 → 2204.0 (OK) | 2615.0 → 455.5 (IMPROVEMENT) | **APPROVED** |
| `05-bit-manipulation/05-power-of-two.clj` | 0.150 → 0.140 (OK) | 0.150 → 0.140 (OK) | 1824.0 → 2234.0 (OK) | 2615.5 → 456.0 (IMPROVEMENT) | **APPROVED** |
| `05-bit-manipulation/06-insert-bit-field.clj` | 0.020 → 0.020 (OK) | 0.020 → 0.020 (OK) | 1822.0 → 2212.0 (OK) | 2614.5 → 455.5 (IMPROVEMENT) | **APPROVED** |
| `06-math-and-logic/01-euclidean-gcd.clj` | 0.130 → 0.130 (OK) | 0.120 → 0.130 (OK) | 1750.0 → 2236.0 (OK) | 2622.5 → 453.5 (IMPROVEMENT) | **APPROVED** |
| `06-math-and-logic/02-least-common-multiple.clj` | 0.050 → 0.060 (OK) | 0.050 → 0.060 (OK) | 1908.0 → 2228.0 (OK) | 2618.5 → 454.0 (IMPROVEMENT) | **APPROVED** |
| `06-math-and-logic/03-prime-count.clj` | 0.030 → 0.030 (OK) | 0.030 → 0.030 (OK) | 1908.0 → 2222.0 (OK) | 2614.0 → 455.0 (IMPROVEMENT) | **APPROVED** |
| `06-math-and-logic/04-factorial-trailing-zeros.clj` | 0.040 → 0.040 (OK) | 0.040 → 0.040 (OK) | 1886.0 → 2224.0 (OK) | 2617.0 → 456.0 (IMPROVEMENT) | **APPROVED** |
| `06-math-and-logic/05-integer-square-root.clj` | 0.170 → 0.150 (IMPROVEMENT) | 0.170 → 0.150 (IMPROVEMENT) | 1800.0 → 2198.0 (OK) | 2621.0 → 455.5 (IMPROVEMENT) | **APPROVED** |
| `06-math-and-logic/06-modular-power.clj` | 0.090 → 0.090 (OK) | 0.090 → 0.090 (OK) | 1764.0 → 2216.0 (OK) | 2619.0 → 456.0 (IMPROVEMENT) | **APPROVED** |
| `07-object-oriented-design/01-point-record.clj` | 0.010 → 0.010 (OK) | 0.000 → 0.010 (OK) | 5928.0 → 5294.0 (IMPROVEMENT) | 2617.5 → 455.5 (IMPROVEMENT) | **APPROVED** |
| `07-object-oriented-design/02-shape-protocol.clj` | 0.010 → 0.010 (OK) | 0.010 → 0.010 (OK) | 5986.0 → 5250.0 (IMPROVEMENT) | 2614.0 → 456.5 (IMPROVEMENT) | **APPROVED** |
| `07-object-oriented-design/03-payroll-protocol.clj` | 0.010 → 0.010 (OK) | 0.010 → 0.010 (OK) | 1838.0 → 2218.0 (OK) | 2625.0 → 456.0 (IMPROVEMENT) | **APPROVED** |
| `07-object-oriented-design/04-card-records.clj` | 0.030 → 0.030 (OK) | 0.030 → 0.030 (OK) | 1882.0 → 2202.0 (OK) | 2628.0 → 456.5 (IMPROVEMENT) | **APPROVED** |
| `07-object-oriented-design/05-file-tree-protocol.clj` | 0.020 → 0.020 (OK) | 0.020 → 0.020 (OK) | 5420.0 → 5230.0 (OK) | 2616.5 → 456.0 (IMPROVEMENT) | **APPROVED** |
| `07-object-oriented-design/06-record-updates.clj` | 0.060 → 0.060 (OK) | 0.060 → 0.060 (OK) | 5928.0 → 5244.0 (IMPROVEMENT) | 2632.5 → 456.5 (IMPROVEMENT) | **APPROVED** |
| `08-recursion-and-dp/01-fibonacci.clj` | 0.050 → 0.050 (OK) | 0.050 → 0.050 (OK) | 1858.0 → 2228.0 (OK) | 2624.5 → 455.5 (IMPROVEMENT) | **APPROVED** |
| `08-recursion-and-dp/02-staircase-ways.clj` | 0.020 → 0.020 (OK) | 0.020 → 0.020 (OK) | 1804.0 → 2214.0 (OK) | 2634.0 → 455.5 (IMPROVEMENT) | **APPROVED** |
| `08-recursion-and-dp/03-grid-paths.clj` | 0.070 → 0.070 (OK) | 0.070 → 0.070 (OK) | 5856.0 → 5282.0 (IMPROVEMENT) | 2617.5 → 456.5 (IMPROVEMENT) | **APPROVED** |
| `08-recursion-and-dp/04-coin-change.clj` | 0.100 → 0.090 (OK) | 0.100 → 0.090 (OK) | 5954.0 → 5278.0 (IMPROVEMENT) | 2622.5 → 456.0 (IMPROVEMENT) | **APPROVED** |
| `08-recursion-and-dp/05-longest-increasing-subsequence.clj` | 0.020 → 0.020 (OK) | 0.020 → 0.020 (OK) | 5944.0 → 5232.0 (IMPROVEMENT) | 2628.5 → 457.0 (IMPROVEMENT) | **APPROVED** |
| `08-recursion-and-dp/06-subset-sum.clj` | 0.080 → 0.075 (OK) | 0.080 → 0.070 (OK) | 5908.0 → 5336.0 (IMPROVEMENT) | 2621.5 → 459.0 (IMPROVEMENT) | **APPROVED** |
| `09-sorting-and-searching/01-binary-search.clj` | 0.090 → 0.080 (OK) | 0.090 → 0.080 (OK) | 1796.0 → 2196.0 (OK) | 2627.5 → 455.5 (IMPROVEMENT) | **APPROVED** |
| `09-sorting-and-searching/02-insertion-sort.clj` | 0.030 → 0.030 (OK) | 0.030 → 0.030 (OK) | 4904.0 → 5310.0 (OK) | 2624.0 → 456.5 (IMPROVEMENT) | **APPROVED** |
| `09-sorting-and-searching/03-bubble-sort-vector.clj` | 0.040 → 0.040 (OK) | 0.040 → 0.040 (OK) | 5988.0 → 5228.0 (IMPROVEMENT) | 2632.5 → 456.0 (IMPROVEMENT) | **APPROVED** |
| `09-sorting-and-searching/04-merge-sorted-vectors.clj` | 0.030 → 0.030 (OK) | 0.025 → 0.030 (OK) | 5836.0 → 5286.0 (IMPROVEMENT) | 2626.0 → 457.0 (IMPROVEMENT) | **APPROVED** |
| `09-sorting-and-searching/05-rotated-search.clj` | 0.080 → 0.075 (OK) | 0.080 → 0.070 (OK) | 1878.0 → 2244.0 (OK) | 2631.5 → 457.0 (IMPROVEMENT) | **APPROVED** |
| `09-sorting-and-searching/06-frequency-table.clj` | 0.050 → 0.040 (OK) | 0.050 → 0.040 (OK) | 6000.0 → 5248.0 (IMPROVEMENT) | 2621.5 → 457.5 (IMPROVEMENT) | **APPROVED** |
| `10-moderate-problems/01-maximum-subarray.clj` | 0.020 → 0.020 (OK) | 0.020 → 0.020 (OK) | 1832.0 → 2174.0 (OK) | 2620.0 → 457.5 (IMPROVEMENT) | **APPROVED** |
| `10-moderate-problems/02-pair-sum-count.clj` | 0.050 → 0.050 (OK) | 0.050 → 0.050 (OK) | 1874.0 → 2192.0 (OK) | 2622.5 → 456.5 (IMPROVEMENT) | **APPROVED** |
| `10-moderate-problems/03-mastermind-score.clj` | 0.080 → 0.060 (IMPROVEMENT) | 0.070 → 0.060 (OK) | 5852.0 → 5186.0 (IMPROVEMENT) | 2633.5 → 458.0 (IMPROVEMENT) | **APPROVED** |
| `10-moderate-problems/04-peak-population.clj` | 0.200 → 0.200 (OK) | 0.200 → 0.200 (OK) | 5818.0 → 5240.0 (IMPROVEMENT) | 2620.0 → 456.0 (IMPROVEMENT) | **APPROVED** |
| `10-moderate-problems/05-arithmetic-swap.clj` | 0.030 → 0.030 (OK) | 0.030 → 0.020 (OK) | 1842.0 → 2204.0 (OK) | 2622.5 → 455.0 (IMPROVEMENT) | **APPROVED** |
| `10-moderate-problems/06-board-lengths.clj` | 0.120 → 0.120 (OK) | 0.115 → 0.120 (OK) | 5928.0 → 5260.0 (IMPROVEMENT) | 2621.5 → 456.0 (IMPROVEMENT) | **APPROVED** |

## Cormen/CLRS

| Program | Wall prod → candidate | CPU prod → candidate | RSS prod → candidate | Compile prod → candidate | Verdict |
|---|---:|---:|---:|---:|---|
| `01-foundations-and-divide-conquer/01-binary-exponentiation.clj` | 0.020 → 0.020 (OK) | 0.020 → 0.020 (OK) | 1844.0 → 2236.0 (OK) | 2625.5 → 456.0 (IMPROVEMENT) | **APPROVED** |
| `01-foundations-and-divide-conquer/02-horner-polynomial.clj` | 0.040 → 0.040 (OK) | 0.040 → 0.040 (OK) | 1860.0 → 2202.0 (OK) | 2619.5 → 455.0 (IMPROVEMENT) | **APPROVED** |
| `01-foundations-and-divide-conquer/03-prefix-range-sums.clj` | 0.040 → 0.030 (OK) | 0.030 → 0.030 (OK) | 6036.0 → 5288.0 (IMPROVEMENT) | 2635.0 → 456.0 (IMPROVEMENT) | **APPROVED** |
| `01-foundations-and-divide-conquer/04-iterative-binary-search.clj` | 0.090 → 0.080 (OK) | 0.080 → 0.080 (OK) | 1786.0 → 2222.0 (OK) | 2621.5 → 457.5 (IMPROVEMENT) | **APPROVED** |
| `01-foundations-and-divide-conquer/05-maximum-subarray-divide.clj` | 0.300 → 0.300 (OK) | 0.295 → 0.295 (OK) | 4910.0 → 5242.0 (OK) | 2629.0 → 457.5 (IMPROVEMENT) | **APPROVED** |
| `02-sorting-and-order-statistics/01-insertion-sort.clj` | 0.220 → 0.210 (OK) | 0.210 → 0.210 (OK) | 5942.0 → 5282.0 (IMPROVEMENT) | 2633.0 → 457.0 (IMPROVEMENT) | **APPROVED** |
| `02-sorting-and-order-statistics/02-selection-sort.clj` | 0.150 → 0.140 (OK) | 0.150 → 0.140 (OK) | 5826.0 → 5296.0 (IMPROVEMENT) | 2622.0 → 457.5 (IMPROVEMENT) | **APPROVED** |
| `02-sorting-and-order-statistics/03-counting-sort.clj` | 0.105 → 0.100 (OK) | 0.100 → 0.100 (OK) | 5994.0 → 5300.0 (IMPROVEMENT) | 2625.5 → 457.5 (IMPROVEMENT) | **APPROVED** |
| `02-sorting-and-order-statistics/04-merge-sort.clj` | 0.465 → 0.435 (OK) | 0.465 → 0.430 (OK) | 5960.0 → 5232.0 (IMPROVEMENT) | 2627.5 → 459.0 (IMPROVEMENT) | **APPROVED** |
| `02-sorting-and-order-statistics/05-quickselect.clj` | 0.660 → 0.500 (IMPROVEMENT) | 0.660 → 0.500 (IMPROVEMENT) | 5052.0 → 5184.0 (OK) | 2617.0 → 458.0 (IMPROVEMENT) | **APPROVED** |
| `03-data-structures/01-build-max-heap.clj` | 0.120 → 0.110 (OK) | 0.120 → 0.110 (OK) | 6044.0 → 5290.0 (IMPROVEMENT) | 2621.5 → 458.5 (IMPROVEMENT) | **APPROVED** |
| `03-data-structures/02-disjoint-set-union.clj` | 0.300 → 0.280 (OK) | 0.300 → 0.280 (OK) | 5866.0 → 5220.0 (IMPROVEMENT) | 2622.0 → 458.5 (IMPROVEMENT) | **APPROVED** |
| `03-data-structures/03-chained-hash-table.clj` | 0.220 → 0.220 (OK) | 0.210 → 0.215 (OK) | 5952.0 → 5288.0 (IMPROVEMENT) | 2620.0 → 456.5 (IMPROVEMENT) | **APPROVED** |
| `03-data-structures/04-circular-queue.clj` | 0.110 → 0.100 (OK) | 0.105 → 0.100 (OK) | 5888.0 → 5294.0 (IMPROVEMENT) | 2625.0 → 456.0 (IMPROVEMENT) | **APPROVED** |
| `03-data-structures/05-binary-search-tree.clj` | 0.300 → 0.310 (OK) | 0.300 → 0.310 (OK) | 5962.0 → 5248.0 (IMPROVEMENT) | 2626.0 → 459.0 (IMPROVEMENT) | **APPROVED** |
| `04-dynamic-programming-and-greedy/01-rod-cutting.clj` | 0.290 → 0.280 (OK) | 0.280 → 0.280 (OK) | 6052.0 → 5190.0 (IMPROVEMENT) | 2620.5 → 456.5 (IMPROVEMENT) | **APPROVED** |
| `04-dynamic-programming-and-greedy/02-matrix-chain-order.clj` | 0.370 → 0.350 (OK) | 0.360 → 0.350 (OK) | 5832.0 → 5284.0 (IMPROVEMENT) | 2619.0 → 458.5 (IMPROVEMENT) | **APPROVED** |
| `04-dynamic-programming-and-greedy/03-longest-common-subsequence.clj` | 1.100 → 1.050 (OK) | 1.100 → 1.050 (OK) | 5928.0 → 5264.0 (IMPROVEMENT) | 2633.5 → 459.0 (IMPROVEMENT) | **APPROVED** |
| `04-dynamic-programming-and-greedy/04-zero-one-knapsack.clj` | 0.320 → 0.250 (IMPROVEMENT) | 0.320 → 0.250 (IMPROVEMENT) | 5824.0 → 5202.0 (IMPROVEMENT) | 2613.5 → 457.0 (IMPROVEMENT) | **APPROVED** |
| `04-dynamic-programming-and-greedy/05-activity-selection.clj` | 0.030 → 0.030 (OK) | 0.030 → 0.030 (OK) | 1774.0 → 2180.0 (OK) | 2623.0 → 456.0 (IMPROVEMENT) | **APPROVED** |
| `05-graph-algorithms/01-breadth-first-search.clj` | 0.280 → 0.260 (OK) | 0.280 → 0.260 (OK) | 5946.0 → 5296.0 (IMPROVEMENT) | 2624.5 → 459.5 (IMPROVEMENT) | **APPROVED** |
| `05-graph-algorithms/02-depth-first-search.clj` | 0.250 → 0.240 (OK) | 0.250 → 0.240 (OK) | 5948.0 → 5330.0 (IMPROVEMENT) | 2629.5 → 457.0 (IMPROVEMENT) | **APPROVED** |
| `05-graph-algorithms/03-topological-sort.clj` | 0.430 → 0.400 (OK) | 0.425 → 0.400 (OK) | 5928.0 → 5286.0 (IMPROVEMENT) | 2630.0 → 460.5 (IMPROVEMENT) | **APPROVED** |
| `05-graph-algorithms/04-bellman-ford.clj` | 0.220 → 0.220 (OK) | 0.220 → 0.220 (OK) | 5828.0 → 5180.0 (IMPROVEMENT) | 2625.0 → 457.5 (IMPROVEMENT) | **APPROVED** |
| `05-graph-algorithms/05-floyd-warshall.clj` | 0.290 → 0.280 (OK) | 0.280 → 0.280 (OK) | 5954.0 → 5254.0 (IMPROVEMENT) | 2631.5 → 458.0 (IMPROVEMENT) | **APPROVED** |
| `06-number-theory-and-string-matching/01-extended-euclid.clj` | 0.310 → 0.300 (OK) | 0.310 → 0.300 (OK) | 5832.0 → 5280.0 (IMPROVEMENT) | 2633.0 → 456.0 (IMPROVEMENT) | **APPROVED** |
| `06-number-theory-and-string-matching/02-sieve-of-eratosthenes.clj` | 1.885 → 1.800 (OK) | 1.880 → 1.800 (OK) | 5828.0 → 5248.0 (IMPROVEMENT) | 2620.0 → 457.5 (IMPROVEMENT) | **APPROVED** |
| `06-number-theory-and-string-matching/03-naive-string-matching.clj` | 0.220 → 0.210 (OK) | 0.220 → 0.210 (OK) | 1832.0 → 2208.0 (OK) | 2620.0 → 456.5 (IMPROVEMENT) | **APPROVED** |
| `06-number-theory-and-string-matching/04-rabin-karp.clj` | 0.150 → 0.150 (OK) | 0.150 → 0.150 (OK) | 1794.0 → 2192.0 (OK) | 2622.5 → 459.5 (IMPROVEMENT) | **APPROVED** |
| `06-number-theory-and-string-matching/05-knuth-morris-pratt.clj` | 0.070 → 0.070 (OK) | 0.070 → 0.070 (OK) | 5952.0 → 5158.0 (IMPROVEMENT) | 2620.0 → 459.0 (IMPROVEMENT) | **APPROVED** |

## Exercism

| Program | Wall prod → candidate | CPU prod → candidate | RSS prod → candidate | Compile prod → candidate | Verdict |
|---|---:|---:|---:|---:|---|
| `01-practice/01-accumulate.clj` | 0.415 → 0.390 (OK) | 0.410 → 0.390 (OK) | 5970.0 → 5258.0 (IMPROVEMENT) | 2620.5 → 456.0 (IMPROVEMENT) | **APPROVED** |
| `01-practice/02-binary-search.clj` | 0.210 → 0.190 (OK) | 0.210 → 0.190 (OK) | 1902.0 → 2258.0 (OK) | 2630.5 → 457.0 (IMPROVEMENT) | **APPROVED** |
| `01-practice/03-hello-world.clj` | 0.340 → 0.330 (OK) | 0.340 → 0.330 (OK) | 5952.0 → 5290.0 (IMPROVEMENT) | 2619.5 → 453.5 (IMPROVEMENT) | **APPROVED** |
| `01-practice/04-knapsack.clj` | 0.540 → 0.425 (IMPROVEMENT) | 0.540 → 0.420 (IMPROVEMENT) | 4974.0 → 5246.0 (OK) | 2633.5 → 456.5 (IMPROVEMENT) | **APPROVED** |
| `01-practice/05-prime-factors.clj` | 4.770 → 3.470 (IMPROVEMENT) | 4.760 → 3.465 (IMPROVEMENT) | 5800.0 → 5158.0 (IMPROVEMENT) | 2620.0 → 456.0 (IMPROVEMENT) | **APPROVED** |
| `01-practice/06-square-root.clj` | 0.180 → 0.170 (OK) | 0.180 → 0.170 (OK) | 1832.0 → 2230.0 (OK) | 2610.5 → 456.0 (IMPROVEMENT) | **APPROVED** |
| `01-practice/07-two-fer.clj` | 0.500 → 0.450 (OK) | 0.495 → 0.450 (OK) | 5928.0 → 5278.0 (IMPROVEMENT) | 2631.0 → 454.0 (IMPROVEMENT) | **APPROVED** |
| `02-concept/01-annalyns-infiltration.clj` | 2.130 → 2.085 (OK) | 2.130 → 2.085 (OK) | 1786.0 → 2190.0 (OK) | 2620.0 → 456.0 (IMPROVEMENT) | **APPROVED** |

## HTTP by concurrency and metric

Each row uses the native production and candidate medians and the metric-specific bounds in `scripts/pre-release-check.py`.

### 1 connection

| Metric | Production | Candidate | Verdict |
|---|---:|---:|---|
| Throughput (req/s) | 54739.353 | 54884.627 | OK |
| P99 (ms) | 0.166 | 0.104 | OK |

### 8 connections

| Metric | Production | Candidate | Verdict |
|---|---:|---:|---|
| Throughput (req/s) | 135396.070 | 136398.557 | OK |
| P99 (ms) | 0.284 | 0.232 | OK |

### 32 connections

| Metric | Production | Candidate | Verdict |
|---|---:|---:|---|
| Throughput (req/s) | 136445.415 | 136374.419 | OK |
| P99 (ms) | 0.507 | 0.423 | IMPROVEMENT |
| CPU/request (µs) | 7.323 | 7.328 | OK |
| Anonymous peak (MiB) | 4.348 | 3.492 | IMPROVEMENT |
| Idle RSS (MiB) | 4.605 | 4.832 | OK |
| startup (ms) | 37.000 | 38.000 | OK |

### 128 connections

| Metric | Production | Candidate | Verdict |
|---|---:|---:|---|
| Throughput (req/s) | 134443.632 | 134685.700 | OK |
| P99 (ms) | 1.240 | 1.160 | OK |

**Individual result:** 98 programs evaluated, zero regressions. Every Native/JVM checksum matched.
