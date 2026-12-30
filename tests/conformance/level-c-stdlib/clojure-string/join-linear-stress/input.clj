(ns c.clojure-string-join-linear-stress
  (:require [clojure.string :as str]))

(defn -main []
  (let [items (range 2000)
        joined (str/join "," items)
        glued (str/join (map str (repeat 3000 "ab")))]
    (println (count joined) (subs joined 0 12) (subs joined (- (count joined) 13)))
    (println (count glued) (subs glued 0 6))
    (println (str/join \- [1 2 3]) (str/join 0 ["a" "b"]) (str/join ", " [nil :k 'sym 1.5 [1] {:a 1}]))
    (println (str/join [(char 55357) (str (char 56832))]) (count (str/join [(char 55357) (char 56832)])))
    (println (pr-str (str/join "," [])) (pr-str (str/join "," nil)) (pr-str (str/join [])) (str/join "|" ["solo"]))
    (println (str/join "" (sorted-set 3 1 2)) (str/join "/" (list "a" "b")) (str/join ":" "xyz"))))
(-main)
