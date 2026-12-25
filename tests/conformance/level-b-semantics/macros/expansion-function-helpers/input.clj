(ns macros.expansion-function-helpers)

;; Each macro builds or transforms with a higher-order clojure.core function
;; while it expands, in the build-time interpreter, and quotes the result
;; (#1072).

(defmacro partials []
  (list 'quote
        [((partial + 1) 2) ((partial +) 2 3) ((partial str "a" "b") "c" "d") ((partial vector) )
         ((clojure.core/partial list 1 2 3 4) 5)]))

(defmacro compositions []
  (list 'quote
        [((comp inc inc) 1) ((comp) 7) ((comp str) 8) ((comp str inc +) 1 2)
         ((comp first rest) [1 2 3]) ((clojure.core/comp - *) 2 3 4)]))

(defmacro complements []
  (list 'quote
        [((complement odd?) 1) ((complement odd?) 2) ((complement nil?) nil)
         ((complement =) 1 2) ((complement (fn [] false))) ((clojure.core/complement empty?) [1])]))

(defmacro indexed []
  (list 'quote
        [(vec (map-indexed vector [:a :b])) (map-indexed (fn [i x] (* i x)) [5 6 7])
         (map-indexed vector nil) (clojure.core/map-indexed list '(x))]))

(defmacro filtering []
  (list 'quote
        [(filterv odd? [1 2 3]) (filterv odd? nil) (filterv keyword? '(:a 1 :b))
         (vec (drop-while odd? [1 2])) (drop-while odd? [1 3 5]) (drop-while neg? [1 -1])
         (drop-while odd? nil) (clojure.core/filterv some? [nil 1])
         (clojure.core/drop-while #(< % 3) [1 2 3 4])]))

(defmacro stepping []
  (list 'quote
        [(vec (take-nth 2 [1 2 3])) (take-nth 3 (range 10)) (take-nth 1 [:a :b]) (take-nth 2 nil)
         (ffirst [[1]]) (ffirst [[]]) (ffirst nil) (ffirst {:a 1})
         (clojure.core/take-nth 2 '(a b c d)) (clojure.core/ffirst '((x y)))]))

(println (partials))
(println (compositions))
(println (complements))
(println (indexed))
(println (filtering))
(println (stepping))
