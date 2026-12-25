(ns lib.shadow (:refer-clojure :exclude [extend when]))

;; Macros named as core macros, which this namespace excludes, as loom's
;; loom.cljs/extend does.
(defmacro extend [& _] :shadowed)

(defmacro when [& _] :shadowed)

(def own [(extend) (when)])
