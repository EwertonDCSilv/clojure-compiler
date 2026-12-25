;; A namespace that excludes, renames or redefines a core macro sees its own
;; meaning for the name, as namespace mappings do on the JVM (#1147).
(ns b.excluded (:refer-clojure :exclude [when cond]))
(defn when [a b] [:mine a b])
(defmacro cond [x] [:my-cond x])
(prn (when 1 2) (cond 3) (clojure.core/when true :core))
(ns b.renamed (:refer-clojure :rename {when w, -> thread}))
(prn (w true :renamed) (thread 1 inc) (resolve 'when))
(ns b.redefined)
(prn (when true :before))
(defn when [a b] [:redefined a b])
(prn (when 1 2))
