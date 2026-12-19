(ns official-reader.characters)

(doseq [[x c] [[(first "o") \o]
               [(char 0) \o0]
               [(char 0) \o000]
               [(char 047) \o47]
               [(char 0377) \o377]
               [(first "u") \u]
               [(first "A") \u0041]
               [(char 0) \u0000]
               [(char 0xd7ff) \ud7ff]
               [(char 0xe000) \ue000]
               [(char 0xffff) \uffff]]]
  (println (int c) (= x c)))
