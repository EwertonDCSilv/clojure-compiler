(ns b.references.with-bindings)

;; The shape of io.pedestal.interceptor.chain/execute: interceptors add Vars to
;; the context's :bindings map, and each phase runs inside with-bindings.

(def ^:dynamic *user* :nobody)

(def ^:dynamic *depth* 0)

(defn greet [] (str (name *user*) "@" *depth*))

(defn run-phase [context]
  (with-bindings (or (:bindings context) {})
    (greet)))

(println (run-phase {}) (run-phase {:bindings {#'*user* :ana}})
         (run-phase {:bindings {#'*user* :bia #'*depth* 2}}) (greet))
(println (with-bindings {#'*depth* 1}
           [(greet) (with-bindings {#'*depth* (inc *depth*)} (greet)) (greet)]))
(println (try (with-bindings {#'*user* :eve} (throw (ex-info "boom" {})))
              (catch Exception e [(ex-message e) (greet)])))
(println (with-bindings* {#'*user* :zoe} greet) (with-bindings* {} (fn [] *depth*)))
(println (try (with-bindings {#'greet (fn [] :x)} (greet))
              (catch IllegalStateException e (.getMessage e)))
         (greet))
