(ns thread-local-proxy)

;; java.lang.ThreadLocal and (proxy [ThreadLocal] [] (initialValue [] ...)),
;; as tools.reader's default_data_readers.clj holds its formatters (#899).

(def calls (atom 0))

(def ^ThreadLocal counted
  (proxy [ThreadLocal] []
    (initialValue []
      (swap! calls inc)
      [:init @calls])))

(prn :before-get @calls)
(prn (.get counted) (.get counted) @calls)
(.set counted :x)
(prn (.get counted) @calls)
(.remove counted)
(prn (.get counted) @calls)
(.set counted nil)
(prn (.get counted) @calls)

(def plain (ThreadLocal.))
(prn (.get plain))
(.set plain 1)
(prn (.get plain))
(.remove plain)
(prn (.get plain))

(def supplied (ThreadLocal/withInitial (fn [] (str "supplied-" 42))))
(prn (.get supplied))

(def qualified
  (proxy [java.lang.ThreadLocal] []
    (initialValue [] (vec (range 3)))))
(prn (.get qualified) (instance? ThreadLocal qualified) (instance? ThreadLocal counted))
