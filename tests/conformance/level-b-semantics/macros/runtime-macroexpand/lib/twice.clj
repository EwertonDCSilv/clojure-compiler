(ns lib.twice)

(defmacro twice [form] `(do ~form ~form))
