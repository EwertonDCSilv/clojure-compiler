(ns native-iterator (:import [java.util ArrayList Iterator NoSuchElementException]))
(defn walk [source]
  (let [it (.iterator source)]
    (prn (instance? Iterator it) (vec (iterator-seq it)) (.hasNext it))
    (prn (try (.next it) (catch NoSuchElementException _ :exhausted)))))
(doseq [coll [[1 2] '(1 2) (seq [1 2]) (sorted-set 1 2)
              (sorted-map 1 :a 2 :b) (ArrayList. [1 2]) (eduction (map inc) [0 1])]]
  (walk coll))
(prn (try (.remove (.iterator [1])) (catch UnsupportedOperationException _ :unsupported)))
(prn (try (.iterator "abc") (catch IllegalArgumentException _ :unsupported)))
