(ns c.string-ascii-index-linear
  (:require [clojure.string :as str]))

(defn ascii-text
  "A 200 000-character ASCII string of repeating letters and digits."
  []
  (let [sb (StringBuilder.)]
    (dotimes [i 200000]
      (.append sb (char (+ 48 (mod (* i 7) 75)))))
    (.toString sb)))

(defn unit-checksum
  "Sums the code of every unit of `s`, reading each one through `nth`,
  `.charAt` and `get`, and calling `count` on every step."
  [s]
  (loop [i 0 acc 0]
    (if (< i (count s))
      (recur (inc i) (+ acc (int (nth s i)) (int (.charAt ^String s i)) (int (get s i))))
      acc)))

(defn subs-checksum
  "Total length and first unit of every 997-unit window of `s`."
  [s]
  (reduce (fn [acc from]
            (let [piece (subs s from (min (count s) (+ from 997)))]
              (+ acc (count piece) (int (first piece)))))
          0 (range 0 (count s) 997)))

(defn -main []
  (let [s (ascii-text)
        mixed (str "λ" (subs s 0 5000) "😀" (subs s 5000 10000))]
    (println (count s) (unit-checksum s) (subs-checksum s))
    (println (str/index-of s (subs s 180000 180004) 150000) (str/last-index-of s (subs s 10 13)))
    (println (count mixed) (unit-checksum mixed) (int (nth mixed 5001)) (int (nth mixed 5002))
             (subs mixed 4998 5004) (str/index-of mixed "😀"))))
(-main)
