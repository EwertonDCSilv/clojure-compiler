;; getStackTrace returns an array (#1292): slingshot's stack-trace drops the
;; two frames of getStackTrace and its caller with Arrays/copyOfRange.
(ns user)

(defn stack-trace []
  (let [trace (.getStackTrace (Thread/currentThread))]
    (java.util.Arrays/copyOfRange trace 2 (alength trace))))

(let [trace (.getStackTrace (Thread/currentThread))
      top (aget trace 0)]
  (println (>= (alength trace) 2)
           (instance? StackTraceElement top)
           (.getClassName top)
           (.getMethodName top)
           (every? #(instance? StackTraceElement %) (seq trace))))

(let [kept (stack-trace)]
  (println (<= 0 (alength kept)) (every? #(instance? StackTraceElement %) kept)))

(let [trace (.getStackTrace (Exception. "x"))]
  (println (every? #(instance? StackTraceElement %) (seq trace))
           (= (alength trace) (count (seq trace)) (count (vec trace)))))

;; As throw+ throws a non-Throwable value: an ex-info carrying the trace.
(println (try (throw (doto (ex-info "thrown" {:type :bad})
                       (.setStackTrace (stack-trace))))
              (catch clojure.lang.ExceptionInfo e [(ex-message e) (:type (ex-data e))])))

;; throw+ wraps a non-map object in an ex-info whose data carries metadata,
;; and keeps a thrown record as the data itself.
(defrecord Bad [code])
(let [wrapped (ex-data (ex-info "throw+: 5" ^::wrapper? {:object 5}))
      record (ex-data (ex-info "throw+: bad" (->Bad 3)))]
  (println (::wrapper? (meta wrapped)) (:object wrapped)
           (instance? Bad record) (:code record)))
