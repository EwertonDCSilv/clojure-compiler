(ns b.macros.expansion-dynamic-bindings)

;; Macro bodies bind dynamic Vars while they expand, as core.match's `match`
;; binds *vector-type* and core.logic's `compile-when` catches a failed eval.

(def ^:dynamic *d* 1)

(defn read-d [] *d*)

(defmacro bound-value [] (list 'quote (binding [*d* 2] (read-d))))

(defmacro caught-division [] (list 'quote (try (/ 1 0) (catch Exception _ :caught))))

(defmacro restored-after-throw []
  (let [inside (try (binding [*d* 3] (throw (ex-info "x" {:d *d*})))
                    (catch Throwable e (:d (ex-data e))))]
    (list 'quote [inside (read-d)])))

(defmacro map-bindings [] (list 'quote (with-bindings {#'*d* 4} (with-out-str (print (read-d))))))

(defmacro set-inside [] (list 'quote (binding [*d* 5] (set! *d* 6) [*d* (thread-bound? #'*d*)])))

(prn (bound-value) (caught-division) (restored-after-throw) (map-bindings) (set-inside) *d*)
