(ns lib.quoted-vars)

(def ^:dynamic *line* nil)

(defmacro in-vector
  "Quoted data holding a Var, as a macro builds it with `list`."
  []
  (list 'quote [(var *line*)]))

(defmacro in-collections
  "A Var inside a quoted list, map, set and vector with metadata."
  []
  (list 'quote (list 'a (var *line*) {:k (var *line*)} #{(var *line*)}
                     (with-meta [(var *line*)] {:tag :v}))))

(defmacro without-var
  "Quoted data without a Var keeps its quote."
  []
  (list 'quote '(var not-a-var)))
