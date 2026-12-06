(ns e.java-interop.statics-atomic-long
  (:import java.util.concurrent.atomic.AtomicLong
           (clojure.lang ExceptionInfo)))

;; Shapes from io.pedestal.interceptor.chain (execution ids), io.pedestal.internal
;; (configuration flags), io.pedestal.service.impl (ports), clj-commons.ansi and
;; clj-commons.pretty-impl (floorDiv), clj-commons.format.exceptions (line numbers).

(def ^AtomicLong execution-id (AtomicLong.))

(defn next-id [] (.incrementAndGet execution-id))

(defn parse [f s]
  (try (f s)
       (catch NumberFormatException e [:nfe (.getMessage e)])))

(defn imported-catch []
  (try (throw (ex-info "x" {:a 1}))
       (catch ExceptionInfo e (ex-data e))))

(defn -main []
  (println (next-id) (next-id) (.get execution-id) (str execution-id) (type execution-id))
  (let [counter (java.util.concurrent.atomic.AtomicLong. 40)]
    (println (.addAndGet counter 2) (.getAndIncrement counter) (.decrementAndGet counter)
             (.getAndSet counter 7) (.compareAndSet counter 7 9) (.compareAndSet counter 7 1)
             (.get counter))
    (.set counter -3)
    (println (.get counter)))
  (println (Math/floorDiv 7 2) (Math/floorDiv -7 2) (Math/floorDiv 7 -2) (Math/floorDiv -8 2)
           (Math/floorDiv 0 5))
  (println (try (Math/floorDiv 1 0) (catch ArithmeticException e (.getMessage e))))
  (println (Integer/parseInt "8080") (Integer/parseInt "-42") (Integer/parseInt "+7")
           (Long/parseLong "1234567890123") (Long/parseLong "-0"))
  (println (parse #(Integer/parseInt %) "80a") (parse #(Integer/parseInt %) "")
           (parse #(Integer/parseInt %) "-") (parse #(Integer/parseInt %) "2147483648")
           (parse #(Integer/parseInt %) "-2147483648") (parse #(Long/parseLong %) " 1"))
  (println (try (Integer/parseInt nil) (catch IllegalArgumentException e (.getMessage e))))
  (println (Boolean/valueOf "true") (Boolean/valueOf "TRUE") (Boolean/valueOf "yes")
           (Boolean/valueOf nil) (Boolean/valueOf true) (Boolean/valueOf false))
  (println (System/getenv "CLJN_CONFORMANCE_SURELY_UNSET") (some? (get (System/getenv) "PATH"))
           (System/getProperty "clj-commons.ansi.enabled")
           (System/getProperty "cljn.surely.unset" "fallback")
           (= "\n" (System/getProperty "line.separator")) (System/getProperty "file.separator"))
  (println (imported-catch)))

(-main)
