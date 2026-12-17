(ns e.java-interop.enumeration-seq
  (:import (java.util StringTokenizer Enumeration)))

(defn show [x & xs]
  (println (reduce (fn [acc y] (str acc " " (pr-str y))) (pr-str x) xs)))

(show (enumeration-seq (StringTokenizer. "1 2 3")))
(show (enumeration-seq (StringTokenizer. " a\tb\nc\rd\fe  ")))
(show (enumeration-seq (StringTokenizer. "")) (enumeration-seq (StringTokenizer. "   ")))
(show (enumeration-seq (StringTokenizer. "x,y;;z" ",;")))
(show (seq? (enumeration-seq (StringTokenizer. "p q"))))
(let [t (StringTokenizer. "k l m")]
  (show (.hasMoreElements t) (.nextElement t) (.nextToken t) (.hasMoreTokens t))
  (show (.nextElement t) (.hasMoreElements t)))
(show (instance? Enumeration (StringTokenizer. "x")))
(let [t (StringTokenizer. "a b c d")
      s (enumeration-seq t)]
  (show (first s))
  (show (.hasMoreTokens t) (.nextToken t))
  (show (vec s)))
(show (map count (enumeration-seq (StringTokenizer. "one two three"))))
(show (count (enumeration-seq (StringTokenizer. (apply str (interpose " " (range 5000)))))))
(show (try (.nextElement (StringTokenizer. ""))
           (catch java.util.NoSuchElementException _ :no-such-element)))
