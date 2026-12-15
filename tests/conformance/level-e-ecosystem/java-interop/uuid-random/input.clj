(ns conformance.uuid-random
  (:import [java.util UUID]))

;; Random UUIDs differ per run, so only their properties are printed.
(defn properties [u]
  (let [s (str u)]
    {:uuid? (uuid? u)
     :length (count s)
     :dashes (mapv #(nth s %) [8 13 18 23])
     :version (nth s 14)
     :variant (contains? #{\8 \9 \a \b} (nth s 19))
     :lower-hex (every? #(contains? (set "0123456789abcdef-") %) s)}))

(let [a (UUID/randomUUID)
      b (java.util.UUID/randomUUID)]
  (prn (properties a))
  (prn (properties b))
  (prn (not= a b))
  (prn (= a a))
  (prn (= a (UUID/randomUUID)))
  (prn (count (set (map (fn [_] (str (UUID/randomUUID))) (range 64))))))
