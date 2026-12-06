(ns c.print-method
  (:import (java.io Writer)))

(defrecord Interceptor [name enter leave error])

(defmethod print-method Interceptor
  [^Interceptor i ^Writer w]
  (.write w (if-let [n (.name i)]
              (str "#Interceptor{:name " (pr-str n) "}")
              "#Interceptor{}")))

(defn -main []
  (let [named (->Interceptor ::auth nil nil nil)
        anonymous (->Interceptor nil nil nil nil)]
    (prn named)
    (pr named anonymous)
    (newline)
    (println (pr-str [named {:k anonymous}]))
    (println named (list anonymous))
    (print #{named})
    (newline)
    (println (str [named]) (str {:a anonymous}))
    (print-method named *out*)
    (newline)
    (println (count (pr-str (vec (repeat 50 named)))))))

(-main)
