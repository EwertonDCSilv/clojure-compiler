(ns official-reader.strings)

(defn code-units
  [s]
  (and (string? s) (map int s)))

(println (= "abcde" (str \a \b \c \d \e)))
(println (= "abc
  def" (str \a \b \c \newline \space \space \d \e \f)))
(doseq [[x s] [[[34] "\""]
               [[10] "\n"]
               [[0] "\0"]
               [[0] "\000"]
               [[3] "\3"]
               [[3] "\03"]
               [[3] "\003"]
               [[0 51] "\0003"]
               [[3 48] "\0030"]
               [[0377] "\377"]
               [[0 56] "\0008"]
               [[0] "\u0000"]
               [[0xd7ff] "\ud7ff"]
               [[0xe000] "\ue000"]
               [[0xffff] "\uffff"]
               [[4 49] "\u00041"]]]
  (println (pr-str s) (= x (code-units s))))
