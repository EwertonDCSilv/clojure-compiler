(ns sequence-generators)

(prn (vec (take 4 (range))) (vec (take 4 (drop 2 (range)))) (vec (range 3)))

(let [calls (atom 0)
      xs (repeatedly #(swap! calls inc))]
  (prn @calls (vec (take 0 xs)) @calls)
  (prn (first xs) (first xs) @calls)
  (prn (vec (take 3 xs)) @calls))

(let [calls (atom 0)
      ys (repeatedly 2 #(swap! calls inc))]
  (prn @calls (vec ys) @calls (vec (repeatedly -2 #(swap! calls inc))) @calls))
