(ns namespaces.refer-clojure-only-rename-lists
  (:refer-clojure :only (println inc defn defmacro let str) :rename {inc plus-one}))

;; :refer-clojure :only written as a list together with :rename (#871).

(defmacro twice [x] `(let [v# ~x] (str v# v#)))
(defn map [x] [:local-map x])
(println (plus-one 1) (map 2) (twice "ab") (clojure.core/inc 3))
