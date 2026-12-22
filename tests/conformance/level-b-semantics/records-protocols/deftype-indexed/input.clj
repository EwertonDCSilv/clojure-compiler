(ns user)

(deftype RoseTree [root children]
  clojure.lang.Indexed
  (nth [this i]
    (cond (= i 0) root
          (= i 1) children
          :else (throw (IndexOutOfBoundsException.))))
  (nth [this i not-found]
    (cond (= i 0) root
          (= i 1) children
          :else not-found)))

(defrecord Pair [a b]
  clojure.lang.Indexed
  (nth [_ i] (if (= i 0) a b))
  (nth [_ i nf] (case i 0 a 1 b nf)))

(defn root [^RoseTree rose] (.-root rose))
(defn children [^RoseTree rose] (.-children rose))

(def tree (RoseTree. 1 [2 3]))

(prn (nth tree 0) (nth tree 1) (nth tree 2 :none))
(prn (root tree) (children tree))
(prn (try (nth tree 5) (catch IndexOutOfBoundsException _ :out-of-bounds)))
(let [[r c] tree] (prn r c))
(prn (nth (->Pair :x :y) 1) (nth (->Pair :x :y) 7 :nf))
(prn (map #(nth % 0) [tree (->Pair 9 8)]))
