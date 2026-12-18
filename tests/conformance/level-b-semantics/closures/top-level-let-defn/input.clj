(ns lexical-defs)

(def effects (atom []))

(let [counter (do (swap! effects conj :init) (atom 0))
      offset 10]
  (defn- bump "Adds to the counter shared by the exported functions."
    [x]
    (swap! counter + x))
  (swap! effects conj (bump 2))
  (defn current
    "Reads the counter, or adds the arguments' sum to its current value."
    {:added "test"}
    ([] @counter)
    ([x & xs] (+ @counter x (reduce + 0 xs))))
  (defn push [{:keys [value]}]
    (bump value))
  (defn rec-step [n]
    (if (zero? n) offset (rec-step (dec n))))
  (swap! effects conj (current)))

(ns lexical-caller)

(prn @lexical-defs/effects (lexical-defs/current))
(prn (lexical-defs/push {:value 3}) (lexical-defs/current 1 2 3))
(prn (lexical-defs/rec-step 3))
