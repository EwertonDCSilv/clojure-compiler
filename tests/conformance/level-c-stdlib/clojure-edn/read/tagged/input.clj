(ns io.clojure_edn.read.tagged)
(defn -main []
  (let [r (cljn.io/string-reader "#a/b 20 #c [1] #a/b 3")
        opts {:readers {'a/b inc} :default (fn [t v] [t v]) :eof :done}]
    (prn (clojure.edn/read opts r))
    (prn (clojure.edn/read opts r))
    (prn (clojure.edn/read opts r))
    (prn (clojure.edn/read opts r))
    (println (try (clojure.edn/read (cljn.io/string-reader "#a/b 1"))
                  (catch RuntimeException e (ex-message e))))))
(-main)
