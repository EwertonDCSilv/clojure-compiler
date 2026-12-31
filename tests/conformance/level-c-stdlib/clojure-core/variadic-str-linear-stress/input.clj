(ns c.variadic-str-linear-stress)

(defn -main []
  (let [big (apply str (repeat 10000 "a"))
        mixed (apply str ["a" nil 1 \b 2.5 :k 'sym [1 2] {:x 1} (char 55357) (str (char 56832)) "z"])]
    (println (count big) (subs big 9995))
    (println mixed (count mixed) (count (seq mixed)))
    (println (apply str (map inc (range 10))) (apply str nil) (apply str []) (apply str [nil nil]))
    (println (apply str "x" "y" (repeat 3 "z")) (reduce str ["p" "q" "r"]) (count (apply str (range 1000))))))
(-main)
