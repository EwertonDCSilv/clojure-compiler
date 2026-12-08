(ns piped-streams-and-future
  (:import [java.io ByteArrayInputStream PipedInputStream PipedOutputStream]))

;; The ring.util.io/piped-input-stream shape: a writer function runs in a
;; future and the pipe is read until -1.
(defn piped-input-stream [func]
  (let [input (PipedInputStream.)
        output (PipedOutputStream.)]
    (.connect input output)
    (future
      (try
        (func output)
        (finally (.close output))))
    input))

(defn read-all [in]
  (loop [acc []]
    (let [b (.read in)]
      (if (neg? b) acc (recur (conj acc b))))))

(println (read-all (piped-input-stream (fn [out] (.write out (.getBytes "héllo"))))))
(println (read-all (piped-input-stream (fn [_] nil))))
(println (read-all (piped-input-stream (fn [out]
                                         (.write out (.getBytes "ok" "UTF-8"))
                                         (throw (ex-info "writer failed" {}))))))

(def ok (future (+ 1 2)))
(println [@ok (deref ok) (future? ok) (future-done? ok) (realized? ok) (future? 1)])

(def failed (future (throw (ex-info "boom" {:k 1}))))
(println (try @failed
              (catch java.util.concurrent.ExecutionException e
                [(ex-message (.getCause e)) (ex-data (.getCause e))
                 (instance? Exception e)])))

(println (try (.read (PipedInputStream.))
              (catch java.io.IOException e (.getMessage e))))
(let [in (PipedInputStream.) out (PipedOutputStream.)]
  (.connect in out)
  (println (try (.connect in out) (catch java.io.IOException e (.getMessage e)))))

(println [(count (.getBytes "")) (read-all (ByteArrayInputStream. (.getBytes "aé")))])
(shutdown-agents)
