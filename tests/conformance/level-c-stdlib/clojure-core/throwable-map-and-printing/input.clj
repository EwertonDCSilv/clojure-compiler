;; Throwable->map, printf and prn-str (#1219).
(ns user)

(defn summary
  "The parts of `Throwable->map` that do not depend on stack frames."
  [t]
  (let [m (Throwable->map t)]
    [(mapv #(dissoc % :at) (:via m)) (:cause m) (:data m) (:phase m) (vector? (:trace m))]))

(prn (summary (ex-info "outer" {:a 1} (IllegalStateException. "inner"))))
(prn (summary (RuntimeException. "plain")))
(prn (summary (ex-info "compile" {:clojure.error/phase :compilation} (ex-info "root" {:r 2}))))
(prn (summary (Exception.)))
(printf "%s has %d items%n" "cart" 3)
(prn (printf "") (prn-str) (prn-str 1 "two" :three) (prn-str [nil]))
