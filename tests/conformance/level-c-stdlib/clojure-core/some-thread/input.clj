(ns c.some-thread)
(defn -main [] (println (some-> {:a {:b 5}} :a :b inc) (some-> {:a nil} :a :b inc) (some-> nil inc)))
(-main)
