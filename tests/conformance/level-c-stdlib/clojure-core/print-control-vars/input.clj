(ns c.print-control-vars)

;; The printer's control Vars exist with their JVM defaults (#1350).
(println [*print-readably* *print-dup* *print-meta*])
(println (binding [*print-readably* true] (pr-str "a" \b))
         (binding [*print-dup* false *print-meta* false] (pr-str 'x [1])))
(println (binding [*print-readably* true] [*print-readably* (pr-str "q")]))

;; No native value is an agent (#1350).
(println (instance? clojure.lang.Agent (atom 1)) (instance? clojure.lang.Agent nil))
(println (try (agent-error 1) (catch ClassCastException _ :class-cast)))
(println (try (agent-error nil) (catch NullPointerException _ :null)))
