(ns core.find-var-check)
(def ^:private hidden 1)
(prn (identical? #'hidden (find-var 'core.find-var-check/hidden))
     (var? (find-var 'clojure.core/map))
     (nil? (find-var 'core.find-var-check/missing)))
(doseq [x ['unqualified 'missing.ns/var :keyword nil]]
  (prn (try (find-var x) (catch Exception e (.getMessage e)))))
