(defn comparison
  "Reports the natural comparison result or the JVM's cast message."
  [a b]
  (try [(compare a b)]
       (catch ClassCastException e [:cast (.getMessage e)])))

(let [values [1 "a" :k 'k [1] '(1) nil true \a]]
  (doseq [a values b values]
    (prn (comparison a b))))
(prn (comparison [[1]] [["a"]]))
(prn (comparison '(1) '(2)))
(doseq [attempt [(fn [] (sort [1 "a"]))
                 (fn [] (sort-by identity [1 "a"]))
                 (fn [] (sorted-map 1 :a "a" :b))
                 (fn [] (sorted-set 1 "a"))]]
  (prn (try (attempt) :ok (catch ClassCastException _ :cast))))
