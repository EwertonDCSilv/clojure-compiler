(ns e.java-interop.class-and-thread)

;; Shapes from clj-commons.format.exceptions (exception class names),
;; io.pedestal.telemetry.internal and io.pedestal.interceptor (class names of
;; values) and io.pedestal.internal (the current thread's stack trace).

(defn class-name [x]
  (-> x class .getName))

(println (class 1) (class "s") (class :k) (class 'sym) (class [1]) (class nil)
         (class 1.5) (class true) (class (ex-info "m" {})))
(println (mapv class-name [1 "s" :k (RuntimeException. "r") (IllegalStateException.)]))
(println (-> (ex-info "boom" {}) .getClass .getName)
         (.getSimpleName (class "s"))
         (.getSimpleName (.getClass (ArithmeticException. "x"))))
(println (= (class 1) (class 2)) (= (class 1) (class "s")) (= String (class "s"))
         (instance? String "s"))

(let [thread (Thread/currentThread)]
  (println (.getName thread)
           (identical? thread (Thread/currentThread))
           (->> (.getStackTrace thread) (drop 1) (map str) (every? string?))))
