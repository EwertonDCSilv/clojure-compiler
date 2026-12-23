(ns clock-sleep)

;; Integer/MIN_VALUE and Integer/MAX_VALUE.
(prn Integer/MIN_VALUE Integer/MAX_VALUE)
(prn (inc Integer/MAX_VALUE) (dec Integer/MIN_VALUE))

;; System/currentTimeMillis: milliseconds since the Unix epoch, after 2026.
(def started (System/currentTimeMillis))
(prn (integer? started) (> started 1767225600000))

;; Thread/sleep waits at least the requested time and returns nil.
(def before (System/nanoTime))
(prn (Thread/sleep 20))
(prn (>= (- (System/nanoTime) before) 20000000))
(prn (Thread/sleep 0) (Thread/sleep 1 500000))
(prn (>= (System/currentTimeMillis) started))

;; Invalid durations throw IllegalArgumentException.
(prn (try (Thread/sleep -1) (catch IllegalArgumentException e (ex-message e))))
(prn (try (Thread/sleep 1 -1) (catch IllegalArgumentException e (ex-message e))))
(prn (try (Thread/sleep 1 1000000) (catch IllegalArgumentException e (ex-message e))))
