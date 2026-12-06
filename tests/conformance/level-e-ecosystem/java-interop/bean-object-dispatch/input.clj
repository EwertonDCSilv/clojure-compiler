(ns e.java-interop.bean-object-dispatch)

;; Shapes from clj-commons.format.exceptions: exception properties read with bean
;; (minus the basic Throwable ones) and a multimethod on class with methods for
;; Object and nil.

(def throwable-keys [:suppressed :message :localizedMessage :class :stackTrace :cause])

(defn properties [e]
  (let [props (try (into {} (bean e))
                   (catch Throwable _ nil))]
    (into (sorted-map) (apply dissoc props throwable-keys))))

(defn basic [e]
  (let [props (into {} (bean e))]
    [(:class props) (:message props) (:localizedMessage props)
     (some-> (:cause props) .getMessage) (some? (:stackTrace props))
     (count (:suppressed props))]))

(println (basic (RuntimeException. "boom")))
(println (basic (IllegalStateException. "outer" (ArithmeticException. "inner"))))
(println (properties (RuntimeException. "x")) (properties (ex-info "m" {:a 1})))
(println (sort (keys (into {} (bean (ex-info "m" {:a 1}))))))

(defmulti describe class)

(defmethod describe Object [x] [:object x])
(defmethod describe nil [_] :nil)
(defmethod describe String [s] [:string s])
(defmethod describe clojure.lang.Keyword [k] [:keyword k])

(println (mapv describe ["s" :k 42 nil 1.5 'sym [1]]))

(defmulti shape :kind)
(defmethod shape :circle [_] :round)
(defmethod shape :default [_] :other)
(println (shape {:kind :circle}) (shape {:kind :square}) (shape {}))
