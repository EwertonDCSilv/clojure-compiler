;; Expansions printed with their generated names, compared with the JVM up to
;; a consistent renaming of those names (`normalize = ["generated-names"]`,
;; #1192). A name reused where the JVM has two distinct ones still differs.
(defmacro twice [x] `(let [v# ~x] (+ v# v#)))

(defmacro expansions []
  (list 'quote
        (mapv macroexpand-1
              ['(or a b) '(twice (inc 1)) '(when-let [x (f)] (g x))
               '(if-let [x (f)] (g x) :none) '(some-> a b)
               '(when-first [x xs] x)])))

(doseq [form (expansions)] (prn form))
(prn (twice 21))
