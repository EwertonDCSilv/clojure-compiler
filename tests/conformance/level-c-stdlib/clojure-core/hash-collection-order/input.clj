;; Hash sets and hash maps iterate in the JVM's order (#1112): the
;; PersistentHashSet/PersistentHashMap trie of Clojure's hasheq, sets of any
;; size included, array maps in insertion order up to 8 entries.
(defn checksum
  "An order-sensitive digest of the items of `coll`, as hashes."
  [coll]
  (reduce (fn [acc x] (mod (+ (* 31 acc) (hash x)) 1000000007)) 0 coll))

(prn #{:a :b :c :d :e :f :g :h :i})
(prn (first #{3 1 2 10 7 100 42}) #{3 1 2 10 7 100 42})
(prn (vec (hash-set "z" "a" "m" "q")) (set ["z" "a" "m" "q"]))
(prn (zipmap [:a :b :c :d :e :f :g :h :i] (range)))
(prn (keys (zipmap (range 20) (range 20))))
(prn #{1} #{:k} (conj #{} "s"))
(prn (into #{} (range 8)) (into #{} (range 9)))
(prn (into #{} (map #(keyword (str "k" %)) (range 40))))
(prn (into #{} (map str (range 40))))
(prn (into {} (map (fn [i] [(* i 7919) i]) (range 40))))
(prn (count (set (range 1000))) (take 12 (set (range 1000))) (checksum (set (range 1000))))
(prn (take 8 (zipmap (map #(str "s" %) (range 1000)) (range))))
(prn (checksum (keys (zipmap (map #(keyword "n" (str %)) (range 1000)) (range)))))
(prn #{1 "a" :b 'c \d 2.5 nil true false -7 1/2 3N})
(prn {1 :a "a" :b :b :c 'c :d \d :e 2.5 :f nil :g true :h false :i})
(prn #{"Aa" "BB" "AaAa" "BBBB" "AaBB" "BBAa" "x"} (hash "Aa") (hash "BB"))
(prn (disj #{"Aa" "BB" "AaAa" "BBBB" "AaBB" "BBAa" "x"} "BB"))
(prn (conj (disj (set (range 12)) 3 4 5 6) 100 4))
(prn (dissoc (zipmap (range 12) (range)) 1 2 3 4 5) (assoc (dissoc (zipmap (range 12) (range)) 1 2 3 4 5) 1 :back))
(prn (persistent! (reduce conj! (transient #{}) [:q :w :e :r :t :y :u :i :o :p])))
(prn (persistent! (reduce (fn [m i] (assoc! m (str "t" i) i)) (transient {}) (range 10))))
(prn (hash-map :a 1 :b 2 :c 3) (hash-map) (apply hash-map (range 20)))
(prn (seq (set (map char (range 97 110)))) (vals (zipmap (range 9) "abcdefghi")))
(prn (= (set (range 50)) (set (reverse (range 50)))) (hash (set (range 50))))
