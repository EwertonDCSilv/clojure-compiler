(ns conformance.fipp-ednize-members)

;; The members fipp.util and fipp.ednize use: catching
;; ExceptionInInitializerError, satisfies? of a protocol without methods, and
;; an extension of clojure.lang.IDeref beside Object.
(println (try (throw (ExceptionInInitializerError. "init"))
              (catch ExceptionInInitializerError e [(class e) (ex-message e)]))
         (instance? LinkageError (ExceptionInInitializerError.)))
(try (require 'clojure.set)
     (println :loaded)
     (catch ExceptionInInitializerError _ (println :failed)))

(defprotocol IOverride
  "Marks a value that prefers its own IEdn behavior.")
(defrecord Custom [])
(extend-type Custom IOverride)
(extend-protocol IOverride Long)
(println (satisfies? IOverride (->Custom)) (satisfies? IOverride 1)
         (satisfies? IOverride "s") (satisfies? IOverride nil))

(defprotocol IEdn
  (-edn [x]))
(extend-protocol IEdn
  nil
  (-edn [_] nil)
  clojure.lang.IDeref
  (-edn [x] [:deref @x])
  Object
  (-edn [x] [:object x]))
(def answer 42)
(println (-edn (atom 1)) (-edn (volatile! 2)) (-edn (delay 3)) (-edn #'answer)
         (-edn (reduced 5)) (-edn 6) (-edn nil))
(println (-edn (future 7)))
(shutdown-agents)
