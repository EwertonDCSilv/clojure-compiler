;; nth and .charAt over strings (#1386): UTF-16 units, an inline ASCII fast
;; path, and the general call for every other case.
(defn outcome [f]
  (try (f) (catch Exception e [(symbol (.getName (class e))) (ex-message e)])))

(defn units [^String s]
  (loop [i 0 acc []]
    (if (< i (count s)) (recur (inc i) (conj acc [(nth s i) (.charAt s i)])) acc)))

(def ascii "Clojure!")
(prn (units ascii) (units "a") (units ""))
(prn (nth ascii 0) (nth ascii 7) (.charAt ascii 0) (.charAt ascii 7))
(prn (units "ação") (units "x😀y"))
(prn (map int (map #(nth "😀" %) [0 1])) (map int (map #(.charAt "😀" %) [0 1])))
(prn (outcome #(nth ascii -1)) (outcome #(nth ascii 8)) (outcome #(nth "" 0)))
(prn (outcome #(.charAt ascii -1)) (outcome #(.charAt ascii 8)) (outcome #(.charAt "" 0)))
(prn (nth ascii 8 :none) (nth ascii -1 :none) (nth ascii 3 :none) (nth "" 0 :none))
(prn (nth "ação" 2 :none) (nth "x😀y" 2 :none) (nth "x😀y" 4 :none))
(prn (nth [1 2] 1) (nth '(1 2) 1) (nth (subvec [0 1 2] 1) 0) (outcome #(nth {:a 1} 0)))
(prn (nth nil 0) (nth nil 0 :none))
(let [s (str "ab" "cd")] (prn (nth s 3) (.charAt s 2) (identical? (nth s 0) \a)))
(defn read-all [^String s]
  (loop [i 0 n 0] (if (< i (count s)) (recur (inc i) (+ n (int (nth s i)))) n)))
(prn (read-all (apply str (repeat 100 "xyz"))) (read-all "é"))
