(ns macros.expansion-state)

;; Each macro computes its result while it expands, in the build-time
;; interpreter, and returns it as data (#994).

(defmacro meta-at-expansion []
  (let [v (with-meta [1 2] {:a 1})
        s (vary-meta 'sym assoc :k 2)]
    [(meta v) (meta s) (meta (vary-meta v assoc :a 2)) (meta [3]) (= v [1 2])]))

(defmacro arg-meta [form]
  [(dissoc (meta form) :line :column) (meta (second form))])

(defmacro state-at-expansion []
  (let [a (atom 1)]
    (swap! a + 2)
    (swap! a * 10)
    (reset! a (inc @a))
    [@a (deref a)]))

(def ^:dynamic *depth* 1)

(defmacro binding-at-expansion []
  [*depth* (binding [*depth* (inc *depth*)] *depth*) *depth*])

(defmacro assert-at-expansion [x]
  (assert (pos? x) "x must be positive")
  (assert (< 0 x 10))
  [:ok x])

(defmacro resolve-at-expansion []
  [(if (resolve 'inc) :found :missing) (if (resolve 'no-such-function-anywhere) :found :missing)])

(defmacro version-at-expansion []
  (let [{:keys [major minor]} *clojure-version*]
    [major (>= minor 10)]))

(defmacro properties-at-expansion []
  [(string? (System/getProperty "os.name"))
   (string? (System/getProperty "java.version"))
   (System/getProperty "no.such.property")])

(println (meta-at-expansion))
(println (arg-meta ^:outer (f ^:inner [1])))
(println (state-at-expansion))
(println (binding-at-expansion))
(println (assert-at-expansion 3))
(println (resolve-at-expansion))
(println (version-at-expansion))
(println (properties-at-expansion))
