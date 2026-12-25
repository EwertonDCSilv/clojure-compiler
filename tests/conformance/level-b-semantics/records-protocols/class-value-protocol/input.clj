(ns conformance.class-value-protocol)

;; Class values reach a protocol's java.lang.Class extension before its Symbol
;; one, as schema.core's Schema protocol extends Class (#1349).
(defprotocol Describe (describe [x]))
(extend-protocol Describe
  Class (describe [x] [:class x])
  clojure.lang.Symbol (describe [x] [:symbol x])
  Object (describe [x] [:object x]))
(defprotocol OnlyClass (only [x]))
(extend-protocol OnlyClass Class (only [x] :class))

(println (describe String) (describe 'foo) (describe 1) (describe java.util.UUID))
(println (satisfies? OnlyClass String) (satisfies? OnlyClass 'foo) (only Long))
(println (instance? Class String) (instance? Class 'foo) (instance? Class 1))

;; The protocol's interface, named by its package-qualified class name, is a
;; class value that print-method methods and preferences take, defined from a
;; function as schema.core's register-schema-print-as-explain does.
(defn register! [t]
  (defmethod print-method t [s writer] (print-method (describe s) writer)))
(register! conformance.class_value_protocol.Describe)
(doseq [m [print-method]]
  (prefer-method m conformance.class_value_protocol.Describe clojure.lang.IRecord))
(println conformance.class_value_protocol.Describe
         (some? (get-method print-method conformance.class_value_protocol.Describe)))

;; A direct print-method call writes readably, as *print-readably* is true.
(let [w (java.io.StringWriter.)]
  (print-method [1 "a" \b] w)
  (println (str w)))

;; IDeref, Atom and PersistentStructMap instance tests.
(println (instance? clojure.lang.IDeref (atom 1)) (instance? clojure.lang.IDeref (delay 1))
         (instance? clojure.lang.IDeref #'register!) (instance? clojure.lang.IDeref (reduced 1))
         (instance? clojure.lang.IDeref (volatile! 1)) (instance? clojure.lang.IDeref 1))
(println (instance? clojure.lang.Atom (atom 1)) (instance? clojure.lang.Atom (volatile! 1))
         (instance? clojure.lang.Atom 1))
(println (instance? clojure.lang.PersistentStructMap {:a 1})
         (instance? clojure.lang.PersistentStructMap nil))
