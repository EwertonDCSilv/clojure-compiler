;; macroexpand-1 of a core macro gives the form the JVM's macro returns (#1153).
(defmacro shapes []
  (list 'quote (mapv (comp first macroexpand-1)
                     ['(if-let [a 1] a 0) '(when 1 2) '(cond 1 2) '(-> 1 inc) '(and 1 2)])))
(prn (shapes))
