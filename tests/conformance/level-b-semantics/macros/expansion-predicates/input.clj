(ns macros.expansion-predicates)

;; Each macro inspects forms with a clojure.core predicate while it expands,
;; in the build-time interpreter, and quotes the result (#1071).

(defmacro sequentials []
  (list 'quote
        [(sequential? [1]) (sequential? '(1)) (sequential? '()) (sequential? (seq [1 2]))
         (sequential? (map inc [1])) (sequential? {:a 1}) (sequential? #{1}) (sequential? nil)
         (sequential? "ab") (clojure.core/sequential? (cons 1 nil))]))

(defmacro instances []
  (list 'quote
        [(instance? String "a") (instance? String :a) (instance? java.lang.String "b")
         (instance? clojure.lang.Keyword :k) (instance? clojure.lang.Symbol 's)
         (instance? clojure.lang.Symbol :k) (instance? Long 1) (instance? Number 1.5)
         (instance? Double 1.5) (instance? Boolean false) (instance? Character \a)
         (instance? clojure.lang.IPersistentVector [1]) (instance? clojure.lang.IPersistentMap {})
         (instance? clojure.lang.IPersistentSet #{}) (instance? clojure.lang.ISeq '(1))
         (instance? clojure.lang.ISeq [1]) (instance? clojure.lang.IObj 'x)
         (instance? clojure.lang.IFn inc) (instance? Object nil) (instance? Object 1)
         (clojure.core/instance? clojure.lang.Sequential [1])]))

(defmacro classes []
  (list 'quote
        [(class? String) (class? java.lang.Long) (class? clojure.lang.Keyword) (class? 'String)
         (class? "String") (class? nil) (clojure.core/class? Object)]))

(defmacro identities []
  (let [v [1]]
    (list 'quote
          [(identical? :a :a) (identical? :a :b) (identical? nil nil) (identical? true true)
           (identical? 1 1) (identical? v v) (identical? [1] [1]) (identical? 'a 'b)
           (clojure.core/identical? v v)])))

(defmacro truthiness []
  (list 'quote
        [(boolean 1) (boolean nil) (boolean false) (boolean true) (boolean "") (boolean [])
         (clojure.core/boolean 0)]))

(defmacro namespaces []
  (list 'quote
        [(namespace :a/b) (namespace :a) (namespace 'x/y) (namespace 'y) (namespace ::k)
         (namespace :clojure.core/k) (clojure.core/namespace 'p.q/r)]))

(println (sequentials))
(println (instances))
(println (classes))
(println (identities))
(println (truthiness))
(println (namespaces))
