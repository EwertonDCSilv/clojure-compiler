(ns c.clojure-core.read-eval-var)

(defn show [x & xs]
  (println (reduce (fn [acc y] (str acc " " (pr-str y))) (pr-str x) xs)))

(defn read-or-error [s]
  (try (read-string s) (catch Exception _ :error)))

(show *read-eval*)
(show (binding [*read-eval* false] (read-string "[1]")))
(show (binding [*read-eval* false] *read-eval*))
(show *read-eval*)
(show (binding [*read-eval* false] (read-or-error "#=(+ 1 2)")))
(show (binding [*read-eval* false] (read-string "(a 'b @c)")))
(defn current-read-eval [] *read-eval*)
(show (binding [*read-eval* :unknown] (current-read-eval)))
(show (binding [*read-eval* false]
        (binding [*read-eval* true] (current-read-eval))))
(show (try (binding [*read-eval* false] (throw (ex-info "x" {})))
           (catch Exception _ *read-eval*)))
