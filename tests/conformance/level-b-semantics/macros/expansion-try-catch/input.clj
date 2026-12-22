(ns demo.expansion-try)

(def ^:dynamic *depth* 1)

(defmacro bound-depth []
  (let [v (binding [*depth* 2] *depth*)]
    [v *depth*]))

(defmacro safe-divide [a b]
  (try (quot a b) (catch ArithmeticException e :divide-error) (catch Exception e :other)))

(defmacro classify [thrower]
  (try
    (cond
      (= thrower :info) (throw (ex-info "info" {:code 7}))
      (= thrower :arg) (throw (IllegalArgumentException. "bad arg"))
      (= thrower :state) (throw (IllegalStateException. "bad state"))
      :else :no-throw)
    (catch clojure.lang.ExceptionInfo e [:info (ex-message e) (ex-data e)])
    (catch IllegalArgumentException e [:arg (ex-message e)])
    (catch RuntimeException e [:runtime (ex-message e)])))

(def cleanups (atom 0))

(defmacro with-cleanup [form]
  (try form (finally (swap! cleanups inc))))

(defmacro cleanup-count [] @cleanups)

(defmacro nested-cause []
  (try
    (try (throw (Exception. "inner"))
         (catch Exception e (throw (ex-info "outer" {:depth 2} e))))
    (catch Throwable e [(ex-message e) (ex-data e) (ex-message (ex-cause e))])))

(prn (bound-depth))
(prn (safe-divide 7 2))
(prn (classify :info) (classify :arg) (classify :state) (classify :none))
(prn (with-cleanup (+ 1 2)) (with-cleanup :k) (cleanup-count))
(prn (nested-cause))
