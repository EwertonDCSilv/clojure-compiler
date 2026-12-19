(ns control-flow.case-star)

;; Each `case*` below is the exact expansion the Clojure 1.12.5 `case` macro emits.
(defn int-tests [x]
  (let [g x] (case* g 0 0 :d {1 [1 :a], 2 [2 :b], 100 [100 :c]} :compact :int)))
(prn (mapv int-tests [1 2 100 3 :k 1.0]))

(defn sparse [x]
  (let [g x] (case* g 0 1 :d {0 [1000000 :b], 1 [1 :a]} :compact :int)))
(prn (mapv sparse [1 1000000 0 2]))

(defn kws [x]
  (let [g x] (case* g 0 0 3 {1013910508 [:b 2], 1013910569 [:a 1]} :compact :hash-identity nil)))
(prn (mapv kws [:a :b :c "a"]))

(defn equiv [x]
  (let [g x] (case* g 0 0 3 {97 ["a" 1], 994 [[1 2] 2]} :compact :hash-equiv nil)))
(prn (mapv equiv ["a" [1 2] '(1 2) "b"]))
