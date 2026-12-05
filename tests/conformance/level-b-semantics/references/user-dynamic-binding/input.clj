(ns b.references-user-dynamic-binding)

(def ^:dynamic *level* 1)
(def ^:dynamic *label* "a")

(defn show [] [*level* *label*])

(defn -main []
  (println (show) (binding [*level* 2 *label* "b"] (show)) (show))
  (println (binding [*level* 5] (binding [*level* (inc *level*)] *level*)) *level*)
  (println (binding [*level* 7 *label* (str "l" *level*)] (show)))
  (println (try (binding [*level* 9] (throw (ex-info "boom" {}))) (catch Exception _ *level*)))
  (binding [*level* 3 *out* *out*] (println *level*)))
(-main)
