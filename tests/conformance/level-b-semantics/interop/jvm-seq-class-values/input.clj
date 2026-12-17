(defmulti describe (fn [x] (class x)))
(defmethod describe clojure.lang.PersistentVector$ChunkedSeq [_] :vec-seq)
(defmethod describe clojure.lang.PersistentArrayMap$Seq [_] :map-seq)
(defmethod describe clojure.lang.PersistentHashMap$NodeSeq [_] :hash-map-seq)
(defmethod describe clojure.lang.Cons [_] :cons)
(defmethod describe clojure.lang.LazySeq [_] :lazy-seq)
(defmethod describe :default [_] :other)

;; Class values are their fully qualified name symbols.
(prn (= clojure.lang.Cons clojure.lang.Cons)
     (= clojure.lang.Cons clojure.lang.LazySeq))
(prn (instance? clojure.lang.Cons "x") (instance? clojure.lang.LazySeq 42))
(prn (describe "x") (describe 42) (describe nil))
