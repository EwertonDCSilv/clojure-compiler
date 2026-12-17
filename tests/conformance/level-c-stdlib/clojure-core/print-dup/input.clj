;; print-dup writes a form the reader can evaluate back; most values print as pr.
(doseq [x [1 2.5 "a\"b" :k 'sym nil true \c [1 "a"] '(1 2) #{1} [1 {:a 1}]]]
  (print-dup x *out*)
  (println))
;; Maps and sorted collections print as #=(Class/create ...), recursively for map entries.
(doseq [x [{:a 1} {:a 1 :b "x"} {:a {:b 1}} {:a [1 2]} (sorted-map 2 "b" 1 "a") (sorted-set 2 1)]]
  (print-dup x *out*)
  (println))
;; A Byte prints as a constructor call.
(print-dup (byte 7) *out*)
(println)
;; A method defined for a record class takes precedence.
(defrecord P [x])
(defmethod print-dup P [p w] (.write w (str "#P " (:x p))))
(print-dup (->P 3) *out*)
(println)
;; print-dup writes to the current *out*, also when it is rebound.
(prn (with-out-str (print-dup {:k "v"} *out*)))
