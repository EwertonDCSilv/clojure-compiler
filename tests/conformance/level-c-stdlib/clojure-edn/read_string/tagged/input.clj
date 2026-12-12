(ns edn.tagged-read-string
  (:require [clojure.edn :as edn]))

(defn -main []
  (prn (edn/read-string {:readers {'a/b (fn [v] [:got v])}} "#a/b {:x 1}"))
  (prn (edn/read-string {:default (fn [t v] [t v])} "[#a/c 1 #a/d (2) #e \"s\"]"))
  (prn (edn/read-string {:readers {'a/b inc} :default (fn [_ _] :dflt)} "[#a/b 1 #x 2]"))
  (prn (edn/read-string {:readers {'a/b (fn [_] nil)}} "[#a/b 1]"))
  (prn (edn/read-string {:readers {'a/b (fn [v] (count v))}} "{:k #a/b [#a/b [1 2 3]]}"))
  (prn (edn/read-string {:default tagged-literal} "#a/b [1 #c/d 2]"))
  (prn (edn/read-string {:readers {'inst (fn [v] [:my v])}} "#inst \"2020\""))
  (println (try (edn/read-string "#a/b 1") (catch RuntimeException e (ex-message e))))
  (println (try (edn/read-string {:readers {'a/b inc}} "#c/d 1")
                (catch RuntimeException e (ex-message e))))
  (prn (try (edn/read-string {:readers {'a/b (fn [v] (throw (ex-info "boom" {:v v})))}} "#a/b 1")
            (catch clojure.lang.ExceptionInfo e [(ex-message e) (ex-data e)]))))

(-main)
