(ns c.metadata-sets-and-seqs)

(defn show
  "Prints the metadata, sorted elements and count of collection `c`."
  [label c]
  (println label (meta c) (sort c) (count c)))

(defn -main []
  (let [small (with-meta #{3 1 2} {:m :small})
        big (with-meta (set (range 20)) {:m :big})
        sorted (with-meta (sorted-set 3 1 2) {:m :sorted})
        lazy (with-meta (map inc [1 2 3]) {:m :lazy})
        varied (vary-meta #{1} assoc :n 1)]
    (show "small" small)
    (show "big" big)
    (println "sorted" (meta sorted) sorted)
    (println "lazy" (meta lazy) lazy (seq? lazy))
    (println "varied" (meta varied) varied)
    (println "conj" (meta (conj small 4)) (meta (conj big 99)) (meta (conj sorted 0)) (conj sorted 0))
    (println "into" (meta (into small [7 8])) (meta (into sorted [9])))
    (println "equal" (= small #{1 2 3}) (= #{1 2 3} small)
             (= sorted (sorted-set 1 2 3)) (= lazy [2 3 4]))
    (println "member" (contains? small 2) (small 3) (get big 19) (sorted 2) (contains? small 9))
    (println "nil-meta" (meta (with-meta small nil)) (meta (with-meta sorted nil)))
    (println "iterate" (meta (with-meta (iterate inc 0) {:m :it})) (take 3 (with-meta (iterate inc 0) {:m :it})))))
(-main)
