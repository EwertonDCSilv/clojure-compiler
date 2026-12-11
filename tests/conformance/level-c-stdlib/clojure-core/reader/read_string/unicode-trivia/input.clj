(ns io.clojure_core.read_string.unicode-trivia)

(defn name-lengths
  "Returns the name length of each keyword read from `text`."
  [text]
  (mapv (comp count name) (read-string text)))

(defn -main []
  ;; Unicode separators split forms like ASCII whitespace.
  (println (read-string "[1\u20032\u30003\u000b4\u001c5\u2028:a\u205f\\b]"))
  (println (read-string "{:a\u16801\u2000:b\f2}"))
  ;; NBSP, NEL, and the figure space stay inside a token.
  (println (name-lengths "[:a\u00a0b :c\u0085d :e\u2007f]"))
  ;; A line comment ends at CR, LF, or EOF.
  (println (read-string "[1 ;comentario\r2 ;outro\n3]"))
  (println (read-string ";cabecalho\r:depois"))
  (println (read-string "\u3000;c\r\u20097")))

(-main)
