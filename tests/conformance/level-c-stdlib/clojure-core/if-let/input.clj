(ns c.if-let)
(defn -main [] (println (if-let [x false] :then :else) (if-let [x 0] :then :else) (if-let [{:keys [k]} {:k 7}] k :none) (if-let [x nil] :then)))
(-main)
