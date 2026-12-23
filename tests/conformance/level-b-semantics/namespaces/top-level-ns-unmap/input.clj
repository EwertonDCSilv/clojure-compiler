(ns namespaces.top-level-ns-unmap)

;; Top-level ns-unmap removes a mapping from the current namespace, as
;; tools.reader hides its record constructors (#1077). A later definition maps
;; the name again, as a namespace unmaps a clojure.core name before defining
;; its own; code compiled before the unmap keeps calling the old value.

(defrecord TaggedLiteral [tag form])
(defn scratch [] :scratch)
(defn call-scratch [] (scratch))
(ns-unmap *ns* '->TaggedLiteral)
(ns-unmap 'namespaces.top-level-ns-unmap 'map->TaggedLiteral)
(ns-unmap *ns* 'scratch)
(ns-unmap *ns* 'update)
(ns-unmap *ns* 'no-such-name)
(defn update [m] (assoc m :updated true))
(println (resolve 'namespaces.top-level-ns-unmap/->TaggedLiteral)
         (resolve 'namespaces.top-level-ns-unmap/map->TaggedLiteral)
         (resolve 'namespaces.top-level-ns-unmap/scratch)
         (some? (resolve 'namespaces.top-level-ns-unmap/update))
         (some? (resolve 'namespaces.top-level-ns-unmap/call-scratch)))
(println (call-scratch) (update {}) (:form (TaggedLiteral. :t 1)))
(println (contains? (ns-interns *ns*) 'scratch) (contains? (ns-interns *ns*) 'update))
