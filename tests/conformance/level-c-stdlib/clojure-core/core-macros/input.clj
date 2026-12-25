(ns core-macros)

;; as->: the name is rebound to each step's value; with no forms it is the value.
(prn (as-> 1 x (inc x) (* x 2)))
(prn (as-> {:a 1} m (assoc m :b 2) (count m)))
(prn (as-> 5 n))

;; when-first: binds the first item of a non-empty seq.
(prn (when-first [a [1 2]] a))
(prn (when-first [a []] :never))
(prn (when-first [a nil] :never))
(prn (when-first [[k v] {:x 1}] [v k]))

;; lazy-cat: each collection is evaluated only when the items before it run out.
(def evaluated (atom []))
(def joined (lazy-cat (do (swap! evaluated conj :first) [1 2])
                      (do (swap! evaluated conj :second) [3])))
(prn @evaluated)
(prn (first joined) @evaluated)
(prn (vec joined) @evaluated)
(prn (take 5 (lazy-cat [:a] (range))))

;; time: prints the elapsed milliseconds and returns the value.
(def timed (with-out-str (prn (time (+ 1 2)))))
(prn (= "\"Elapsed time: " (subs timed 0 15)))
(prn (= " msecs\"\n3\n" (subs timed (- (count timed) 10))))

;; memfn: a function calling a method on its first argument.
(prn (map (memfn toUpperCase) ["ab" "cd"]))
(prn ((memfn substring start end) "clojure" 1 4))

;; with-redefs: temporary roots, restored after the body, even on a throw.
(def limit 10)
(def greet (fn [who] (str "hello " who)))
(defn read-limit [] limit)
(prn (with-redefs [limit 20 greet (fn [who] (str "hi " who))]
       [(read-limit) (greet "ana")]))
(prn [(read-limit) (greet "ana")])
(prn (try (with-redefs [limit 30] (throw (ex-info "boom" {:seen (read-limit)})))
          (catch clojure.lang.ExceptionInfo e [(ex-data e) (read-limit)])))
(prn (with-redefs-fn {#'limit 40} (fn [] (read-limit))))
(prn (read-limit))

;; locking: evaluates the lock once and returns the body's value.
(def lock-calls (atom 0))
(prn (locking (do (swap! lock-calls inc) :lock) (+ 1 2) (* 2 3)))
(prn @lock-calls)

;; areduce and amap: index loops over an array.
(def numbers (object-array [1 2 3 4]))
(prn (areduce numbers i total 0 (+ total (aget numbers i))))
(prn (areduce numbers i best nil (if best (max best (aget numbers i)) (aget numbers i))))
(prn (vec (amap numbers i doubled (* 2 (aget numbers i)))))
(prn (vec numbers))
(prn (areduce (object-array 0) i total :empty total))
(def octets (byte-array [1 2 3]))
(prn (areduce octets i total 0 (+ total (aget octets i))))
