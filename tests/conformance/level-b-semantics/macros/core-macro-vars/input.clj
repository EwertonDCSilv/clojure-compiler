;; The Vars of core macros in a macro body: `(var and)`, `resolve` of a
;; macro and its `:macro` metadata, as midje's chatty-checker asks (#1268).
(ns app.checkers)

(defmacro classify [& names]
  (let [allowed? (fn [f]
                   (let [v (resolve f)]
                     (cond (or (= v #'and) (= v #'or)) :ok
                           (:macro (meta v)) :macro
                           (nil? v) :unresolved
                           :else :function)))]
    (list 'quote
          [(some? (var and)) (:macro (meta #'and)) (= #'when (resolve 'when))
           (= #'clojure.core/cond (resolve 'cond)) (str (resolve 'let))
           (resolve 'if) (:macro (meta #'inc))
           (mapv allowed? names)])))

(println (classify and or when -> inc map nope))
