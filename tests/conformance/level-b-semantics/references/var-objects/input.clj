(ns b.references.var-objects
  (:import (clojure.lang Cons IPersistentList Symbol Var)))

;; Shapes from io.pedestal.interceptor (IntoInterceptor over Var, Symbol and
;; expressions) and io.pedestal.interceptor.chain (bind/unbind).

(def ^:dynamic *user* :default)

(def answer 42)

(defprotocol IntoThing
  (-thing [t]))

(extend-protocol IntoThing
  IPersistentList
  (-thing [l] (-thing (eval l)))
  Cons
  (-thing [c] (-thing (eval c)))
  Symbol
  (-thing [sym] (-thing (resolve sym)))
  Var
  (-thing [v] (-thing (deref v)))
  Long
  (-thing [n] [:n n])
  clojure.lang.Keyword
  (-thing [k] [:k k]))

(defmacro bind [context var value]
  `(update ~context :bindings assoc (var ~var) ~value))

(defmacro unbind [context var]
  `(update ~context :bindings dissoc (var ~var)))

(let [ctx (bind {} *user* :ana)]
  (println (-thing #'answer) (-thing (var *user*)) (-thing 'b.references.var-objects/answer)
           (instance? Var #'answer) (instance? Var answer) (var? #'answer) (var? answer))
  (println #'answer (str #'*user*) (pr-str #'answer) (= #'answer (var answer))
           (identical? #'answer #'answer) (= #'answer #'*user*))
  (println (count (:bindings ctx)) (get (:bindings ctx) #'*user*) (:bindings (unbind ctx *user*)))
  (println (deref #'answer) @#'*user* (binding [*user* :bia] [@#'*user* (-thing #'*user*)])))
