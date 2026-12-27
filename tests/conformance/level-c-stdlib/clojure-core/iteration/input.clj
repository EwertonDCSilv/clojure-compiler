(let [seen (atom [])
      xs (iteration (fn [k]
                      (swap! seen conj k)
                      (case k :start [:first false] false [:last nil]))
                    :initk :start :vf first :kf second)]
  (println @seen)
  (println (first xs) @seen)
  (println (vec xs) @seen)
  (println (instance? clojure.lang.Seqable xs) (instance? clojure.lang.IReduceInit xs)))
(let [seen (atom [])
      xs (iteration identity
                    :initk 1
                    :kf (fn [ret] (swap! seen conj ret) (inc ret)))]
  (println (reduce (fn [_ v] (reduced v)) nil xs) @seen))
(let [xs (iteration (constantly nil)
                    :vf (fn [_] (throw (ex-info "unexpected vf" {})))
                    :kf (fn [_] (throw (ex-info "unexpected kf" {}))))]
  (println (nil? (seq xs)) (reduce + 42 xs)))
