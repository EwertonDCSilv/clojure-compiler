(ns official-reader.instants)

(println (= #inst "2010-11-12T13:14:15.123456789"
            #inst "2010-11-12T13:14:15.123"
            #inst "2010-11-12T13:14:15.123456789123"))
(println (= #inst "2010-11-12T03:14:15.123+05:00" #inst "2010-11-11T22:14:15.123Z"))
(let [pstr (pr-str #inst "2010-11-12T13:14:15.666-06:00")]
  (println (= (subs pstr (- (count pstr) 7)) "-00:00\"")))
