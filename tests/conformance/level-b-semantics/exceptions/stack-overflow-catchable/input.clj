(ns b.exceptions.stack-overflow-catchable)

(defn depth
  "Counts down from `n` without tail calls, one native frame per step."
  [n]
  (if (zero? n) 0 (inc (depth (dec n)))))

(defn nested
  "A vector nested `n` levels deep, built and walked recursively."
  [n]
  (if (zero? n) [] [(nested (dec n))]))

(defn -main []
  (prn (try (depth 100000000) (catch StackOverflowError _ :overflow)))
  (prn (depth 10))
  (prn (try (depth 100000000) (catch Error e (instance? StackOverflowError e))))
  (prn (try (depth 100000000) (catch Throwable e [(.getName (class e)) (ex-message e)])))
  (prn (try (try (depth 100000000) (catch Exception _ :exception)) (catch StackOverflowError _ :not-an-exception)))
  (let [ran (atom false)]
    (prn (try (try (depth 100000000) (finally (reset! ran true))) (catch StackOverflowError _ :caught)) @ran))
  (prn (instance? VirtualMachineError (StackOverflowError.)) (instance? Error (StackOverflowError. "m")))
  (prn (count (flatten (nested 1000))) (depth 5000))
  (dotimes [_ 3] (try (depth 100000000) (catch StackOverflowError _ nil)))
  (prn :still-running (depth 20)))
(-main)
