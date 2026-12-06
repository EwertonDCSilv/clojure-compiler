(ns e.java-string-builder)

;; After clj-commons.pretty-impl/padding: sized builder, appended in a loop
;; (`loop` stands in for upstream `dotimes`, not yet native: #349).
(defn padding [x]
  (when (pos? x)
    (let [sb (StringBuilder. (int x))]
      (loop [i 0]
        (when (< i x)
          (.append sb " ")
          (recur (inc i))))
      (.toString sb))))

;; After clj-commons.format.table/make-bar: grows while shorter than the width
;; (`loop` stands in for upstream `while`).
(defn make-bar [width s]
  (let [b (StringBuilder. (int width))]
    (loop []
      (when (< (.length b) width)
        (.append b s)
        (recur)))
    (.toString b)))

;; clj-commons.format.exceptions/demangle: appends strings and chars.
(defn demangle [s]
  (let [n (.length s)
        result (StringBuilder. n)]
    (loop [i 0]
      (cond
        (>= i n) (.toString result)
        (= \_ (.charAt s i)) (do (.append result "-") (recur (inc i)))
        :else (do (.append result (.charAt s i)) (recur (inc i)))))))

;; io.pedestal.http.route: `.append` returns the builder, `str` reads it.
(defn split-query [s]
  (loop [i 0 parts [] b (StringBuilder.)]
    (if (= i (count s))
      (conj parts (str b))
      (let [c (.charAt s i)]
        (if (= \& c)
          (recur (inc i) (conj parts (str b)) (StringBuilder.))
          (recur (inc i) parts (.append b c)))))))

(defn append-value [sb x]
  (.append sb x))

(defn -main []
  (println (= "   " (padding 3)) (padding 0) (make-bar 5 "=-") (demangle "a_b_c")
           (split-query "a=1&b=2&&c"))
  (let [sb (StringBuilder. "é")]
    (doseq [x [42 :k 1.5 true [1 :a] \z {:a 1} (list 1 2)]]
      (append-value sb x))
    (append-value sb nil)
    (println (.toString sb) (.length sb) (= (str sb) (.toString sb)) (str "x" sb)))
  (let [sb (StringBuilder.)]
    (.append sb "😀")
    (println (.length sb))
    (.append sb (.charAt "😀" 0))
    (.append sb (.charAt "😀" 1))
    (println (.length sb) (= (str sb) "😀😀") (count (str sb)) (.length (.toString sb))))
  (let [a (StringBuilder.) b (StringBuilder. 100) c (StringBuilder. "abc")]
    (println (.capacity a) (.capacity b) (.capacity c))
    (.append a "0123456789abcdefg")
    (println (.capacity a) (.length a))
    (.append a "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxx")
    (println (.capacity a) (.length a)))
  (let [sb (StringBuilder.)
        alias (.append sb "x")]
    ;; `.append` returns the receiver itself: mutating the result mutates `sb`
    ;; (stands in for `identical?`, not yet native: #349).
    (.append alias "w")
    (println (= "xw" (str sb)) (-> sb (.append "y") (.append "z") str)
             (= "" (str (StringBuilder.))) (.toString "plain"))))
(-main)
