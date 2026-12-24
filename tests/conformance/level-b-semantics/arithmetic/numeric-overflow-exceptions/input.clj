;; Checked Long arithmetic past Long/MAX_VALUE or Long/MIN_VALUE, and an
;; integer division by zero, throw a catchable ArithmeticException with the
;; JVM's message (#1200). specs/NUMERIC_CONTRACT.md lists the rows.
(defn outcome [thunk]
  (try (pr-str (thunk))
       (catch ArithmeticException e (str "ArithmeticException " (ex-message e)))))

(doseq [[label thunk] [["+" #(+ Long/MAX_VALUE 1)] ["-" #(- Long/MIN_VALUE 1)]
                       ["*" #(* Long/MAX_VALUE 2)] ["inc" #(inc Long/MAX_VALUE)]
                       ["dec" #(dec Long/MIN_VALUE)] ["negate" #(- Long/MIN_VALUE)]
                       ["/ zero" #(/ 1 0)]]]
  (println label (outcome thunk)))
