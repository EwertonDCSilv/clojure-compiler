(ns macros.expansion-resolve-compiled-core)

;; clojure.data.priority-map tests (resolve 'clojure.core/hash-unordered-coll)
;; at expansion time. The build-time interpreter does not define every
;; clojure.core function, but resolve must see each function the compiled
;; program can call, or the macro picks the wrong branch (#874).

(defmacro compile-if [test then else]
  (if (eval test) then else))

(defmacro has? [s] (if (resolve s) :sim :nao))

(compile-if (resolve 'clojure.core/hash-unordered-coll)
  (defn set-hash [s] (hash-unordered-coll s))
  (defn set-hash [s] :sem-hash-unordered-coll))

(println (compile-if (resolve 'clojure.core/hash-unordered-coll) :novo :antigo))
(println (= (set-hash #{1 2 3}) (hash #{1 2 3})))
(println (has? clojure.core/hash-ordered-coll) (has? hash-unordered-coll)
         (has? clojure.core/missing-fn))
(println (some? (ns-resolve 'clojure.core 'hash-unordered-coll))
         (ns-resolve 'clojure.core 'missing-fn))
