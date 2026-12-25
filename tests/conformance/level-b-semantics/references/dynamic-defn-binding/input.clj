(ns app.main)

;; `defn` and `defn-` with `^:dynamic` or `^{:dynamic true}` define dynamic
;; Vars that `binding` rebinds for calls from other functions, restored on
;; exit and on an exception, as math.combinatorics binds its memoized
;; count-combinations-from-frequencies (#875).
(defn ^:dynamic f [x] (* x 2))
(defn- ^{:dynamic true} h [x] (+ x 1))
(defn g [x] [(f x) (h x)])

(println (g 1))
(println (binding [f (fn [x] (+ x 100)) h (memoize (fn [x] (- x)))] (g 1)))
(println (g 1)
         (try (binding [f (fn [_] (throw (ex-info "boom" {})))] (g 1))
              (catch Exception e (ex-message e)))
         (g 2))
