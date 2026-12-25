(ns app.main)

(let [^java.util.Map registry (java.util.Collections/synchronizedMap (java.util.WeakHashMap.))]
  (defn declare-schema! [k schema]
    (.put registry k schema))
  (defn schema-of [k]
    (.get registry k)))

(println (declare-schema! String :string) (declare-schema! String :str))
(println (schema-of String) (schema-of Long))
(let [m (java.util.WeakHashMap.)]
  (.put m :a 1)
  (.put m [1 2] :vec)
  (println (.get m [1 2]) (.get m :a) (.get m :b))
  (println (.remove m :a) (.remove m :a) (.get m :a)))
