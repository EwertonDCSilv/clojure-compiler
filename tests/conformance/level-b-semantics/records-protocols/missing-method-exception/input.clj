;; Calling a protocol method on a value without an implementation throws the
;; JVM's catchable IllegalArgumentException instead of ending the process (#1057).
(defprotocol Greet
  (hello [x])
  (pair [x y]))

(extend-type String
  Greet
  (hello [s] (str "hello " s)))

(defn outcome [f]
  (try
    (f)
    (catch IllegalArgumentException e
      [:iae (ex-message e)])))

(prn (hello "ana"))
(prn (outcome #(hello 42)))
(prn (outcome #(hello nil)))
(prn (outcome #(hello :k)))
(prn (outcome #(pair "a" 1)))
(prn (try (hello 1) (catch Exception _ :exception)))
(prn (try (hello 1) (catch Throwable _ :throwable)))
(prn :depois)
