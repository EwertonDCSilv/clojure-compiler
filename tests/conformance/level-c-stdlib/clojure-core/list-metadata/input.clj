(ns user)

;; Lists and cons cells carry metadata like vectors and maps (#978).
(def l (with-meta (list 1 2) {:a 1}))
(println (meta l) l (= l '(1 2)) (contains? #{'(1 2)} l) (get {l :k} '(1 2)))
(println (meta (with-meta '(1 2) {:b 2})))
(def c (with-meta (cons 1 nil) {:c 3}))
(println (meta c) c (= c [1]))
(def c2 (with-meta (cons 0 [1 2]) {:d 4}))
(println (meta c2) c2 (first c2) (rest c2) (count c2))
(println (meta (vary-meta l assoc :e 5)) (meta l))
(println (meta (with-meta l nil)) (with-meta l nil))
(println (meta (rest l)) (meta (cons 0 l)) (meta (next c2)))
(println (seq? l) (list? l) (list? c) (seq? c))

;; A quoted list keeps the reader metadata it was written with.
(println (:m (meta '^:m (4 5 6))) (:tag (meta '^String (a b))))
(println (map inc l) (reduce + l) (into [] c2))
(println (some? (meta (with-meta (list 1) {}))) (meta (with-meta (list 1) {})))

;; Every seq is a clojure.lang.IObj, so metadata-aware code accepts lists.
(println (instance? clojure.lang.IMeta l) (instance? clojure.lang.IObj '(1))
         (instance? clojure.lang.IMeta ()) (instance? clojure.lang.IObj (map inc [1]))
         (instance? clojure.lang.IMeta 1) (instance? clojure.lang.IObj "s"))
