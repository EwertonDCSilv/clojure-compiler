;; macroexpand-1 and macroexpand return the form itself, identical? to it,
;; when nothing expands, so a fixed-point loop such as tools.macro's
;; terminates (#1265).
(defmacro twice [x] `(+ ~x ~x))

(defmacro identities []
  (let [call '(inc 1) sym 'a vect [1 2] lit 42 m '(twice 1)]
    [(identical? call (macroexpand-1 call)) (identical? sym (macroexpand-1 sym))
     (identical? vect (macroexpand vect)) (identical? lit (macroexpand-1 lit))
     (identical? call (macroexpand call)) (identical? m (macroexpand-1 m))]))

(defmacro fixed-point [form]
  (list 'quote
        (loop [form form n 0]
          (let [next (macroexpand-1 form)]
            (if (identical? next form) [form n] (recur next (inc n)))))))

(println (identities))
(println (fixed-point (twice 3)) (fixed-point (inc 3)))
