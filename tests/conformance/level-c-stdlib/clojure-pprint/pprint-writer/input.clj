(ns c.clojure-pprint-pprint-writer
  (:require [clojure.pprint :as pp]))
(defn -main [] (println (= "[:w]\n" (with-out-str (pp/pprint [:w] *out*)))) (pp/pprint {:k 1} *out*))
(-main)
