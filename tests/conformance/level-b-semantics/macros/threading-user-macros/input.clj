(ns b.macros.threading-user-macros)

(def ^:dynamic *user* nil)

(defmacro twice [x] `(* 2 ~x))

(defmacro add-last [x y] `(+ ~x ~y))

(defmacro bind [context var value]
  `(update ~context :bindings assoc (var ~var) ~value))

(defmacro unbind [context var]
  `(update ~context :bindings dissoc (var ~var)))

(println (-> 3 (twice)) (-> 3 twice (twice)) (->> 4 (add-last 1)) (->> 4 twice))
(println (some-> 5 (twice) inc) (some-> nil (twice)) (some->> 6 (add-last 1)))
(println (cond-> 1 true (twice) false (add-last 100)) (cond->> 2 true (add-last 10)))
(let [ctx (-> {} (bind *user* :ana))]
  (println (count (:bindings ctx)) (get (:bindings ctx) #'*user*)
           (-> ctx (unbind *user*) :bindings)))
(println (-> [1 2] (conj 3) count (twice)))
