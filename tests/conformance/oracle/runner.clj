(ns conformance.oracle
  (:import [java.io PushbackReader FileReader StringWriter]))

(defn read-all [path]
  (binding [*ns* (the-ns 'user) *read-eval* false]
    (with-open [reader (PushbackReader. (FileReader. path))]
      (let [eof (Object.)]
        (loop []
          (let [form (read {:eof eof :read-cond :allow :features #{:cljn}} reader)]
            (when-not (identical? eof form)
              (binding [*print-meta* true]
                (prn form))
              (recur))))))))

(def ^:private compile-phases
  "Compiler error phases that reject a source before any of it runs."
  #{:macro-syntax-check :macroexpansion :compile-syntax-check :compilation})

(defn- rejection-phase
  "Names where loading failed with `error`: `read-source` for a reader error,
  `compile` for a macroexpansion or compilation error, `execution` otherwise."
  [error]
  (let [phase (:clojure.error/phase (ex-data error))]
    (cond
      (= :read-source phase) "read-source"
      (contains? compile-phases phase) "compile"
      :else "execution")))

(defn reject
  "Loads the file at `path` with its output discarded and prints one verdict:
  `accepted` when it loads, otherwise `rejected <phase>` (#88)."
  [path]
  (println
   (try
     (binding [*out* (StringWriter.)]
       (load-file path))
     "accepted"
     (catch Throwable error
       (str "rejected " (rejection-phase error))))))

(let [[mode path & program-args] *command-line-args*]
  (binding [*command-line-args* (seq program-args)]
    (case mode
      "reader" (read-all path)
      "run" (load-file path)
      "reject" (reject path)
      (throw (ex-info "unknown oracle mode" {:mode mode})))))
