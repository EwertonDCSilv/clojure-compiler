;; A function without a frame (no parameters, an immediate result) that makes
;; calls must leave the shadow-stack pointer where its caller had it (#1513):
;; a vector literal or `vector` that evaluates such a call after an item, and a
;; call whose arguments follow one, see their own items.
(def log (atom []))
(def counter (atom 0))

(defn reset-and-answer [] (reset! counter 7) 42)
(defn swap-and-answer [] (swap! log conj :body) 42)
(defn nested-answer [] (reset-and-answer) (swap-and-answer) 43)

(prn [true (reset-and-answer)])
(prn [:a :b (swap-and-answer) :c])
(prn (vector true (reset-and-answer)))
(prn (list true (swap-and-answer)))
(prn [true (nested-answer) (nested-answer)])
(prn (hash-map :k (reset-and-answer) :j (swap-and-answer)))
(prn (str "x" (nested-answer) "y"))
(prn (try [true (swap-and-answer)] (catch Throwable e [false e])))
(let [f (future (swap! log conj :future) 42)]
  (prn @f (future-done? f)))
(prn (count @log))
