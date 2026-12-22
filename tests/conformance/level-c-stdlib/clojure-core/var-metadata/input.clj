(ns demo)

(defn f "doc" [x] x)
(def ^:dynamic *d* 1)
(def plain 2)

(prn (:name (meta #'f)) (str (:ns (meta #'f))) (name (:name (meta #'f))))
(prn (:name (meta #'*d*)) (str (:ns (meta #'*d*))))
(prn (instance? clojure.lang.Namespace (:ns (meta #'f))))
(prn (identical? (:ns (meta #'plain)) (the-ns 'demo)))
(prn (-> #'f meta :name name))
(prn (symbol? (:name (meta #'clojure.core/map))) (:name (meta #'map)) (str (:ns (meta #'map))))
(prn (map (comp :name meta) [#'f #'plain]))
