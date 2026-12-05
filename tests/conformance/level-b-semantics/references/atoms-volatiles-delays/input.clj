(ns b.references-atoms-volatiles-delays)

(defn -main []
  (let [a (atom 1)]
    (println @a (swap! a inc) (swap! a + 10) (swap! a + 1 2 3) (reset! a 5) (deref a))
    (println (compare-and-set! a 5 7) (compare-and-set! a 5 9) @a))
  (let [v (volatile! [])]
    (vswap! v conj :x)
    (vswap! v conj :y)
    (println @v (vreset! v 0) @v (volatile? v) (volatile? 1)))
  (let [d (delay (println "computing") 42)]
    (println (delay? d) (realized? d))
    (println @d @d (force d) (realized? d) (force 7)))
  (let [calls (atom 0)
        slow (fn [x] (swap! calls inc) (* x x))
        fast (memoize slow)]
    (println (fast 3) (fast 3) (fast 4) @calls))
  (println (meta [1 2]) (with-meta [1] {:a 1})))
(-main)
