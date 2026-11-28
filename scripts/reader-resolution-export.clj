(ns reader-resolution.export)

(assert (= "1.12.5" (clojure-version)))
(println (str "# Clojure 1.12.5; Java " (System/getProperty "java.version")))
(doseq [[local-name value] (sort-by (comp str key) (ns-publics 'clojure.core))]
  (println (str "var\t" local-name "\t" (:ns (meta value)) "/" (:name (meta value)))))
(doseq [[local-name target-class] (sort-by (comp str key) (ns-map (create-ns 'cljn.reader.reference)))]
  (assert (class? target-class))
  (println (str "class\t" local-name "\t" (.getName ^Class target-class))))
(doseq [local-name (sort-by str (keys clojure.lang.Compiler/specials))]
  (println (str "special\t" local-name)))
