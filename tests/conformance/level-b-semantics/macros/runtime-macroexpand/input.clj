(ns app.main
  (:require [lib.twice :refer [twice]]))

;; macroexpand-1 and macroexpand of quoted forms in compiled code (#1297):
;; a form without a macro is returned itself, a core macro takes the JVM's
;; step, and a macro of the program expands as at build time.
(defmacro unless [test & body]
  (list 'if test nil (cons 'do body)))

(println (macroexpand-1 '(inc 1)) (macroexpand-1 '(when a b)) (macroexpand '(-> a (f b) g)))
(println (macroexpand-1 '(unless x y)) (macroexpand '(unless x y)) (macroexpand '(twice (f 1))))
(println (macroexpand-1 '(when-not a (unless b c))) (macroexpand-1 [:not :a :list]))

(let [form '(inc 1)]
  (println (identical? form (macroexpand-1 form)) (identical? form (macroexpand form))))
