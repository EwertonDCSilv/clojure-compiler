(ns conformance.oracle
  (:import [java.io PushbackReader FileReader]))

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

(let [[mode path & program-args] *command-line-args*]
  (binding [*command-line-args* (seq program-args)]
    (case mode
      "reader" (read-all path)
      "run" (load-file path)
      (throw (ex-info "unknown oracle mode" {:mode mode})))))
